//! Asking [LRCLIB](https://lrclib.net) for the lyrics of a track.
//!
//! Try the exact recording first, then search by title and artist. A search can
//! retry with the main artist or without a guest credit in the title. Compare
//! the results with the original metadata even when the search terms change.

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

    fn retry_terms(&self) -> Option<(&str, &str)> {
        let (title, artist, _, source) = split_credits(&self.title, &self.artist)?;
        match source {
            Guest::Artist => Some((title, artist)),
            Guest::Title if self.duration_s.is_some() => Some((title, artist)),
            // A slash alone may be part of a group name.
            _ => None,
        }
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

    /// Unknown lengths do not distinguish recordings.
    fn distance(&self, query: &Query) -> Option<f64> {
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

/// Recognize a trailing credit only. Leave version labels such as "(Live)"
/// in the title and never treat an arbitrary parenthesis as a guest.
fn featured(value: &str) -> Option<(&str, &str)> {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    for (at, open) in lower.match_indices([' ', '(', '[']) {
        let tail = &lower[at + 1..];
        let markers = ["ft. ", "ft ", "feat. ", "feat ", "featuring "];
        let Some(marker) = markers.into_iter().find(|m| tail.starts_with(m)) else {
            continue;
        };
        let base = value[..at].trim_end();
        let rest = &value[at + 1 + marker.len()..];
        let guest = match open {
            "(" => rest.strip_suffix(')')?,
            "[" => rest.strip_suffix(']')?,
            _ => rest,
        }
        .trim();
        return (!base.is_empty() && !guest.is_empty() && !guest.contains(['(', ')', '[', ']']))
            .then_some((base, guest));
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Guest {
    None,
    Artist,
    Title,
    Slash,
}

/// Keep the original spelling for the next search. When the title names
/// the guest, separators in the main artist's name belong to that artist.
fn split_credits<'a>(title: &'a str, artist: &'a str) -> Option<(&'a str, &'a str, &'a str, Guest)> {
    if let Some((title, guest)) = featured(title) {
        let artist = match featured(artist) {
            Some((main, other)) if normalize(guest) == normalize(other) => main,
            Some(_) => return None,
            None => artist,
        };
        return Some((title, artist, guest, Guest::Title));
    }
    if let Some((main, guest)) = featured(artist) {
        return Some((title, main, guest, Guest::Artist));
    }
    let lower = artist.to_ascii_lowercase();
    let Some((at, sep)) =
        [" with ", " & ", ", ", " x ", "/", "; "].into_iter().filter_map(|sep| Some((lower.find(sep)?, sep))).min()
    else {
        return Some((title, artist, "", Guest::None));
    };
    let main = artist[..at].trim();
    let guest = artist[at + sep.len()..].trim();
    let source = if sep == "/" { Guest::Slash } else { Guest::Artist };
    (!main.is_empty() && !guest.is_empty()).then_some((title, main, guest, source))
}

struct Credits {
    title: String,
    artist: String,
    guest: String,
    source: Guest,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Agreement {
    Full,
    Moved,
    Primary,
}

impl Credits {
    fn new(title: &str, artist: &str) -> Option<Self> {
        let (title, artist, guest, source) = split_credits(title, artist)?;
        let result = Self { title: normalize(title), artist: normalize(artist), guest: normalize(guest), source };
        if result.title.is_empty() || result.artist.is_empty() || (source != Guest::None && result.guest.is_empty()) {
            return None;
        }
        Some(result)
    }

    fn agreement(&self, other: &Self, known_duration: bool) -> Option<Agreement> {
        if self.title != other.title || self.artist != other.artist {
            return None;
        }
        if self.guest == other.guest {
            if (self.source == Guest::Title) != (other.source == Guest::Title) {
                return known_duration.then_some(Agreement::Moved);
            }
            return Some(Agreement::Full);
        }
        // LRCLIB sometimes lists only the lead artist. A slash could be
        // part of the name itself, so both sides must account for it.
        match (self.source, other.source) {
            (Guest::Artist, Guest::None) | (Guest::None, Guest::Artist) => Some(Agreement::Primary),
            _ => None,
        }
    }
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

    fn exact(mut self, query: &Query) -> Option<Answer> {
        // Some exact replies contain only lyrics. Verify the metadata
        // whenever LRCLIB includes it.
        if self.duration.is_some() {
            self.distance(query)?;
        }
        if !self.track_name.is_empty() || !self.artist_name.is_empty() {
            let wanted = Credits::new(&query.title, &query.artist)?;
            let credits = Credits::new(&self.track_name, &self.artist_name)?;
            wanted.agreement(&credits, self.duration.is_some())?;
        }
        let files = self.take_file().into_iter().collect();
        Some(Answer { legacy: self.found(), files })
    }
}

struct Candidate {
    agreement: Agreement,
    distance: f64,
    album: String,
    guest: String,
    duration: Option<f64>,
    file: Option<String>,
    legacy: Found,
}

#[derive(Debug)]
struct Ambiguous;

/// Keep alternative documents for full matches. A weaker match needs a
/// single best edition before the host can choose a timing format.
fn best_of(records: Vec<Record>, query: &Query) -> Result<Option<Answer>, Ambiguous> {
    let album = normalize(&query.album);
    let wanted = Credits::new(&query.title, &query.artist).ok_or(Ambiguous)?;
    let mut matches: Vec<_> = records
        .into_iter()
        .filter_map(|mut record| {
            let distance = record.distance(query)?;
            let credits = Credits::new(&record.track_name, &record.artist_name)?;
            let agreement = wanted.agreement(&credits, query.duration_s.is_some())?;
            let album = normalize(&record.album_name);
            let duration = record.duration;
            let file = record.take_file();
            let legacy = record.found();
            if file.is_none() && legacy == Found::Nothing {
                return None;
            }
            Some(Candidate { agreement, distance, album, guest: credits.guest, duration, file, legacy })
        })
        .collect();
    let own_album = |c: &Candidate| !album.is_empty() && c.album == album;
    let rank = |a: &Candidate, b: &Candidate| {
        a.agreement.cmp(&b.agreement).then(a.distance.total_cmp(&b.distance)).then(own_album(b).cmp(&own_album(a)))
    };
    matches.sort_by(rank);
    let Some(best) = matches.first() else { return Ok(None) };
    if best.agreement == Agreement::Full {
        matches.retain(|c| c.agreement == Agreement::Full);
    } else {
        let tied = matches.partition_point(|c| rank(c, best).is_eq());
        if matches[1..tied]
            .iter()
            .any(|c| c.album != best.album || c.guest != best.guest || c.duration != best.duration)
        {
            return Err(Ambiguous);
        }
        matches.truncate(tied);
    }
    let files = matches.iter_mut().filter_map(|item| item.file.take()).collect();
    let legacy = matches
        .into_iter()
        .map(|item| item.legacy)
        .filter(|found| *found != Found::Nothing)
        .min_by_key(|found| !matches!(found, Found::Synced(_)))
        .unwrap_or(Found::Nothing);
    Ok(Some(Answer { legacy, files }))
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    Exact,
    Search,
    Retry,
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
            Step::Search | Step::Retry => {
                let (title, artist) = if matches!(self.step, Step::Search) {
                    (q.title.as_str(), q.artist.as_str())
                } else if let Some(terms) = q.retry_terms() {
                    terms
                } else {
                    return Ok(json!(self.fallback));
                };
                format!("/api/search?track_name={}&artist_name={}", encode(title), encode(artist))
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
            200 if matches!(self.step, Step::Exact) => {
                // Serde also accepts positional arrays for structs.
                if !reply.text.trim_start().starts_with('{') {
                    return Err("expected an LRCLIB record object".into());
                }
                let record: Record = serde_json::from_str(&reply.text).map_err(|_| "invalid LRCLIB record")?;
                record.exact(&self.query)
            }
            200 => {
                let records = match serde_json::from_str(&reply.text) {
                    Ok(records) => records,
                    Err(_) if self.fallback != Found::Nothing => return Ok(json!(self.fallback)),
                    Err(_) => return Err("invalid LRCLIB search results".into()),
                };
                match best_of(records, &self.query) {
                    Ok(answer) => answer,
                    Err(Ambiguous) => return Ok(json!(self.fallback)),
                }
            }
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
            Step::Search => Step::Retry,
            Step::Retry => return Ok(json!(self.fallback)),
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
            if query.title.trim().is_empty() || query.artist.trim().is_empty() {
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

    fn song(artist: &str, title: &str, duration: f64) -> Record {
        Record {
            artist_name: artist.into(),
            track_name: title.into(),
            album_name: "Quiet Water".into(),
            duration: Some(duration),
            instrumental: false,
            plain_lyrics: None,
            lyricsfile: Value::Null,
            synced_lyrics: Some("[00:01.00] One".into()),
        }
    }

    fn matches(track: &Query, artist: &str, title: &str, duration: f64) -> bool {
        best_of(vec![song(artist, title, duration)], track).unwrap().is_some()
    }

    #[test]
    fn a_title_guest_can_move_between_fields_or_change_spelling() {
        let track = Query { title: "Lanterns (ft. Mira)".into(), ..query() };
        for (artist, title) in [
            ("The Tin Foxes", "Lanterns (FEAT. Mira)"),
            ("The Tin Foxes", "Lanterns [featuring Mira]"),
            ("The Tin Foxes ft. Mira", "Lanterns"),
            ("The Tin Foxes feat. Mira", "Lanterns"),
            ("The Tin Foxes/Mira", "Lanterns"),
            ("The Tin Foxes / Mira", "Lanterns"),
            ("The Tin Foxes, Mira", "Lanterns"),
        ] {
            assert!(matches(&track, artist, title, 203.0), "{artist}, {title}");
            let other = Query { artist: artist.into(), title: title.into(), ..query() };
            assert!(matches(&other, &track.artist, &track.title, 199.0), "{artist}, {title}");
        }
    }

    #[test]
    fn no_partial_names_or_conflicting_guests() {
        for (artist, other) in [
            ("AC/DC", "AC"),
            ("AC/DC", "AC/ZZ"),
            ("The Tin", "The Tin Foxes"),
            ("The Tin Foxes ft. Mira", "The Tin Foxes feat. May"),
            ("The Tin Foxes, Mira", "The Tin Foxes / May"),
        ] {
            let track = Query { artist: artist.into(), ..query() };
            assert!(!matches(&track, other, "Lanterns", 201.0), "{artist}, {other}");
        }
        let track = Query { title: "Lanterns (ft. Mira)".into(), ..query() };
        for (artist, title) in [
            ("The Tin", "Lanterns (ft. Mira)"),
            ("The Tin Foxes Plus ft. Mira", "Lanterns"),
            ("The Tin Foxes", "Lanterns"),
            ("The Tin Foxes feat. May", "Lanterns"),
            ("The Tin Foxes feat. May", "Lanterns (ft. Mira)"),
            ("The Tin Foxes feat. Mira", "Lanterns (Live)"),
            ("The Tin Foxes/Mira", "Lanterns (Remix)"),
        ] {
            assert!(!matches(&track, artist, title, 201.0), "{artist}, {title}");
        }
        assert!(!matches(&track, "The Tin Foxes feat. Mira", "Lanterns", 203.1));
        let unknown = Query { duration_s: None, ..track };
        assert!(!matches(&unknown, "The Tin Foxes feat. Mira", "Lanterns", 201.0));
        assert!(matches(&unknown, &unknown.artist, &unknown.title, 199.0));
    }

    #[test]
    fn a_conflicting_exact_response_cannot_bypass_the_search_checks() {
        let track = Query { title: "Lanterns (ft. Mira)".into(), ..query() };
        let exact = lookup(json!(track)).unwrap();
        let search = resume(&exact, 404, "").unwrap();
        for (artist, title, duration) in [
            ("The Tin Foxes Plus ft. Mira", "Lanterns", 201),
            ("The Tin Foxes ft. May", "Lanterns", 201),
            ("The Tin Foxes ft. Mira", "Lanterns (Live)", 201),
            ("The Tin Foxes ft. Mira", "Lanterns", 204),
        ] {
            let record = json!({"artistName": artist, "trackName": title, "duration": duration,
                "syncedLyrics": "[00:02] Two", "lyricsfile": FILE});
            assert_eq!(resume(&exact, 200, &record.to_string()).unwrap(), search);
        }
    }

    #[test]
    fn the_retry_uses_the_whole_group_or_the_explicit_lead_once() {
        let track = Query { artist: "Sky/Rain".into(), ..query() };
        let search = resume(&lookup(json!(track)).unwrap(), 404, "").unwrap();
        assert_eq!(resume(&search, 200, "[]").unwrap(), json!({"kind":"nothing"}));

        for title in ["Lanterns", "Lanterns (ft. Mira)"] {
            let track = Query { artist: "Sky/Rain feat. Mira".into(), title: title.into(), ..query() };
            let search = resume(&lookup(json!(track)).unwrap(), 404, "").unwrap();
            let retry = resume(&search, 200, "[]").unwrap();
            assert_eq!(retry["$call"]["params"]["path"], "/api/search?track_name=Lanterns&artist_name=Sky%2FRain");
            let moved = json!([{"trackName":"Lanterns (ft. Mira)", "artistName":"Sky/Rain",
                "duration":201, "syncedLyrics":"[00:02] Two"}]);
            assert_eq!(resume(&retry, 200, &moved.to_string()).unwrap()["kind"], "synced");
            assert_eq!(resume(&retry, 200, "[]").unwrap(), json!({"kind":"nothing"}));
        }
    }

    #[test]
    fn empty_records_do_not_hide_a_matching_guest_credit() {
        let track = Query { title: "Lanterns (ft. Mira)".into(), ..query() };
        let search = resume(&lookup(json!(track)).unwrap(), 404, "").unwrap();
        let retry = resume(&search, 404, "").unwrap();
        let records = json!([
            {},
            {"trackName":track.title, "artistName":track.artist, "duration":201, "plainLyrics":" "},
            {"trackName":"Lanterns", "artistName":"The Tin Foxes Plus feat. Mira", "duration":201, "lyricsfile":FILE},
            {"trackName":"Lanterns", "artistName":"The Tin Foxes ft. Mira", "duration":202, "syncedLyrics":"[00:02] Two"}
        ]);
        assert_eq!(resume(&retry, 200, &records.to_string()).unwrap(), json!({"kind":"synced","text":"[00:02] Two"}));
    }

    #[test]
    fn malformed_responses_do_not_trigger_more_requests() {
        let track = Query { title: "Lanterns (ft. Mira)".into(), ..query() };
        let exact = lookup(json!(track)).unwrap();
        for body in ["", "not json", "[]", "null"] {
            assert!(resume(&exact, 200, body).is_err());
        }
        let search = resume(&exact, 404, "").unwrap();
        let with_plain = resume(&exact, 200, r#"{"plainLyrics":"First"}"#).unwrap();
        for body in ["", "not json", "{}", "[null]"] {
            assert!(resume(&search, 200, body).is_err());
            assert_eq!(resume(&with_plain, 200, body).unwrap(), json!({"kind":"plain", "text":"First"}));
        }
    }

    #[test]
    fn stripping_a_guest_preserves_the_edition_and_retries_only_once() {
        let track = Query { title: "Lanterns (Live) (ft. Mira)".into(), ..query() };
        let exact = lookup(json!(track)).unwrap();
        let search = resume(&exact, 404, "").unwrap();
        assert!(search["$call"]["params"]["path"].as_str().unwrap().contains("%28ft.%20Mira%29"));
        let stripped = resume(&search, 200, "[]").unwrap();
        assert_eq!(
            stripped["$call"]["params"]["path"],
            "/api/search?track_name=Lanterns%20%28Live%29&artist_name=The%20Tin%20Foxes"
        );
        assert_eq!(resume(&stripped, 404, "").unwrap(), json!({"kind":"nothing"}));
        let record = json!([{"trackName":"Lanterns (Live)","artistName":"The Tin Foxes feat. Mira",
            "duration":201,"syncedLyrics":"[00:02] Two"}]);
        for attempt in [&search, &stripped] {
            assert_eq!(resume(attempt, 200, &record.to_string()).unwrap()["kind"], "synced");
        }
        let unknown = lookup(json!(Query { duration_s: None, ..track })).unwrap();
        assert_eq!(resume(&unknown, 200, "[]").unwrap(), json!({"kind":"nothing"}));
    }

    #[test]
    fn ambiguous_editions_do_not_supply_lyrics_or_alternative_files() {
        let track = Query { title: "Lanterns (ft. Mira)".into(), ..query() };
        let edition = |duration| song("The Tin Foxes feat. Mira", "Lanterns", duration);
        assert!(best_of(vec![edition(200.0), edition(202.0)], &track).is_err());
        let mut other = edition(202.0);
        other.album_name = "Singles".into();
        other.lyricsfile = json!(FILE);
        let answer = best_of(vec![other, edition(200.0)], &track).unwrap().unwrap();
        assert!(answer.files.is_empty());
        let first = song("The Tin Foxes ft. Mira", "Lanterns", 201.0);
        let second = song("The Tin Foxes ft. May", "Lanterns", 201.0);
        assert!(best_of(vec![first, second], &query()).is_err());
    }

    #[test]
    fn the_right_guest_beats_a_closer_duration_with_only_the_lead() {
        let track = Query { artist: "The Tin Foxes ft. Mira".into(), ..query() };
        let mut lead_only = song("The Tin Foxes", "Lanterns", 201.0);
        lead_only.lyricsfile = json!(FILE);
        let mut moved = song("The Tin Foxes", "Lanterns (feat. Mira)", 202.0);
        moved.synced_lyrics = Some("[00:02] Two".into());
        let answer = best_of(vec![lead_only, moved], &track).unwrap().unwrap();
        assert_eq!(answer.reply(), json!({"kind":"synced","text":"[00:02] Two"}));
    }

    #[test]
    fn a_less_specific_search_cannot_override_a_conflict() {
        let track = Query { title: "Lanterns (ft. Mira)".into(), ..query() };
        let exact = lookup(json!(track)).unwrap();
        let search = resume(&exact, 200, r#"{"plainLyrics":"First"}"#).unwrap();
        let records = [200, 202].map(|duration| {
            json!({"trackName":"Lanterns","artistName":"The Tin Foxes feat. Mira",
                "duration":duration,"syncedLyrics":"[00:02] Two"})
        });
        let reply = resume(&search, 200, &json!(records).to_string()).unwrap();
        assert_eq!(reply, json!({"kind":"plain","text":"First"}));
    }

    #[test]
    fn a_group_name_survives_the_stripped_search() {
        let track = Query { artist: "Sky/Rain".into(), title: "Lanterns (feat. Mira)".into(), ..query() };
        let search = resume(&lookup(json!(track)).unwrap(), 404, "").unwrap();
        let stripped = resume(&search, 404, "").unwrap();
        assert_eq!(stripped["$call"]["params"]["path"], "/api/search?track_name=Lanterns&artist_name=Sky%2FRain");
        for (artist, kind) in [("Sky/Rain ft. Mira", "synced"), ("Sky ft. Mira", "nothing")] {
            let record = json!([{"trackName":"Lanterns","artistName":artist,
                "duration":201,"syncedLyrics":"[00:02] Two"}]);
            assert_eq!(resume(&stripped, 200, &record.to_string()).unwrap()["kind"], kind);
        }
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
        // A release and a compilation can have the same title, artist and duration.
        let search = lookup(json!(Query { duration_s: None, album: String::new(), ..query() })).unwrap();
        record["duration"] = json!(201);
        record["albumName"] = json!("Singles");
        assert_eq!(resume(&search, 200, &format!("[{SYNCED},{record}]")).unwrap(), result);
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
        assert_eq!(lookup(json!(Query { artist: " ".into(), ..query() })).unwrap(), json!({"kind":"nothing"}));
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
        let track = Query { artist: "The Tin Foxes feat. Mira".into(), ..query() };
        assert_eq!(track.retry_terms(), Some(("Lanterns", "The Tin Foxes")));
        assert_eq!(Query { artist: "A & B".into(), ..query() }.retry_terms(), Some(("Lanterns", "A")));
        assert_eq!(Query { artist: "Solo".into(), ..query() }.retry_terms(), None);
        assert!(matches(&track, "the tin foxes", "Lanterns", 201.0));
        assert!(matches(&track, "The Tin Foxes, Mira", "Lanterns", 201.0));
        assert!(!matches(&track, "Mira", "Lanterns", 201.0));
    }

    #[test]
    fn the_closest_duration_wins_and_the_album_breaks_ties() {
        let record = |album: &str, duration: f64, lyrics: &str| Record {
            album_name: album.into(),
            synced_lyrics: Some(format!("[00:01.00] {lyrics}")),
            ..song("The Tin Foxes", "Lanterns", duration)
        };
        let pick = |records| best_of(records, &query()).unwrap().map(|answer| answer.legacy);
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
