mod credential;

use honeyamp_plugin_sdk::{Request, Value};
use honeyamp_streaming_common::{next_cursor, page_index};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fmt::Write;

const PAGE: u32 = 30;
const MAX_PAGE: u32 = 100_000;
const INVALID: &str = "Invalid Navidrome response.";
const UNAVAILABLE: &str = "This track is unavailable on Navidrome.";

fn main() -> std::io::Result<()> {
    honeyamp_plugin_sdk::run(handle)
}

fn handle(request: Request) -> Result<Value, String> {
    let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).map_err(|_| "Invalid manifest")?;
    dispatch(request, server(&manifest)?, credential::key).map_err(String::from)
}

fn server(manifest: &Value) -> Result<&str, &'static str> {
    const INVALID_SERVER: &str = "Set one network hostname in plugin.json and rebuild the Navidrome plugin.";
    let mut hosts = manifest["permissions"]
        .as_array()
        .ok_or(INVALID_SERVER)?
        .iter()
        .filter_map(|permission| permission.get("network"));
    let host = hosts.next().and_then(Value::as_str).ok_or(INVALID_SERVER)?;
    if hosts.next().is_some() {
        return Err(INVALID_SERVER);
    }
    // The packer checks DNS syntax. Leave space for ":track:" and a 64-byte ID.
    if host.len() > 185
        || host == "home.arpa"
        || [".localhost", ".local", ".internal", ".home.arpa"].iter().any(|suffix| host.ends_with(suffix))
    {
        return Err("Use a supported DNS name of at most 185 characters in plugin.json and rebuild the plugin.");
    }
    Ok(host)
}

type Reply = Result<Value, &'static str>;

#[derive(Serialize, Deserialize)]
enum Lookup {
    Albums(u32),
    Songs(u32),
    Album(String, u32),
    Song(String),
}

fn dispatch(request: Request, host: &str, key: impl Fn(&str) -> Result<String, &'static str>) -> Reply {
    let mut input = request.params;
    if request.method == "resume" {
        let lookup = serde_json::from_value(input["state"].take()).map_err(|_| INVALID)?;
        let text = input["result"]["text"].as_str().ok_or(INVALID)?;
        let response: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
        return finish(host, lookup, &response["subsonic-response"], key);
    }
    let params = &input["params"];
    if request.method != "interface.call" || !params.is_object() {
        return Err("Expected an interface call.");
    }
    let method = input["method"].as_str().ok_or("Missing method")?;
    let interface = if method == "resolve" { "honeyamp.playback" } else { "honeyamp.music-source" };
    if input["interface"] != interface {
        return Err("Unsupported interface.");
    }
    let cursor = match params.get("cursor") {
        None | Some(Value::Null) => None,
        Some(value) => Some(value.as_str().ok_or("Invalid cursor")?),
    };
    let page = page_index(cursor, MAX_PAGE)?;
    let offset = page * PAGE;
    let limit = PAGE + 1;
    let id = || params["id"].as_str().ok_or("Missing ID");
    let (state, endpoint, query) = match method {
        "describe" => {
            return Ok(json!({
                "name":"Navidrome","icon":"cloud","search":true,
                "tabs":[{"id":"tracks","title":"Tracks"},{"id":"albums","title":"Albums"}]
            }));
        }
        "browse" if params["tab"] == "albums" => {
            (Lookup::Albums(page), "getAlbumList2", format!("type=alphabeticalByName&size={limit}&offset={offset}"))
        }
        "browse" | "search" => {
            let query = if method == "search" {
                let raw = params["query"].as_str().ok_or("Missing query")?.trim();
                if raw.is_empty() || raw.chars().count() > 512 || raw.chars().any(char::is_control) {
                    return Err("Invalid search text.");
                }
                encode(raw)
            } else if params["tab"] == "tracks" {
                String::new()
            } else {
                return Err("Unknown tab.");
            };
            (
                Lookup::Songs(page),
                "search3",
                format!("query={query}&artistCount=0&albumCount=0&songCount={limit}&songOffset={offset}"),
            )
        }
        "detail" | "resolve" => {
            let album = method == "detail";
            let prefix = if album { "album" } else { "track" };
            let raw = id()?.strip_prefix(&format!("{host}:{prefix}:")).filter(|s| valid_id(s)).ok_or(UNAVAILABLE)?;
            let (lookup, method) = if album {
                (Lookup::Album(raw.into(), page), "getAlbum")
            } else {
                (Lookup::Song(raw.into()), "getSong")
            };
            (lookup, method, format!("id={raw}"))
        }
        _ => return Err("Unsupported method."),
    };
    let path = path(endpoint, &query, &key(host)?);
    Ok(json!({"$call":{"method":"http.get","params":{"host":host,"path":path},"state":state}}))
}

fn path(method: &str, params: &str, key: &str) -> String {
    format!("/rest/{method}.view?v=1.16.1&c=honeyamp&f=json&{params}&apiKey={key}")
}

fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => encoded.push(byte as char),
            _ => write!(encoded, "%{byte:02X}").unwrap(),
        }
    }
    encoded
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && !credential::contains_key(id)
        && id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn finish(host: &str, lookup: Lookup, data: &Value, key: impl Fn(&str) -> Result<String, &'static str>) -> Reply {
    match data["status"].as_str() {
        Some("ok") => {}
        Some("failed") => {
            return Err(match data["error"]["code"].as_u64() {
                Some(40..=44) => "Navidrome rejected the player API key.",
                Some(50) => "Navidrome denied access.",
                Some(70) => UNAVAILABLE,
                _ => "Navidrome could not complete the request.",
            });
        }
        _ => return Err(INVALID),
    }
    let (rows, page, albums, skip) = match lookup {
        Lookup::Song(id) => {
            let song = &data["song"];
            if !valid_id(&id) || song["id"] != id {
                return Err(UNAVAILABLE);
            }
            let extension = extension(song).ok_or("Unsupported audio format.")?;
            let format = if cfg!(feature = "mp3") { "mp3&maxBitRate=128" } else { "raw" };
            let url = format!("https://{host}{}", path("stream", &format!("id={id}&format={format}"), &key(host)?));
            let stream = json!({
                "sequential":true,
                "url":url,"extension":extension,"duration_ms":duration(song).ok_or(UNAVAILABLE)?,
                "title":label(&song["title"], "Untitled"),"artist":label(&song["artist"], "Unknown artist"),
                "album":label(&song["album"], "Unknown album")
            });
            return Ok(json!({"stream":stream}));
        }
        Lookup::Songs(page) => (list(&data["searchResult3"], "song")?, page, false, 0),
        Lookup::Albums(page) => (list(&data["albumList2"], "album")?, page, true, 0),
        Lookup::Album(id, page) => {
            if data["album"]["id"] != id {
                return Err(INVALID);
            }
            (list(&data["album"], "song")?, page, false, page as usize * PAGE as usize)
        }
    };
    let mut items = Vec::new();
    for row in rows.iter().skip(skip).take(PAGE as usize) {
        let id = row["id"].as_str().filter(|s| valid_id(s)).ok_or(INVALID)?;
        let kind = if albums { "album" } else { "track" };
        let title = label(&row[if albums { "name" } else { "title" }], "Untitled");
        let ms = duration(row);
        items.push(json!({
            "id":format!("{host}:{kind}:{id}"),"kind":kind,"title":title,
            "subtitle":label(&row["artist"], "Unknown artist"),"duration_ms":ms,
            "open":albums,"play":!albums && ms.is_some() && extension(row).is_some()
        }));
    }
    let next = next_cursor(page, MAX_PAGE, rows.len() > skip + items.len());
    Ok(json!({"items":items,"next_cursor":next}))
}

fn list<'a>(parent: &'a Value, field: &str) -> Result<&'a [Value], &'static str> {
    match parent.as_object().ok_or(INVALID)?.get(field) {
        None => Ok(&[]),
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(INVALID),
    }
}

fn duration(row: &Value) -> Option<u64> {
    let ms = row["duration"].as_u64()?.checked_mul(1000)?;
    (1..=u64::from(u32::MAX)).contains(&ms).then_some(ms)
}

fn extension(song: &Value) -> Option<&str> {
    if cfg!(feature = "mp3") {
        return Some("mp3");
    }
    let suffix = song["suffix"].as_str()?;
    matches!(suffix, "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac").then_some(suffix)
}

fn label(value: &Value, fallback: &str) -> String {
    let text: String = value
        .as_str()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}'))
        .collect();
    // Truncating first can leave most of a reflected key in a saved title.
    if credential::contains_key(&text) || text.contains("?apiKey=") || text.contains("&apiKey=") {
        return fallback.to_owned();
    }
    let label: String = text.chars().take(512).collect();
    if label.trim().is_empty() { fallback.to_owned() } else { label }
}

#[cfg(test)]
mod tests;
