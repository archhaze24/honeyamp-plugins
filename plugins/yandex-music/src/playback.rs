use super::*;
use honeyamp_yandex_music::{Error, response};
use serde::Deserialize;

pub fn message(e: Error) -> String {
    match e {
        Error::Guest | Error::SignIn => SIGN_IN,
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
    track_parts(id).map(|(track, _)| track)
}

pub fn track_parts(id: &Value) -> Result<(&str, Option<&str>), String> {
    let raw = id.as_str().and_then(|s| s.strip_prefix("track:")).ok_or("Invalid Yandex Music track")?;
    let (n, album) = raw.split_once(":album:").map_or((raw, None), |(n, a)| (n, Some(a)));
    if std::iter::once(n).chain(album).any(|s| !digits(s) || s.starts_with('0')) {
        return Err("Invalid Yandex Music track".into());
    }
    Ok((n, album))
}

pub fn select_release(track: &mut Value, album: &str) -> bool {
    let Some(albums) = track["albums"].as_array_mut() else { return false };
    let Some(index) = albums.iter().position(|a| number(&a["id"]).as_deref() == Some(album)) else { return false };
    albums.swap(0, index);
    let cover = artwork_sources(&albums[0]).find(|uri| image_url(uri).is_some()).map(str::to_owned);
    if let Some(uri) = cover {
        track["coverUri"] = json!(uri);
    }
    true
}

// Liked tracks use an index. Playlist pages also include their page number.
fn missing_row(id: &Value) -> bool {
    let Some(slot) = id.as_str().and_then(|s| s.strip_prefix("missing:")) else { return false };
    match slot.split_once(':') {
        Some((page, index)) => digits(page) && digits(index),
        None => digits(slot),
    }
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
    // Keep every original position in the continuation for metadata and likes.
    // Only the request to the service needs to skip rows with no track ID.
    let numbers = ids
        .iter()
        .filter(|id| method != "metadata" || !missing_row(id))
        .map(|id| {
            let (track, album) = track_parts(id)?;
            Ok(album.map_or_else(|| track.to_string(), |a| format!("{track}:{a}")))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if numbers.is_empty() {
        return Ok(Value::Array(vec![Value::Null; ids.len()]));
    }
    account(
        format!("/tracks?track-ids={}", numbers.join(",")),
        json!({"op":"audio:tracks","ids":ids,"resolve":method=="resolve"}),
    )
}

fn credits(item: &Value) -> String {
    array(&item["artists"])
        .iter()
        .map(|a| label(&a["name"]))
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
        .chars()
        .take(512)
        .collect()
}

pub fn stream(t: &Value) -> Option<Value> {
    if t["available"] == false {
        return None;
    }
    let title = item_title("track", t)?;
    let mut artist = credits(t);
    let mut album = item_title("album", &t["albums"][0]).unwrap_or_default();
    if artist.is_empty() {
        artist = "Unknown artist".into();
    }
    if album.is_empty() {
        album.clone_from(&title);
    }
    let ms = t["durationMs"].as_u64().filter(|n| *n > 0)?;
    let mut metadata = json!({"title":title,"artist":artist,"album":album,"duration_ms":ms,"extension":"mp3"});
    if let Some(url) = artwork(t) {
        metadata["artwork"] = json!(url);
    }
    add_relations(&mut metadata, t);
    Some(metadata)
}

pub fn release_details(metadata: &mut Value, album: &Value) {
    if let Some(year) = album["year"].as_u64().filter(|n| (1..=9999).contains(n)) {
        metadata["year"] = json!(year);
    }
    add_position(metadata, &album["trackPosition"]);
}

fn metadata(row: &Value, id: &Value, state: &Value) -> Option<Value> {
    let mut track = std::borrow::Cow::Borrowed(row);
    if let (_, Some(album)) = track_parts(id).ok()?
        && !select_release(track.to_mut(), album)
    {
        return None;
    }
    let mut metadata = stream(&track)?;
    if state["release_metadata"] == true {
        let album = &track["albums"][0];
        release_details(&mut metadata, album);
        if state["download_metadata"] == true {
            let artist = credits(album);
            if !artist.is_empty() {
                metadata["album_artist"] = json!(artist);
            }
            let genre = genres::title(&label(&album["genre"]), false);
            if !genre.trim().is_empty() && genre.chars().count() <= 512 {
                metadata["genre"] = json!(genre);
            }
        }
    }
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
    let (n, album) = track_parts(id).ok()?;
    array(rows).iter().find(|t| number(&t["id"]).as_deref() == Some(n) && has_album(t, album))
}

fn has_album(track: &Value, album: Option<&str>) -> bool {
    album.is_none_or(|a| array(&track["albums"]).iter().any(|r| number(&r["id"]).as_deref() == Some(a)))
}

fn batch(rows: &Value, state: &Value) -> Value {
    // The service can return several editions of one recording, in any order.
    let mut index = std::collections::BTreeMap::<_, Vec<_>>::new();
    for row in array(rows) {
        if let Some(id) = number(&row["id"]) {
            index.entry(id).or_default().push(row);
        }
    }
    let lookup = |id: &Value| {
        let (track, album) = track_parts(id).ok()?;
        let row = index.get(track)?.iter().find(|t| has_album(t, album))?;
        metadata(row, id, state)
    };
    Value::Array(
        array(&state["ids"])
            .iter()
            .map(|id| {
                let mut row = Value::Null;
                if let Some(stream) = lookup(id) {
                    row["stream"] = stream;
                }
                row
            })
            .collect(),
    )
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
            let Some(metadata) = find(&rows, id).and_then(|row| metadata(row, id, state)) else {
                return Ok(json!({"unavailable":true}));
            };
            variants(id, &metadata, false)
        }
        "audio:tracks" => Ok(batch(&rows, state)),
        "audio:variants" => {
            let Some((bitrate, host, path)) = array(&rows)
                .iter()
                .filter(|v| {
                    v["preview"] == false
                        && v["codec"] == "mp3"
                        && v["key"].is_null()
                        && v.get("transport").is_none_or(|transport| transport == "raw")
                })
                .filter_map(|v| {
                    let url = v["downloadInfoUrl"].as_str()?.strip_prefix("https://")?;
                    let (host, path) = url.split_at(url.find('/')?);
                    if !matches!(host, "storage.mds.yandex.net" | "api.music.yandex.net") {
                        return None;
                    }
                    (path.starts_with('/')
                        && !path.starts_with("//")
                        && !path.contains(['#', '\\'])
                        && !path.contains(char::is_control))
                    .then_some((v["bitrateInKbps"].as_u64().unwrap_or(0), host, path))
                })
                .max_by_key(|v| v.0)
            else {
                return Ok(json!({"unavailable":true}));
            };
            let mut next = state.clone();
            next["op"] = json!("audio:location");
            if (1..=u32::MAX as u64).contains(&bitrate) {
                next["bitrate_kbps"] = json!(bitrate);
            }
            Ok(
                json!({"$call":{"method":"http.get","params":{"host":host,"path":path,"include_status":true},"state":next}}),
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
    if !matches!(loc.host.as_str(), "mds.storage.yandex.net" | "api.music.yandex.net")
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
