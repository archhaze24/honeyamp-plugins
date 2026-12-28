//! Resolve one artist through MusicBrainz and Wikidata, then request a Commons thumbnail.

use honeyamp_plugin_sdk::Request;
use provider_support::{blob, encode, get};
use serde::Deserialize;
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

pub const MANIFEST: &[u8] = include_bytes!("../plugin.json");

pub fn invoke(input: &[u8]) -> Vec<u8> {
    honeyamp_plugin_sdk::invoke(input, handle)
}

const MIN_SCORE: u32 = 90;
const WIKIDATA: &str = "www.wikidata.org";

#[derive(Deserialize)]
struct Lookup {
    name: String,
    mbid: Option<String>,
}

#[derive(Deserialize)]
struct Resume {
    state: Step,
    result: Response,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    Artist(String),
    Item(String),
    Claims(String),
    Picture(String),
}

#[derive(Deserialize)]
struct Response {
    status: u16,
    text: Option<String>,
    blob: Option<String>,
}

fn nothing() -> Value {
    json!({"kind": "nothing"})
}

pub fn handle(request: Request) -> Result<Value, String> {
    let params = request.params;
    match request.method.as_str() {
        "interface.call" if params["interface"] == "honeyamp.artist-picture" && params["method"] == "lookup" => {
            let lookup = Lookup::deserialize(&params["params"]).map_err(|error| error.to_string())?;
            match lookup.mbid {
                Some(id) => canonical(&id).map(find_item).ok_or_else(|| "invalid artist MBID".into()),
                None => Ok(find_artist(&lookup.name)),
            }
        }
        "resume" => {
            let Resume { state, result } = serde_json::from_value(params).map_err(|error| error.to_string())?;
            resume(state, result)
        }
        _ => Err("expected honeyamp.artist-picture lookup".into()),
    }
}

impl Response {
    fn text(&self, service: &str) -> Result<&str, String> {
        if self.status != 200 {
            return Err(format!("{service} answered {}", self.status));
        }
        self.text.as_deref().ok_or_else(|| "missing response text".into())
    }
}

fn resume(step: Step, response: Response) -> Result<Value, String> {
    let next = match step {
        Step::Artist(folded) => {
            let search: ArtistSearch = serde_json::from_str(response.text("MusicBrainz")?)
                .map_err(|_| "invalid MusicBrainz search results")?;
            confident(&search.artists, &folded)?.map(find_item)
        }
        Step::Item(mbid) => find_claims(&wikidata(response)?, &mbid)?,
        Step::Claims(mbid) => find_picture(&wikidata(response)?, &mbid)?,
        Step::Picture(mbid) => match response.status {
            200 => {
                let blob = response.blob.filter(|id| !id.is_empty()).ok_or("missing picture blob")?;
                Some(json!({"kind": "picture", "mbid": mbid, "blob": blob}))
            }
            404 => None,
            status => return Err(format!("Commons answered {status}")),
        },
    };
    Ok(next.unwrap_or_else(nothing))
}

// Match the library's canonical, nonzero MusicBrainz identifiers.
fn canonical(id: &str) -> Option<String> {
    let id = id.trim();
    let valid = id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
        && id != "00000000-0000-0000-0000-000000000000";
    valid.then(|| id.to_ascii_lowercase())
}

fn fold_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for word in name.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.extend(word.nfc().flat_map(char::to_lowercase));
    }
    out
}

#[derive(Debug, Deserialize)]
struct ArtistSearch {
    artists: Vec<FoundArtist>,
}

#[derive(Debug, Deserialize)]
struct FoundArtist {
    id: String,
    name: String,
    score: u32,
    #[serde(default)]
    aliases: Vec<Alias>,
}

#[derive(Debug, Deserialize)]
struct Alias {
    #[serde(default)]
    name: String,
}

fn find_artist(name: &str) -> Value {
    let folded = fold_name(name);
    if folded.is_empty() {
        return nothing();
    }
    let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
    let query = encode(&format!("artist:\"{escaped}\""));
    get("musicbrainz.org", format!("/ws/2/artist?query={query}&limit=10&fmt=json"), json!({"artist": folded}))
}

fn confident(artists: &[FoundArtist], folded: &str) -> Result<Option<String>, String> {
    let named = |artist: &&FoundArtist| {
        fold_name(&artist.name) == folded || artist.aliases.iter().any(|alias| fold_name(&alias.name) == folded)
    };
    let mut matches = artists.iter().filter(named);
    let Some(first) = matches.next() else { return Ok(None) };
    if matches.next().is_some() || first.score < MIN_SCORE {
        return Ok(None);
    }
    canonical(&first.id).map(Some).ok_or_else(|| "invalid MusicBrainz artist ID".into())
}

fn find_item(mbid: String) -> Value {
    let query = encode(&format!("haswbstatement:P434={mbid}"));
    let path = format!("/w/api.php?action=query&list=search&srsearch={query}&srlimit=2&format=json");
    get(WIKIDATA, path, json!({"item": mbid}))
}

// A miss is cached for 30 days. A failed request must stay retryable,
// including API errors sent in a successful HTTP response.
fn wikidata(response: Response) -> Result<Value, String> {
    let answer: Value = serde_json::from_str(response.text("Wikidata")?).map_err(|_| "invalid Wikidata response")?;
    if answer.get("error").is_some()
        || answer.get("errors").is_some_and(|errors| !errors.as_array().is_some_and(Vec::is_empty))
    {
        return Err("Wikidata request failed".into());
    }
    Ok(answer)
}

fn find_claims(answer: &Value, mbid: &str) -> Result<Option<Value>, String> {
    let hits = answer["query"]["search"].as_array().ok_or("invalid Wikidata search results")?;
    let [hit] = hits.as_slice() else { return Ok(None) };
    let title = hit["title"].as_str().ok_or("missing Wikidata item")?;
    if !title.strip_prefix('Q').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Err("invalid Wikidata item".into());
    }
    let path = format!("/w/api.php?action=wbgetclaims&entity={title}&property=P18&format=json");
    Ok(Some(get(WIKIDATA, path, json!({"claims": mbid}))))
}

fn find_picture(answer: &Value, mbid: &str) -> Result<Option<Value>, String> {
    let claims = &answer["claims"];
    if claims.as_array().is_some_and(Vec::is_empty) {
        return Ok(None);
    }
    let claims = claims.as_object().ok_or("invalid Wikidata claims")?;
    let Some(images) = claims.get("P18") else { return Ok(None) };
    let images = images.as_array().ok_or("invalid Wikidata images")?;
    let mut selected = None;
    let mut malformed = false;
    for claim in images {
        let snak = &claim["mainsnak"];
        if claim["rank"] == "deprecated" || matches!(snak["snaktype"].as_str(), Some("novalue" | "somevalue")) {
            continue;
        }
        let Some(name) = snak["datavalue"]["value"].as_str().filter(|s| !s.trim().is_empty()) else {
            malformed = true;
            continue;
        };
        if claim["rank"] == "preferred" {
            selected = Some(name);
            break;
        }
        selected.get_or_insert(name);
    }
    let Some(name) = selected else {
        return if malformed { Err("invalid Wikidata filename".into()) } else { Ok(None) };
    };
    let path = format!("/wiki/Special:FilePath/{}?width=960", encode(&name.replace(' ', "_")));
    Ok(Some(blob("commons.wikimedia.org", path, json!({"picture": mbid}))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_matches_the_crate_version() {
        let manifest: Value = serde_json::from_slice(MANIFEST).unwrap();
        assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    }

    const ID: &str = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";

    fn artist(id: &str, name: &str, score: u32, aliases: &[&str]) -> FoundArtist {
        FoundArtist {
            id: id.into(),
            name: name.into(),
            score,
            aliases: aliases.iter().map(|name| Alias { name: (*name).into() }).collect(),
        }
    }

    #[test]
    fn only_one_artist_of_the_name_is_taken() {
        let other = "1f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";
        let id = Ok(canonical(ID));
        assert_eq!(confident(&[artist(ID, "The Tin Foxes", 100, &[])], "the tin foxes"), id);
        assert_eq!(confident(&[artist(ID, "Tin Foxes", 100, &["The Tin Foxes"])], "the tin foxes"), id);
        // Another name scoring high is no match; two of the same name are ambiguous.
        assert_eq!(confident(&[artist(ID, "Tin Foxes", 100, &[])], "the tin foxes"), Ok(None));
        let two = [artist(ID, "The Tin Foxes", 100, &[]), artist(other, "The Tin Foxes", 100, &[])];
        assert_eq!(confident(&two, "the tin foxes"), Ok(None));
        assert_eq!(confident(&[artist(ID, "The Tin Foxes", 60, &[])], "the tin foxes"), Ok(None));
    }

    fn lookup(name: &str, mbid: Option<&str>) -> Result<Value, String> {
        handle(Request {
            method: "interface.call".into(),
            params: json!({
                "interface": "honeyamp.artist-picture", "method": "lookup", "params": {"name": name, "mbid": mbid}
            }),
        })
    }

    fn reply(call: &Value, result: Value) -> Result<Value, String> {
        handle(Request { method: "resume".into(), params: json!({"state": call["$call"]["state"], "result": result}) })
    }

    fn answer(call: &Value, body: Value) -> Value {
        reply(call, json!({"status": 200, "text": body.to_string()})).expect("answered")
    }

    #[test]
    fn from_a_name_to_a_picture() {
        let artists = lookup("The Tin Foxes", None).unwrap();
        assert_eq!(artists["$call"]["method"], "http.get");
        assert_eq!(artists["$call"]["params"]["host"], "musicbrainz.org");
        assert_eq!(
            artists["$call"]["params"]["path"],
            "/ws/2/artist?query=artist%3A%22The%20Tin%20Foxes%22&limit=10&fmt=json"
        );
        let item = answer(&artists, json!({"artists":[{"id":ID,"name":"The Tin Foxes","score":90}]}));
        assert_eq!(item, lookup("", Some(&ID.to_uppercase())).unwrap());
        assert_eq!(item["$call"]["params"]["host"], WIKIDATA);
        let claims = answer(&item, json!({"query":{"search":[{"title":"Q42"}]}}));
        assert_eq!(
            claims["$call"]["params"]["path"],
            "/w/api.php?action=wbgetclaims&entity=Q42&property=P18&format=json"
        );
        let picture = answer(
            &claims,
            json!({"claims":{"P18":[
                {"mainsnak":{"datavalue":{"value":"Old one.jpg"}},"rank":"normal"},
                {"mainsnak":{"datavalue":{"value":"Tin Foxes live.jpg"}},"rank":"preferred"}
            ]}}),
        );
        assert_eq!(picture["$call"]["method"], "http.blob");
        assert_eq!(picture["$call"]["params"]["host"], "commons.wikimedia.org");
        assert_eq!(picture["$call"]["params"]["path"], "/wiki/Special:FilePath/Tin_Foxes_live.jpg?width=960");
        assert_eq!(reply(&picture, json!({"status":404})), Ok(nothing()));
        assert!(reply(&picture, json!({"status":503})).is_err());
        assert_eq!(
            reply(&picture, json!({"status":200,"blob":"image"})),
            Ok(json!({"kind":"picture","mbid":ID,"blob":"image"}))
        );
    }

    #[test]
    fn one_broken_claim_does_not_hide_a_valid_picture() {
        let item = lookup("", Some(ID)).unwrap();
        let claims = answer(&item, json!({"query":{"search":[{"title":"Q1"}]}}));
        let bad = json!({"rank":"normal"});
        let good = json!({"rank":"preferred","mainsnak":{"datavalue":{"value":"Foxes.jpg"}}});
        for images in [[&bad, &good], [&good, &bad]] {
            let picture = answer(&claims, json!({"claims":{"P18":images}}));
            assert_eq!(picture["$call"]["params"]["path"], "/wiki/Special:FilePath/Foxes.jpg?width=960");
        }
    }

    #[test]
    fn a_broken_response_is_not_a_cacheable_miss() {
        let search = lookup("The Tin Foxes", None).unwrap();
        let item = lookup("", Some(ID)).unwrap();
        let claims = answer(&item, json!({"query":{"search":[{"title":"Q1"}]}}));
        for call in [&search, &item, &claims] {
            for text in ["{", "<html>Busy</html>", "{}", r#"{"error":{"code":"maxlag"}}"#] {
                assert!(reply(call, json!({"status":200,"text":text})).is_err(), "{text}");
            }
        }
        for (call, body) in [
            (&search, json!({"artists":{}})),
            (&search, json!({"artists":[{"id":ID}]})),
            (&search, json!({"artists":[{"id":"broken","name":"The Tin Foxes","score":100}]})),
            (&item, json!({"query":{"search":null}})),
            (&item, json!({"query":{"search":[{}]}})),
            (&item, json!({"query":{"search":[]},"errors":[{"code":"maxlag"}]})),
            (&claims, json!({"claims":{},"error":{"code":"internal_api_error"}})),
            (&claims, json!({"claims":{"P18":{}}})),
            (&claims, json!({"claims":{"P18":[{"rank":"normal"}]}})),
        ] {
            assert!(reply(call, json!({"status":200,"text":body.to_string()})).is_err(), "{body}");
        }
    }

    #[test]
    fn an_empty_search_or_an_explicitly_missing_image_is_a_miss() {
        let search = lookup("The Tin Foxes", None).unwrap();
        assert_eq!(answer(&search, json!({"count":0,"artists":[]})), nothing());
        let item = lookup("", Some(ID)).unwrap();
        let claims = answer(&item, json!({"query":{"search":[{"title":"Q1"}]}}));
        assert_eq!(answer(&claims, json!({"claims":[]})), nothing());
        for snak in ["novalue", "somevalue"] {
            let claim = json!({"mainsnak":{"snaktype":snak}});
            assert_eq!(answer(&claims, json!({"claims":{"P18":[claim]}})), nothing());
        }
    }

    #[test]
    fn rejects_bad_ids_and_ambiguous_items() {
        assert_eq!(fold_name("  E\u{301}té  LIVE "), "été live");
        assert_eq!(lookup(" ", None), Ok(nothing()));
        assert!(lookup("", Some("00000000-0000-0000-0000-000000000000")).is_err());
        assert!(lookup("", Some(&ID.replace('-', "a"))).is_err());
        let item = lookup("", Some(ID)).unwrap();
        assert!(reply(&item, json!({"status":429})).is_err());
        assert_eq!(answer(&item, json!({"query":{"search":[]}})), nothing());
        assert_eq!(answer(&item, json!({"query":{"search":[{"title":"Q1"},{"title":"Q2"}]}})), nothing());
        let invalid = json!({"query":{"search":[{"title":"Q1&format=xml"}]}});
        assert!(reply(&item, json!({"status":200,"text":invalid.to_string()})).is_err());
        let claims = answer(&item, json!({"query":{"search":[{"title":"Q1"}]}}));
        assert_eq!(answer(&claims, json!({"claims":{}})), nothing());
        let deprecated = json!({"rank":"deprecated","mainsnak":{"datavalue":{"value":"Old.jpg"}}});
        assert_eq!(answer(&claims, json!({"claims":{"P18":[deprecated]}})), nothing());
    }
}
