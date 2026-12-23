use crate::demo;
use serde_json::{Value, json};

type Reply = Result<Value, String>;
const BAD: &str = "Unexpected Spotify response. Try a smaller page.";
const INVALID: &str = "Invalid Spotify item or cursor.";

pub fn describe(sample: bool) -> Value {
    let name = if sample { "Spotify · Sample data" } else { "Spotify" };
    let mut source = json!({"name":name,"icon":"cloud","search":true,"tabs":[
        {"id":"albums","title":"Albums"},{"id":"artists","title":"Artists"},
        {"id":"liked","title":"Liked songs"},{"id":"playlists","title":"Playlists"}
    ]});
    if !sample {
        source["tabs"].as_array_mut().unwrap().insert(0, json!({"id":"home","title":"Home"}));
    }
    source
}

pub fn split(id: &str) -> Result<(&str, &str), String> {
    let (kind, key) = id.split_once(':').ok_or(INVALID)?;
    if !matches!(kind, "track" | "album" | "artist" | "playlist") || !valid_key(key) {
        return Err(INVALID.into());
    }
    Ok((kind, key))
}

pub(crate) fn valid_key(s: &str) -> bool {
    s.len() == 22 && s.bytes().all(|c| c.is_ascii_alphanumeric())
}

pub fn request(call: &Value, settings: &Value) -> Reply {
    let sample = settings["sample"] == true;
    let p = &call["params"];
    let soloist = !sample && settings["soloist-consent"] == true;
    let local = settings["player"] == "Soloist";
    let service = if sample {
        None
    } else if local {
        soloist.then_some("soloist-session")
    } else if settings["player"] == "librespot" {
        Some("librespot-session")
    } else {
        Some("connect-session")
    };
    if call["method"] == "describe" {
        let mut source = describe(sample);
        if p["roles"] == true {
            let home = if sample { "albums" } else { "home" };
            source["roles"] = json!({"home":home,"albums":"albums","artists":"artists",
                "playlists":"playlists","favorites":"liked"});
            if !sample && p["links"] == true {
                source["playlists_detail"] = "tab:playlists".into();
            }
        }
        if let Some(action) = service {
            honeyamp_plugin_sdk::source::external_service(p, &mut source, action);
        }
        return Ok(source);
    }
    if soloist && call["method"] == "browse" && p["tab"] == "soloist" {
        return crate::soloist::queue(settings, &p["cursor"]);
    }
    let cursor = match &p["cursor"] {
        Value::Null => "",
        Value::String(s) => s.as_str(),
        _ => return Err(INVALID.into()),
    };
    let followed = call["method"] == "browse" && p["tab"] == "artists";
    let offset = if cursor.is_empty() || followed || (call["method"] == "browse" && p["tab"] == "home") {
        0
    } else {
        cursor.parse::<u32>().ok().filter(|n| *n <= 1_000_000).ok_or(INVALID)?
    };
    let mut limit = settings["page-size"].as_u64().unwrap_or(10).clamp(2, 10) as u32;
    let mut state = json!({"offset":offset,"cursor":cursor,"sample":sample,"play_tracks":service.is_some() && p["external_service"] == true});
    for flag in ["links", "subject", "explicit", "rank", "liked_collection", "cache_reads"] {
        if p[flag] == true {
            state[flag] = true.into();
        }
    }
    let id = p["id"].as_str().unwrap_or_default();
    let tab = match call["method"].as_str() {
        Some("browse") => p["tab"].as_str(),
        Some("detail") if !sample => {
            id.strip_prefix("tab:").filter(|tab| matches!(*tab, "albums" | "liked" | "playlists"))
        }
        _ => None,
    };
    let more = id.strip_prefix("results:").filter(|_| call["method"] == "detail");
    let (view, path) = match call["method"].as_str() {
        _ if tab.is_some() => match tab {
            Some("home") if !sample => {
                state["liked_sections"] = (p["liked_sections"] == true).into();
                return crate::home::start(state, limit, cursor);
            }
            Some("liked") => ("liked", "me/tracks".into()),
            Some("albums") => ("albums", "me/albums".into()),
            Some("playlists") => ("playlists", "me/playlists".into()),
            Some("top") => ("top", "me/top/tracks".into()),
            Some("queue") => ("queue", "me/player/queue".into()),
            Some("artists") => ("artists", "me/following?type=artist".into()),
            _ => return Err(INVALID.into()),
        },
        Some("detail") if more.is_none() => {
            let raw = p["id"].as_str().ok_or(INVALID)?;
            let (kind, id) = split(if sample { raw.strip_prefix("sample:").ok_or(INVALID)? } else { raw })?;
            state["id"] = raw.into();
            match kind {
                "album" => (kind, format!("albums/{id}/tracks")),
                "artist" => (kind, format!("artists/{id}/albums")),
                "playlist" => (kind, format!("playlists/{id}/items")),
                _ => (kind, format!("tracks/{id}")),
            }
        }
        Some("search" | "detail") => {
            let (types, query) = if let Some(more) = more {
                let (kind, query) = more.split_once(':').ok_or(INVALID)?;
                if !matches!(kind, "track" | "album" | "artist" | "playlist") {
                    return Err(INVALID.into());
                }
                state["category"] = kind.into();
                (kind, Some(query))
            } else {
                ("track,album,artist,playlist", p["query"].as_str())
            };
            let query = query
                .map(str::trim)
                .filter(|q| {
                    !q.is_empty()
                        && q.chars().count() <= 512
                        && !q.contains(char::is_control)
                        && !q.contains(['\u{2028}', '\u{2029}'])
                })
                .ok_or(INVALID)?;
            if offset >= 1000 {
                return Err(INVALID.into());
            }
            limit = limit.min(1000 - offset);
            if p["links"] == true
                && query.chars().count() + "results:playlist:".len() <= 256
                && offset == 0
                && more.is_none()
            {
                state["query"] = query.into();
            }
            let q = form_urlencoded::Serializer::new(String::new()).append_pair("q", query).finish();
            ("search", format!("search?{q}&type={types}"))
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
    state["view"] = view.into();
    state["limit"] = limit.into();
    if sample {
        return page(&state, &demo::response(&state, p));
    }
    Ok(metadata(state, path))
}

pub fn metadata(state: Value, path: String) -> Value {
    let mut params = json!({"path":path});
    if state["cache_reads"] == true && state["view"] != "queue" {
        params["cache_read"] = true.into();
        if matches!(state["view"].as_str(), Some("album" | "artist" | "track" | "more")) {
            params["cache_disk"] = true.into();
        }
    }
    json!({"$call":{"method":"account.request","params":params,"state":state,"on_error":true}})
}

pub fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(500).collect()
}

pub(crate) fn artwork(item: &Value) -> Option<&str> {
    sized_artwork(item, 300)
}

pub(crate) fn large_artwork(item: &Value) -> Option<&str> {
    sized_artwork(item, 640)
}

fn sized_artwork(item: &Value, target: u64) -> Option<&str> {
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
            Some((im["width"].as_u64().unwrap_or(640).abs_diff(target), url))
        })
        .min_by_key(|pair| pair.0)
        .map(|pair| pair.1)
}

pub(crate) fn row(item: &Value, state: &Value) -> Option<Value> {
    let sample = state["sample"] == true;
    let prefix = if sample { "sample:" } else { "" };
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
    let mut parts = Vec::new();
    if item["explicit"] == true && state["explicit"] != true {
        parts.push("Explicit".into())
    }
    if let Some(artists) = item["artists"].as_array() {
        let names = artists.iter().take(4).filter_map(|a| a["name"].as_str().map(clean)).collect::<Vec<_>>();
        if !names.is_empty() {
            parts.push(names.join(", "));
        }
    }
    for s in [&item["album"]["name"], &item["owner"]["display_name"]] {
        if let Some(text) = s.as_str() {
            parts.push(clean(text))
        }
    }
    if let Some(year) = item["release_date"]
        .as_str()
        .and_then(|date| date.get(..4))
        .filter(|year| year.bytes().all(|b| b.is_ascii_digit()))
    {
        parts.push(year.to_owned());
    }
    if parts.is_empty() || sample {
        parts.push(if sample { "Sample" } else { "Spotify" }.into());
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
        return Some(result);
    }
    if matches!(state["view"].as_str(), Some("liked" | "albums" | "artists")) {
        result["liked"] = true.into();
    }
    if let Some(artist) = item["artists"][0]["id"].as_str().filter(|s| valid_key(s)) {
        result["artist_id"] = format!("{prefix}artist:{artist}").into();
    }
    if kind == "track" {
        result["play"] = (state["play_tracks"] == true && !sample).into();
        if state["explicit"] == true && item["explicit"] == true {
            result["explicit"] = true.into();
        }
        if state["view"] == "album" {
            result["album_id"] = state["id"].clone();
        } else if let Some(album) = item["album"]["id"].as_str().filter(|s| valid_key(s)) {
            result["album_id"] = format!("{prefix}album:{album}").into();
        }
        for (field, key) in [("disc_number", "disc"), ("track_number", "number")] {
            if let Some(n) = item[field].as_u64().filter(|n| (1..=u32::MAX as u64).contains(n)) {
                result[key] = n.into();
            }
        }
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
    let offset = state["offset"].as_u64().ok_or(BAD)?;
    let limit = state["limit"].as_u64().ok_or(BAD)?;
    let mut rows = Vec::new();
    let mut next = None;
    let mut sections = Vec::new();
    let mut links = Vec::new();
    let category = state["category"].as_str();
    let add = |rows: &mut Vec<Value>, item: &Value| {
        let i = rows.len();
        let fallback = || json!({"kind":"track","id":format!("missing-{offset}-{i}"),"title":"Unavailable item","subtitle":"Removed, local or unsupported"});
        let mut result = row(item, state).unwrap_or_else(fallback);
        if result["play"] == true
            && matches!(view, "album" | "playlist")
            && let Some((kind, key)) = state["id"].as_str().and_then(|id| split(id).ok())
            && kind == view
        {
            result["event_context"] = format!("{kind}_{key}_{}", offset + i as u64).into();
        }
        if view == "top" && state["rank"] == true {
            result["rank"] = (offset + i as u64 + 1).into();
        }
        rows.push(result);
    };
    match view {
        "track" => {
            if !data["album"].is_object() {
                return Err(BAD.into());
            }
            add(&mut rows, &data["album"]);
            for artist in data["artists"].as_array().ok_or(BAD)?.iter().take(99) {
                add(&mut rows, artist)
            }
        }
        "queue" => {
            if data["currently_playing"].is_object() {
                add(&mut rows, &data["currently_playing"])
            }
            for item in data["queue"].as_array().ok_or(BAD)?.iter().take(99) {
                add(&mut rows, item)
            }
        }
        _ => {
            let groups: Vec<_> = match view {
                "search" => {
                    [("track", "Tracks"), ("album", "Albums"), ("artist", "Artists"), ("playlist", "Playlists")]
                        .into_iter()
                        .filter(|(kind, _)| category.is_none_or(|selected| selected == *kind))
                        .filter_map(|(kind, title)| data.get(format!("{kind}s")).map(|group| (kind, title, group)))
                        .collect()
                }
                "artists" => vec![("", "", &data["artists"])],
                _ => vec![("", "", data)],
            };
            if groups.is_empty() {
                return Err(BAD.into());
            }
            for (kind, title, group) in groups {
                let items = group["items"].as_array().ok_or(BAD)?;
                if view == "search" && category.is_none() && !items.is_empty() {
                    let layout = if kind == "track" { "rows" } else { "grid" };
                    sections.push(json!({"title":title,"layout":layout,"start":rows.len()}));
                    if let Some(query) = state["query"].as_str()
                        && group["next"].is_string()
                    {
                        links.push(json!({"title":title,"id":format!("results:{kind}:{query}")}));
                    }
                }
                for item in items {
                    let inner = match view {
                        "liked" => &item["track"],
                        "albums" => &item["album"],
                        "playlist" => item.get("item").unwrap_or(&item["track"]),
                        _ => item,
                    };
                    add(&mut rows, inner);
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
    let grid = matches!(view, "albums" | "artists" | "artist" | "playlists" | "track")
        || matches!(category, Some("artist" | "album" | "playlist"));
    let layout = if grid { "grid" } else { "rows" };
    let mut result = json!({"layout":layout,"items":rows});
    if !sections.is_empty() {
        result["sections"] = sections.into();
    }
    if !links.is_empty() {
        result["links"] = links.into();
    } else {
        result["next_cursor"] = next.into();
    }
    if state["liked_collection"] == true && matches!(view, "albums" | "artists" | "liked") {
        result["liked_collection"] = true.into();
    }
    let subject = match view {
        "track" if state["links"] == true => row(data, state),
        "artist" if state["links"] == true && offset == 0 => data["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|album| album["artists"].as_array())
            .flatten()
            .filter_map(|artist| row(artist, state))
            .find(|artist| artist["id"] == state["id"]),
        _ => None,
    };
    if let Some(subject) = subject {
        result["heading"] =
            json!({"title":subject["title"],"subtitle":subject["subtitle"],"artwork":subject["artwork"]});
        if view == "track"
            && subject["artist_id"].is_string()
            && let Some(name) = data["artists"][0]["name"].as_str().map(clean).filter(|s| !s.is_empty())
        {
            result["heading"]["subtitle"] = name.into();
        }
        if state["subject"] == true && subject["id"] == state["id"] {
            result["subject"] = subject;
        }
    }
    Ok(result)
}
