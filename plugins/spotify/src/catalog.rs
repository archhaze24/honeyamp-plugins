use crate::demo;
use serde_json::{Value, json};

type Reply = Result<Value, String>;
const BAD: &str = "Unexpected Spotify response. Try a smaller page.";
const INVALID: &str = "Invalid Spotify item or cursor.";

pub fn describe(sample: bool) -> Value {
    let name = if sample { "Spotify · Sample data" } else { "Spotify" };
    json!({"name":name,"icon":"cloud","search":true,"tabs":[
        {"id":"albums","title":"Albums"},{"id":"artists","title":"Artists"},
        {"id":"liked","title":"Liked songs"},{"id":"playlists","title":"Spotify playlists"},
        {"id":"top","title":"Top tracks"},{"id":"queue","title":"Connect queue"}
    ]})
}

pub fn split(id: &str) -> Result<(&str, &str), String> {
    let (kind, key) = id.split_once(':').ok_or(INVALID)?;
    if !matches!(kind, "track" | "album" | "artist" | "playlist") || !valid_key(key) {
        return Err(INVALID.into());
    }
    Ok((kind, key))
}

fn valid_key(s: &str) -> bool {
    s.len() == 22 && s.bytes().all(|c| c.is_ascii_alphanumeric())
}

pub fn request(call: &Value, settings: &Value) -> Reply {
    let sample = settings["sample"] == true;
    if call["method"] == "describe" {
        let mut source = describe(sample);
        if !sample && settings["soloist-consent"] == true {
            source["tabs"].as_array_mut().unwrap().push(json!({"id":"soloist","title":"Soloist queue"}));
        }
        return Ok(source);
    }
    let p = &call["params"];
    if call["method"] == "browse" && p["tab"] == "soloist" {
        return crate::soloist::queue(settings, &p["cursor"]);
    }
    if call["method"] == "detail" && p["id"] == "retry-albums" {
        return request(&json!({"method":"browse","params":{"tab":"albums"}}), settings);
    }
    let cursor = match &p["cursor"] {
        Value::Null => "",
        Value::String(s) => s.as_str(),
        _ => return Err(INVALID.into()),
    };
    let followed = call["method"] == "browse" && p["tab"] == "artists";
    let offset = if cursor.is_empty() || followed {
        0
    } else {
        cursor.parse::<u32>().ok().filter(|n| *n <= 1_000_000).ok_or(INVALID)?
    };
    let mut limit = settings["page-size"].as_u64().unwrap_or(10).clamp(2, 10) as u32;
    let (view, path) = match call["method"].as_str() {
        Some("browse") => match p["tab"].as_str() {
            Some("liked") => ("liked", "me/tracks".into()),
            Some("albums") => ("albums", "me/albums".into()),
            Some("playlists") => ("playlists", "me/playlists".into()),
            Some("top") => ("top", "me/top/tracks".into()),
            Some("queue") => ("queue", "me/player/queue".into()),
            Some("artists") => ("artists", "me/following?type=artist".into()),
            _ => return Err(INVALID.into()),
        },
        Some("detail") => {
            let raw = p["id"].as_str().ok_or(INVALID)?;
            let (kind, id) = split(if sample { raw.strip_prefix("sample:").ok_or(INVALID)? } else { raw })?;
            match kind {
                "album" => (kind, format!("albums/{id}/tracks")),
                "artist" => (kind, format!("artists/{id}/albums")),
                "playlist" => (kind, format!("playlists/{id}/items")),
                _ => (kind, format!("tracks/{id}")),
            }
        }
        Some("search") => {
            let query = p["query"]
                .as_str()
                .map(str::trim)
                .filter(|q| !q.is_empty() && q.chars().count() <= 512 && !q.contains(char::is_control))
                .ok_or(INVALID)?;
            if offset >= 1000 {
                return Err(INVALID.into());
            }
            limit = limit.min(1000 - offset);
            let q = form_urlencoded::Serializer::new(String::new()).append_pair("q", query).finish();
            ("search", format!("search?{q}&type=track,album,artist,playlist"))
        }
        _ => return Err(INVALID.into()),
    };
    let mut path = format!("/v1/{path}");
    if followed {
        path.push_str(&format!("&limit={limit}"));
        if !cursor.is_empty() {
            if !valid_key(cursor) {
                return Err(INVALID.into());
            }
            path.push_str(&format!("&after={cursor}"));
        }
    } else if !matches!(view, "track" | "queue") {
        let sep = if path.contains('?') { '&' } else { '?' };
        path.push_str(&format!("{sep}limit={limit}&offset={offset}"));
    } else if !cursor.is_empty() {
        return Err(INVALID.into());
    }
    let state = json!({"view":view,"offset":offset,"limit":limit,"cursor":cursor,"sample":sample});
    if sample {
        return page(&state, &demo::response(&state, p));
    }
    Ok(json!({"$call":{"method":"account.request","params":{"path":path},"state":state,"on_error":true}}))
}

pub fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(500).collect()
}

fn artwork(item: &Value) -> Option<&str> {
    let images = item["images"].as_array().or_else(|| item["album"]["images"].as_array())?;
    images
        .iter()
        .filter_map(|im| {
            let url = im["url"].as_str()?;
            let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
            if !matches!(host, "i.scdn.co" | "mosaic.scdn.co" | "image-cdn-ak.spotifycdn.com")
                || path.is_empty()
                || path.len() > 1024
                || !path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b))
            {
                return None;
            }
            Some((im["width"].as_u64().unwrap_or(640).abs_diff(300), url))
        })
        .min_by_key(|pair| pair.0)
        .map(|pair| pair.1)
}

fn row(item: &Value, sample: bool) -> Option<Value> {
    let kind = item["type"].as_str()?;
    let key = item["id"].as_str()?;
    let id = format!("{kind}:{key}");
    split(&id).ok()?;
    if item["is_local"] == true {
        return None;
    }
    let title = clean(item["name"].as_str()?);
    if title.is_empty() {
        return None;
    }
    let mut parts = vec![if sample { "Sample" } else { "Spotify" }.to_owned(), kind.to_owned()];
    if item["explicit"] == true {
        parts.push("Explicit".into())
    }
    if let Some(artists) = item["artists"].as_array() {
        parts.extend(artists.iter().take(4).filter_map(|a| a["name"].as_str().map(clean)));
    }
    for s in [&item["album"]["name"], &item["release_date"], &item["owner"]["display_name"]] {
        if let Some(text) = s.as_str() {
            parts.push(clean(text))
        }
    }
    let blocked = item["is_playable"] == false || item["restrictions"]["reason"].is_string();
    let mut result =
        json!({"id":id,"kind":kind,"title":title,"subtitle":clean(&parts.join(" · ")),"open":true,"play":false});
    if sample {
        result["id"] = format!("sample:{id}").into()
    }
    if blocked {
        result["id"] = format!("unavailable:{key}").into();
        result["subtitle"] = "Unavailable on Spotify".into();
        result["open"] = false.into();
    }
    if let Some(ms) = item["duration_ms"].as_u64().filter(|n| *n > 0) {
        result["duration_ms"] = ms.into()
    }
    if !sample && let Some(url) = artwork(item) {
        result["artwork"] = url.into()
    }
    Some(result)
}

pub fn page(state: &Value, data: &Value) -> Reply {
    let view = state["view"].as_str().ok_or(BAD)?;
    let sample = state["sample"] == true;
    let offset = state["offset"].as_u64().ok_or(BAD)?;
    let limit = state["limit"].as_u64().ok_or(BAD)?;
    let mut rows = Vec::new();
    let mut next = None;
    let mut add = |item: &Value| {
        let i = rows.len();
        let fallback = || json!({"kind":"track","id":format!("missing-{offset}-{i}"),"title":"Unavailable item","subtitle":"Removed, local or unsupported"});
        rows.push(row(item, sample).unwrap_or_else(fallback))
    };
    match view {
        "track" => {
            if !data["album"].is_object() {
                return Err(BAD.into());
            }
            add(&data["album"]);
            for artist in data["artists"].as_array().ok_or(BAD)?.iter().take(99) {
                add(artist)
            }
        }
        "queue" => {
            if data["currently_playing"].is_object() {
                add(&data["currently_playing"])
            }
            for item in data["queue"].as_array().ok_or(BAD)?.iter().take(99) {
                add(item)
            }
        }
        _ => {
            let groups: Vec<_> = match view {
                "search" => {
                    ["tracks", "albums", "artists", "playlists"].iter().filter_map(|key| data.get(*key)).collect()
                }
                "artists" => vec![&data["artists"]],
                _ => vec![data],
            };
            if groups.is_empty() {
                return Err(BAD.into());
            }
            for group in groups {
                let items = group["items"].as_array().ok_or(BAD)?;
                for item in items {
                    let inner = match view {
                        "liked" => &item["track"],
                        "albums" => &item["album"],
                        "playlist" => item.get("item").unwrap_or(&item["track"]),
                        _ => item,
                    };
                    add(inner);
                }
                if group["next"].is_string() && !items.is_empty() {
                    if view == "artists" {
                        if let Some(after) =
                            group["cursors"]["after"].as_str().filter(|s| valid_key(s) && state["cursor"] != *s)
                        {
                            next = Some(after.to_string())
                        }
                    } else if let Some(n) =
                        offset.checked_add(limit).filter(|n| *n <= 1_000_000 && (view != "search" || *n < 1000))
                    {
                        next = Some(n.to_string())
                    }
                }
            }
        }
    }
    if view == "queue"
        && data["currently_playing"].is_object()
        && let Some(first) = rows.first_mut()
    {
        let subtitle = first["subtitle"].as_str().unwrap_or_default();
        first["subtitle"] = clean(&format!("Now playing · {subtitle}")).into();
    }
    if rows.len() > 100 {
        return Err(BAD.into());
    }
    let layout = if matches!(view, "albums" | "artists" | "artist" | "playlists" | "track") { "grid" } else { "rows" };
    Ok(json!({"layout":layout,"items":rows,"next_cursor":next}))
}
