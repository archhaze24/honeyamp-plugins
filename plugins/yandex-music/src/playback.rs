use super::*;
use honeyamp_yandex_music::{Error, response};
use serde::Deserialize;

pub fn message(e: Error) -> String {
    match e {
        Error::Guest | Error::SignIn => "Sign in to Yandex Music.",
        Error::Denied => "Yandex Music denied access. Check your account and subscription.",
        Error::RateLimited => "Too many requests. Try again later.",
        Error::Expired => "This item is no longer available.",
        Error::Unsupported => "No supported full track is available for this account.",
        Error::Invalid => "Unexpected response from Yandex Music.",
    }
    .into()
}

pub fn account(path: String, state: Value) -> Reply {
    Ok(json!({"$call":{"method":"account.request","params":{"path":path},"state":state}}))
}

pub fn track_id(id: &Value) -> Result<&str, String> {
    id.as_str()
        .and_then(|s| s.strip_prefix("track:"))
        .filter(|n| digits(n) && !n.starts_with('0'))
        .ok_or_else(|| "Invalid Yandex Music track".into())
}

pub fn request(method: &str, params: &Value) -> Reply {
    let ids = match method {
        "resolve" => std::slice::from_ref(&params["id"]),
        "metadata" => array(&params["ids"]),
        _ => return Err("Unknown playback method".into()),
    };
    if !(1..=100).contains(&ids.len()) {
        return Err("Expected 1 to 100 tracks".into());
    }
    let numbers = ids.iter().map(track_id).collect::<Result<Vec<_>, _>>()?;
    account(
        format!("/tracks?track-ids={}", numbers.join(",")),
        json!({"op":"audio:tracks","ids":ids,"resolve":method=="resolve"}),
    )
}

pub fn stream(t: &Value) -> Option<Value> {
    if t["available"] == false {
        return None;
    }
    let title = label(&t["title"]);
    let mut artist =
        array(&t["artists"]).iter().map(|a| label(&a["name"])).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ");
    let mut album = label(&t["albums"][0]["title"]);
    if title.is_empty() {
        return None;
    }
    if artist.is_empty() {
        artist = "Unknown artist".into();
    }
    if album.is_empty() {
        album.clone_from(&title);
    }
    let ms = t["durationMs"].as_u64().filter(|n| *n > 0)?;
    let mut metadata = json!({"title":title,"artist":artist.chars().take(512).collect::<String>(),"album":album,"duration_ms":ms,"extension":"mp3"});
    if let Some(url) = artwork(t) {
        metadata["artwork"] = json!(url);
    }
    add_relations(&mut metadata, t);
    Some(metadata)
}

pub fn strip_details(reply: &mut Value) {
    fn strip(item: &mut Value) {
        if let Some(stream) = item.get_mut("stream").and_then(Value::as_object_mut) {
            for key in ["artwork", "artist_id", "album_id", "bitrate_kbps"] {
                stream.remove(key);
            }
        }
    }
    strip(reply);
    let rows =
        if reply.is_array() { reply.as_array_mut() } else { reply.get_mut("items").and_then(Value::as_array_mut) };
    for item in rows.into_iter().flatten() {
        strip(item);
    }
}

pub fn find<'a>(rows: &'a Value, id: &Value) -> Option<&'a Value> {
    let n = track_id(id).ok()?;
    array(rows).iter().find(|t| number(&t["id"]).as_deref() == Some(n))
}

fn variants(id: &Value, stream: &Value, retried: bool) -> Reply {
    account(
        format!("/tracks/{}/download-info", track_id(id)?),
        json!({"op":"audio:variants","id":id,"stream":stream,"retried":retried}),
    )
}

pub fn resume(op: &str, state: &Value, result: &Value) -> Reply {
    if op == "audio:location" {
        return location(state, result);
    }
    let rows = response(result).map_err(message)?;
    match op {
        "audio:tracks" if state["resolve"] == true => {
            let id = &state["ids"][0];
            let metadata = find(&rows, id).and_then(stream).ok_or("Track unavailable")?;
            variants(id, &metadata, false)
        }
        "audio:tracks" => Ok(Value::Array(
            array(&state["ids"])
                .iter()
                .map(|id| find(&rows, id).and_then(stream).map_or(Value::Null, |metadata| json!({"stream":metadata})))
                .collect(),
        )),
        "audio:variants" => {
            let (bitrate, path) = array(&rows)
                .iter()
                .filter(|v| v["preview"] == false && v["codec"] == "mp3" && v["key"].is_null())
                .filter_map(|v| {
                    let path = v["downloadInfoUrl"].as_str()?.strip_prefix("https://storage.mds.yandex.net")?;
                    (path.starts_with('/')
                        && !path.starts_with("//")
                        && !path.contains(['#', '\\'])
                        && !path.contains(char::is_control))
                    .then_some((v["bitrateInKbps"].as_u64().unwrap_or(0), path))
                })
                .max_by_key(|v| v.0)
                .ok_or_else(|| message(Error::Unsupported))?;
            let mut next = state.clone();
            next["op"] = json!("audio:location");
            if (1..=u32::MAX as u64).contains(&bitrate) {
                next["bitrate_kbps"] = json!(bitrate);
            }
            Ok(
                json!({"$call":{"method":"http.get","params":{"host":"storage.mds.yandex.net","path":path,"include_status":true},"state":next}}),
            )
        }
        _ => Err("Unknown audio request".into()),
    }
}

#[derive(Deserialize)]
struct Location {
    host: String,
    path: String,
    ts: String,
    s: String,
}

fn location(state: &Value, reply: &Value) -> Reply {
    match reply["status"].as_u64() {
        Some(200) => (),
        // Older queue resolvers return only text on success and reject non-2xx
        // responses before resuming the plugin. Never ignore an explicit status.
        None if reply.as_object().is_some_and(|r| r.len() == 1 && r.contains_key("text")) => (),
        Some(401 | 403 | 404 | 410) if state["retried"] == false => {
            return variants(&state["id"], &state["stream"], true);
        }
        Some(429) => return Err(message(Error::RateLimited)),
        _ => return Err("Audio link expired. Play the track again.".into()),
    }
    let invalid = "Invalid audio location";
    let loc: Location = quick_xml::de::from_str(reply["text"].as_str().ok_or(invalid)?).map_err(|_| invalid)?;
    let path = loc.path.strip_prefix('/').ok_or(invalid)?;
    if loc.host != "mds.storage.yandex.net"
        || !(1..=32).contains(&loc.ts.len())
        || !loc.ts.bytes().all(|b| b.is_ascii_hexdigit())
        || loc.s.is_empty()
        || path.split('/').any(|p| matches!(p, "" | "." | ".."))
        || !path.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
    {
        return Err(invalid.into());
    }
    // Public protocol salt used by yandex-music's DownloadInfo for MP3 links.
    let digest = md5::compute(format!("XGRlBW9FXlekgbPrRHuSiA{path}{}", loc.s));
    let mut metadata = state["stream"].clone();
    if state["bitrate_kbps"].is_number() {
        metadata["bitrate_kbps"] = state["bitrate_kbps"].clone();
    }
    metadata["url"] = json!(format!("https://{}/get-mp3/{digest:x}/{}{}", loc.host, loc.ts, loc.path));
    Ok(json!({"stream":metadata}))
}
