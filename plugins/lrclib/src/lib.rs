//! Asking [LRCLIB](https://lrclib.net) for the lyrics of a track.
//!
//! `GET /api/get` with the artist, title, album and duration finds a track when LRCLIB
//! knows it by those (it takes the duration within two seconds). When it answers that it
//! does not, or has no synced lyrics, `GET /api/search` by title and artist is tried, and
//! again with the first credited artist alone for "A feat. B" (LRCLIB often lists only
//! "A"). A record of a search matches when its title and artist agree, ignoring case,
//! punctuation and Unicode variants (for the artist the first credited name is enough),
//! and its duration is within two seconds. Matches prefer Lyricsfile, then synced LRC, then
//! the closest duration; the album only breaks ties, so a single released on a
//! compilation still finds its lyrics.

use honeyamp_plugin_sdk::Request;
use provider_support::{encode, get};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

pub const MANIFEST: &[u8] = include_bytes!("../plugin.json");

pub fn invoke(input: &[u8]) -> Vec<u8> {
    honeyamp_plugin_sdk::invoke(input, handle)
}

const HOST: &str = "lrclib.net";
const MAX_PATH: usize = 8192;
const MAX_BODY: usize = 256 * 1024;

/// How far the duration of a record may be from the track's, in seconds: LRCLIB's own
/// rule for `/api/get`.
const DURATION_SLACK: f64 = 2.0;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Query {
    artist: String,
    title: String,
    album: String,
    duration_s: Option<u32>,
}

impl Query {
    fn validate(&self) -> Result<(), String> {
        if self.artist.len() + self.title.len() + self.album.len() > MAX_PATH {
            return Err("LRCLIB query too long".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "text", rename_all = "lowercase")]
enum Found {
    Synced(String),
    Plain(String),
    Instrumental,
    Nothing,
}

/// One record of LRCLIB.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    album_name: String,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    lyricsfile: Value,
}

impl Record {
    fn found(self) -> Found {
        let synced = self.synced_lyrics.filter(|text| honeyamp_lrc::parse(text).is_synced());
        let plain = self.plain_lyrics.filter(|text| !text.trim().is_empty());
        match (self.instrumental, synced, plain) {
            (true, _, _) => Found::Instrumental,
            (false, Some(synced), _) => Found::Synced(synced),
            (false, None, Some(plain)) => Found::Plain(plain),
            (false, None, None) => Found::Nothing,
        }
    }

    /// How far the record's duration is from the track's, in seconds, when the record is
    /// a match for `query`; `None` when it is not one. A track of unknown length takes
    /// any duration, at a distance of 0.
    fn distance(&self, query: &Query) -> Option<f64> {
        if normalize(&self.track_name) != normalize(&query.title) || !same_artist(&self.artist_name, &query.artist) {
            return None;
        }
        let Some(wanted) = query.duration_s else { return Some(0.0) };
        let duration = self.duration.filter(|duration| duration.is_finite() && *duration > 0.0)?;
        let distance = (duration - f64::from(wanted)).abs();
        (distance <= DURATION_SLACK).then_some(distance)
    }
}

/// A title or a name for comparing: NFKC, lower case, letters and digits only.
fn normalize(value: &str) -> String {
    value.nfkc().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).collect()
}

/// Separators between credited artists, compared in ASCII lower case.
const ARTIST_SEPARATORS: [&str; 11] =
    [" feat. ", " feat ", " ft. ", " ft ", " featuring ", " with ", " & ", ", ", " x ", "/", "; "];

/// The first credited artist: "A feat. B", "A & B" and "A, B" all give "A".
fn primary_artist(artist: &str) -> &str {
    // ASCII lower case keeps byte offsets, so they are valid in `artist` too.
    let lower = artist.to_ascii_lowercase();
    let end = ARTIST_SEPARATORS.iter().filter_map(|separator| lower.find(separator)).min().unwrap_or(artist.len());
    let primary = artist[..end].trim();
    if primary.is_empty() { artist } else { primary }
}

/// The same artist: the whole credit matches, or at least the first credited artist does.
fn same_artist(record: &str, track: &str) -> bool {
    normalize(record) == normalize(track) || normalize(primary_artist(record)) == normalize(primary_artist(track))
}

/// Keep the old response for hosts that only understand LRC. YAML decoding
/// runs in the host, outside the Wasm instruction budget.
struct Answer {
    legacy: Found,
    files: Vec<String>,
}

impl Answer {
    fn reply(self) -> Value {
        let mut reply = json!(self.legacy);
        let mut files = self.files.into_iter();
        if let Some(file) = files.next() {
            reply["lyricsfile"] = Value::String(file);
            if files.len() > 0 {
                reply["alternatives"] = json!(files.collect::<Vec<_>>());
            }
        }
        reply
    }
}

impl Record {
    fn take_file(&mut self) -> Option<String> {
        match self.lyricsfile.take() {
            Value::String(file) if !file.trim().is_empty() => Some(file),
            _ => None,
        }
    }

    fn exact(mut self) -> Answer {
        let files = self.take_file().into_iter().collect();
        Answer { legacy: self.found(), files }
    }
}

/// Keep every matching document in duration and album order. The host can
/// then choose a valid word-timed file even when the first one is broken.
fn best_of(records: Vec<Record>, query: &Query) -> Option<Answer> {
    let album = normalize(&query.album);
    let mut matches: Vec<_> = records
        .into_iter()
        .filter_map(|record| {
            let distance = record.distance(query)?;
            Some((distance, normalize(&record.album_name) != album, record))
        })
        .collect();
    matches.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let files = matches.iter_mut().filter_map(|(_, _, record)| record.take_file()).collect();
    let legacy = matches
        .into_iter()
        .map(|(_, _, record)| record.found())
        .min_by_key(|found| !matches!(found, Found::Synced(_)))?;
    Some(Answer { legacy, files })
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    Exact,
    Search,
    Primary,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct State {
    query: Query,
    step: Step,
    fallback: Found,
}

#[derive(Deserialize)]
struct Reply {
    status: u16,
    text: String,
}

impl State {
    fn request(self) -> Result<Value, String> {
        let q = &self.query;
        let path = match self.step {
            Step::Exact => format!(
                "/api/get?artist_name={}&track_name={}&album_name={}&duration={}",
                encode(&q.artist),
                encode(&q.title),
                encode(&q.album),
                q.duration_s.ok_or("missing duration")?,
            ),
            Step::Search | Step::Primary => {
                let artist = if matches!(self.step, Step::Primary) { primary_artist(&q.artist) } else { &q.artist };
                format!("/api/search?track_name={}&artist_name={}", encode(&q.title), encode(artist))
            }
        };
        if path.len() > MAX_PATH {
            return Err("LRCLIB query too long".into());
        }
        Ok(get(HOST, path, json!(self)))
    }

    fn resume(mut self, reply: Reply) -> Result<Value, String> {
        if reply.text.len() > MAX_BODY {
            return Err("LRCLIB response too large".into());
        }
        let found = match reply.status {
            200 => match self.step {
                Step::Exact => serde_json::from_str::<Record>(&reply.text).ok().map(Record::exact),
                _ => serde_json::from_str(&reply.text).ok().and_then(|records| best_of(records, &self.query)),
            },
            404 => None,
            status => return Err(format!("LRCLIB answered {status}")),
        };
        if let Some(mut answer) = found {
            if !answer.files.is_empty()
                || matches!(answer.legacy, Found::Synced(_))
                || (matches!(answer.legacy, Found::Instrumental) && matches!(self.step, Step::Exact))
            {
                if answer.legacy == Found::Nothing {
                    answer.legacy = self.fallback;
                }
                return Ok(answer.reply());
            }
            if self.fallback == Found::Nothing {
                self.fallback = answer.legacy;
            }
        }
        self.step = match self.step {
            Step::Exact => Step::Search,
            Step::Search if primary_artist(&self.query.artist) != self.query.artist => Step::Primary,
            _ => return Ok(json!(self.fallback)),
        };
        self.request()
    }
}

/// Run one step of a lyrics lookup. Only the query and the first usable fallback cross calls.
pub fn handle(request: Request) -> Result<Value, String> {
    let mut params = request.params;
    match request.method.as_str() {
        "interface.call"
            if params["interface"] == "honeyamp.lyrics"
                && params["method"] == "lookup"
                && params["params"].is_object() =>
        {
            let query: Query = serde_json::from_value(params["params"].take()).map_err(|e| e.to_string())?;
            if query.title.trim().is_empty() {
                return Ok(json!(Found::Nothing));
            }
            query.validate()?;
            let step = if query.duration_s.is_some() { Step::Exact } else { Step::Search };
            State { query, step, fallback: Found::Nothing }.request()
        }
        "resume" if params["state"].is_object() && params["result"].is_object() => {
            let state: State = serde_json::from_value(params["state"].take()).map_err(|e| e.to_string())?;
            state.query.validate()?;
            if matches!(state.fallback, Found::Synced(_))
                || matches!(&state.fallback, Found::Plain(text) if text.len() > MAX_BODY)
            {
                return Err("invalid LRCLIB fallback".into());
            }
            let reply = serde_json::from_value(params["result"].take()).map_err(|e| e.to_string())?;
            state.resume(reply)
        }
        _ => Err("expected honeyamp.lyrics lookup or resume".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_matches_the_crate_version() {
        let manifest: Value = serde_json::from_slice(MANIFEST).unwrap();
        assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    }

    fn query() -> Query {
        Query {
            artist: "The Tin Foxes".into(),
            title: "Lanterns".into(),
            album: "Quiet Water".into(),
            duration_s: Some(201),
        }
    }

    const SYNCED: &str = r#"{"id":7,"trackName":"Lanterns","artistName":"The Tin Foxes","albumName":"Quiet Water",
        "duration":201.0,"instrumental":false,"plainLyrics":"One\nTwo","syncedLyrics":"[00:01.00] One\n[00:02.50] Two"}"#;

    fn lookup(params: Value) -> Result<Value, String> {
        handle(Request {
            method: "interface.call".into(),
            params: json!({"interface":"honeyamp.lyrics","method":"lookup","params":params}),
        })
    }

    fn resume(call: &Value, status: u16, text: &str) -> Result<Value, String> {
        assert_eq!(call["$call"]["method"], "http.get");
        assert_eq!(call["$call"]["params"]["host"], HOST);
        handle(Request {
            method: "resume".into(),
            params: json!({"state":call["$call"]["state"],"result":{"status":status,"text":text}}),
        })
    }

    const FILE: &str = "version: '1.0'
metadata: {title: Lanterns, artist: The Tin Foxes, language: en}
lines:
  - text: 'Glow on'
    start_ms: 101
    end_ms: 2600
    words:
      - {text: 'Glow ', start_ms: 101, end_ms: 1600}
      - {text: 'on', start_ms: 1500}
plain: |
  [Verse]

  Glow on
";

    #[test]
    fn file_beats_legacy_and_survives_search_and_exact_lookup() {
        let exact = lookup(json!(query())).unwrap();
        let mut record: Value = serde_json::from_str(SYNCED).unwrap();
        record["lyricsfile"] = json!(FILE);
        let result = resume(&exact, 200, &record.to_string()).unwrap();
        assert_eq!(result["lyricsfile"], FILE);
        assert_eq!(result["kind"], "synced");
        assert_eq!(result["text"], record["syncedLyrics"]);
        let search = resume(&exact, 404, "").unwrap();
        record["duration"] = json!(202);
        let records = format!("[{SYNCED},{record}]");
        assert_eq!(resume(&search, 200, &records).unwrap(), result);
    }

    #[test]
    fn malformed_or_missing_files_keep_the_legacy_reply() {
        let exact = lookup(json!(query())).unwrap();
        for bad in [json!("invalid: ["), json!(null), json!(false), json!("")] {
            let input = json!({"syncedLyrics":"[00:02] Old", "lyricsfile":bad});
            let result = resume(&exact, 200, &input.to_string()).unwrap();
            assert_eq!(result["text"], "[00:02] Old");
            assert_eq!(result["kind"], "synced");
        }
    }

    #[test]
    fn exact_matches_and_server_errors_stop_the_lookup() {
        let exact = lookup(json!(query())).unwrap();
        assert_eq!(
            exact["$call"]["params"]["path"],
            "/api/get?artist_name=The%20Tin%20Foxes&track_name=Lanterns&album_name=Quiet%20Water&duration=201"
        );
        assert_eq!(
            resume(&exact, 200, SYNCED).unwrap(),
            json!({"kind":"synced","text":"[00:01.00] One\n[00:02.50] Two"})
        );
        assert_eq!(resume(&exact, 200, r#"{"instrumental":true}"#).unwrap(), json!({"kind":"instrumental"}));
        assert!(resume(&exact, 503, "busy").is_err());
    }

    #[test]
    fn first_plain_lyrics_survive_unless_search_finds_synced_lyrics() {
        let exact = lookup(json!(Query { artist: "The Tin Foxes feat. Mira".into(), ..query() })).unwrap();
        let search = resume(&exact, 200, r#"{"plainLyrics":"Just words","syncedLyrics":"invalid"}"#).unwrap();
        assert_eq!(
            search["$call"]["params"]["path"],
            "/api/search?track_name=Lanterns&artist_name=The%20Tin%20Foxes%20feat.%20Mira"
        );
        let primary = resume(&search, 404, "").unwrap();
        assert_eq!(primary["$call"]["params"]["path"], "/api/search?track_name=Lanterns&artist_name=The%20Tin%20Foxes");
        assert_eq!(resume(&primary, 200, "[]").unwrap(), json!({"kind":"plain","text":"Just words"}));
        assert_eq!(resume(&primary, 200, &format!("[{SYNCED}]")).unwrap()["kind"], "synced");
    }

    #[test]
    fn unknown_duration_skips_exact_lookup_and_a_miss_is_final() {
        let search = lookup(json!(Query { duration_s: None, ..query() })).unwrap();
        let exact = lookup(json!(query())).unwrap();
        assert_eq!(search["$call"]["params"], resume(&exact, 404, "").unwrap()["$call"]["params"]);
        assert_eq!(resume(&search, 200, "[]").unwrap(), json!({"kind":"nothing"}));
        assert!(resume(&search, 429, "").is_err());
    }

    #[test]
    fn invalid_inputs_never_issue_requests() {
        assert!(lookup(json!({})).is_err());
        assert!(lookup(json!(Query { title: "x".repeat(MAX_PATH), ..query() })).is_err());
        assert_eq!(lookup(json!(Query { title: " ".into(), ..query() })).unwrap(), json!({"kind":"nothing"}));
        assert!(handle(Request { method: "resume".into(), params: json!({}) }).is_err());
        let mut call = lookup(json!(query())).unwrap();
        assert!(resume(&call, 200, &"x".repeat(MAX_BODY + 1)).is_err());
        call["$call"]["state"]["query"]["album"] = json!("x".repeat(MAX_PATH));
        assert!(resume(&call, 404, "").is_err());
    }

    #[test]
    fn names_compare_without_case_punctuation_or_width() {
        assert_eq!(normalize("Ｌanterns (Live!)"), normalize("lanterns live"));
        assert_eq!(normalize("Sigur Rós"), "sigurrós");
        assert_eq!(primary_artist("The Tin Foxes feat. Mira"), "The Tin Foxes");
        assert_eq!(primary_artist("A & B"), "A");
        assert_eq!(primary_artist("Solo"), "Solo");
        assert!(same_artist("the tin foxes", "The Tin Foxes feat. Mira"));
        assert!(same_artist("The Tin Foxes, Mira", "The Tin Foxes feat. Mira"));
        assert!(!same_artist("Mira", "The Tin Foxes feat. Mira"));
    }

    #[test]
    fn the_closest_duration_wins_and_the_album_breaks_ties() {
        let record = |album: &str, duration: f64, lyrics: &str| Record {
            track_name: "Lanterns".into(),
            artist_name: "The Tin Foxes".into(),
            album_name: album.into(),
            duration: Some(duration),
            instrumental: false,
            plain_lyrics: None,
            lyricsfile: Value::Null,
            synced_lyrics: Some(format!("[00:01.00] {lyrics}")),
        };
        let pick = |records| best_of(records, &query()).map(|answer| answer.legacy);
        assert_eq!(pick(vec![record("Quiet Water", 203.1, "Too long")]), None);
        let farther = record("Quiet Water", 202.5, "Farther");
        let closer = record("Singles", 201.4, "Closer");
        assert_eq!(pick(vec![farther, closer]), Some(Found::Synced("[00:01.00] Closer".into())));
        let other = record("Singles", 201.0, "Other album");
        let own = record("Quiet Water", 201.0, "Own album");
        assert_eq!(pick(vec![other, own]), Some(Found::Synced("[00:01.00] Own album".into())));
        let mut plain = record("Quiet Water", 201.0, "");
        plain.synced_lyrics = None;
        plain.plain_lyrics = Some("Plain".into());
        let synced = record("Singles", 202.0, "Synced");
        assert_eq!(pick(vec![plain, synced]), Some(Found::Synced("[00:01.00] Synced".into())), "synced first");
    }
}
