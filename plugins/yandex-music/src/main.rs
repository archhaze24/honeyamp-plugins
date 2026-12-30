use honeyamp_plugin_sdk::{Request, Value, export};
use honeyamp_streaming_common::{next_cursor, page_index};
use serde_json::json;
use std::fmt::Write;
mod cache;
mod catalog;
mod discovery;
mod genres;
mod library;
mod likes;
mod locale;
mod offline;
mod playback;
mod playlist_edit;
mod playlists;
mod wave;

type Reply = Result<Value, String>;
const SIGN_IN: &str = "Sign in to this music service.";
const SIZE: u64 = 24;
const TYPES: [&str; 4] = ["track", "artist", "album", "playlist"];

fn handle(request: Request) -> Reply {
    let v = &request.params;
    if request.method == "interface.call" && v["interface"] == "honeyamp.offline" {
        return offline::request(v);
    }
    if request.method == "resume" && v["state"]["op"] == "offline:access" {
        return offline::resume(v);
    }
    if request.method == "interface.call"
        && v["interface"] == "honeyamp.music-source"
        && let Some(method @ ("playlist_choices" | "playlist_edit")) = v["method"].as_str()
    {
        return playlist_edit::start(method, &v["params"]);
    }
    if request.method == "resume" && v["state"]["op"] == "playlist_edit" {
        return playlist_edit::resume(v);
    }
    let flags = if request.method == "resume" { &request.params["state"] } else { &request.params["params"] };
    let cache_reads = flags["cache_reads"] == true;
    let capabilities = ["queue_metadata", "release_metadata", "download_metadata", "queue_ids", "known_liked"]
        .map(|key| (key, flags[key] == true));
    let mut reply = respond(request)?;
    if let Some(call) = reply.get_mut("$call") {
        for (key, enabled) in capabilities {
            if enabled {
                call["state"][key] = json!(true);
            }
        }
    }
    if cache_reads && let Some(call) = reply.get_mut("$call") {
        call["state"]["cache_reads"] = json!(true);
        if call["method"] == "account.request"
            && call["params"]["method"].is_null()
            && let Some(path) = call["params"]["path"].as_str()
            && (path == "/account/status"
                || call["state"]["op"] == "library:tracks" && path.starts_with("/tracks?track-ids=")
                || path.starts_with("/users/") && (path.contains("/likes/") || path.ends_with("/playlists/list")))
        {
            let disk = path != "/account/status" && !path.contains(['%', '\\']) && !path.split('/').any(|p| p == "..");
            call["params"]["cache_read"] = json!(true);
            if disk {
                call["params"]["cache_disk"] = json!(true);
            }
        }
    }
    Ok(reply)
}

fn respond(request: Request) -> Reply {
    let resume = request.method == "resume";
    if resume && request.params["state"]["op"] == "likes" {
        return likes::resume(request.params);
    }
    let source = request.method == "interface.call" && request.params["interface"] == "honeyamp.music-source";
    let flags = if resume { &request.params["state"] } else { &request.params["params"] };
    let display = if source {
        match flags["locale"].as_str() {
            None => Some("legacy"),
            Some(code) if code.split(['-', '_']).next() == Some("ru") => Some("ru"),
            _ => None,
        }
    } else {
        match flags["display"].as_str() {
            Some("ru") => Some("ru"),
            Some("legacy") => Some("legacy"),
            _ => None,
        }
    };
    let explicit = flags["explicit"] == true;
    let subject = flags["subject"] == true;
    let item_actions = flags["item_actions"] == true;
    let known_liked = flags["known_liked"] == true;
    let action_labels = flags["action_labels"] == true && display == Some("ru");
    let likes = flags["likes"] == true && item_actions;
    let playlist_edits = likes && flags["playlist_edits"] == true;
    let add_by_id = playlist_edits && flags["playlist_add_for_queue_ids"] == true;
    let liked_collection = flags["liked_collection"] == true;
    let liked_sections = flags["liked_sections"] == true;
    let details = flags["stream_details"] == true;
    let categories = flags["categories"] == true && flags["links"] != true;
    let links = flags["links"] == true;
    let collection_query = flags["collection_query"] == true;
    let collection_tracks = flags["collection_tracks"] == true;
    let shelves = flags["shelves"] == true;
    let roles = flags["roles"] == true;
    let add_recent = flags["playlist_add_for_recent"] == true;
    let track_radio = flags["track_radio"] == true;
    let release_separator = flags["release_separator"] == true;
    let collection = flags["collection"].clone();
    let metadata_ids = (details && item_actions && flags["op"] == "audio:tracks").then(|| flags["ids"].clone());
    let mut reply = dispatch(request)?;
    if let Some(cursor) = collection.as_u64() {
        reply = library::collection_page(reply, cursor, shelves)?;
    }
    if liked_collection {
        if reply["$call"].is_object() {
            let state = &mut reply["$call"]["state"];
            if resume
                || matches!(
                    state["tab"].as_str(),
                    Some("library-albums" | "library-artists" | "library-tracks" | "library-playlists")
                )
            {
                state["liked_collection"] = json!(true);
            }
        } else if resume && reply["items"].is_array() {
            reply["liked_collection"] = json!(true);
        }
    }
    if reply["$call"].is_object() {
        let state = &mut reply["$call"]["state"];
        if explicit {
            state["explicit"] = json!(true);
            if subject && links && matches!(state["op"].as_str(), Some("info" | "record")) {
                state["subject"] = json!(true);
            }
        }
        if liked_sections && (state["tab"] == "home" || state["home"].is_object()) {
            state["liked_sections"] = json!(true);
        }
        if state["op"] == "describe" {
            if track_radio {
                state["track_radio"] = json!(true);
            }
            if add_recent {
                state["playlist_add_for_recent"] = json!(true);
            }
            state["collection_query"] = json!(collection_query);
            state["collection_tracks"] = json!(collection_tracks);
            state["roles"] = json!(roles);
            state["release_separator"] = json!(release_separator);
        }
        if likes {
            state["likes"] = json!(true);
        }
        if playlist_edits {
            state["playlist_edits"] = json!(true);
            if add_by_id {
                state["playlist_add_for_queue_ids"] = json!(true);
            }
        }
        if action_labels {
            state["action_labels"] = json!(true);
        }
        if links {
            state["links"] = json!(true);
        }
        if details {
            state["stream_details"] = json!(true);
        }
        if categories && state["op"].as_str().is_some_and(|op| TYPES.contains(&op)) {
            state["categories"] = json!(true);
        }
    }
    if !reply["$call"].is_object() && reply["items"].is_array() {
        locale::catalog(&mut reply, display == Some("ru"), explicit);
    }
    if !details {
        playback::strip_details(&mut reply);
    }
    if item_actions && reply["$call"].is_object() {
        reply["$call"]["state"]["item_actions"] = json!(true);
    } else if !details && let Some(items) = reply.get_mut("items").and_then(Value::as_array_mut) {
        // Apply the host capability after cache reads, never to the cached copy.
        for item in items {
            if item_actions && item.is_object() {
                item["actions"] = library::actions(item);
            } else if let Some(row) = item.as_object_mut() {
                row.remove("actions");
            }
        }
    }
    if let Some(display) = display {
        if reply["$call"].is_object() {
            reply["$call"]["state"]["display"] = json!(display);
        } else if display == "legacy" {
            locale::legacy(&mut reply);
        } else {
            locale::russian(&mut reply);
            if action_labels && reply["items"].is_array() {
                reply["action_labels"] = json!({
                    "like":"Мне нравится",
                    "unlike":"Убрать лайк"
                });
            }
        }
    }
    if !reply["$call"].is_object() && item_actions {
        if details && reply["stream"].is_object() {
            reply["stream"]["actions"] = json!(["like"]);
        } else if details && (reply.is_array() || reply["items"][0]["stream"].is_object()) {
            if known_liked && let Some(rows) = reply.as_array_mut() {
                for row in rows.iter_mut().filter(|row| row["stream"].is_object()) {
                    row["stream"]["liked"] = json!(true);
                    row["stream"]["actions"] = library::like_actions(true);
                }
            } else {
                return likes::streams(reply, metadata_ids.unwrap_or_default());
            }
        } else if likes && reply["items"].is_array() {
            if playlist_edits {
                playlist_edit::offer_add(&mut reply);
                if add_by_id && !array(&reply["queue_ids"]).is_empty() {
                    reply["playlist_add_for_queue_ids"] = json!(true);
                }
            }
            return likes::catalog(reply);
        }
    }
    Ok(reply)
}

fn dispatch(request: Request) -> Reply {
    let v = request.params;
    if request.method == "player.changed" {
        return Ok(Value::Null);
    }
    if request.method == "action.run" && matches!(v["action"].as_str(), Some("like" | "unlike")) {
        return library::like(&v["context"]["selection"], v["action"] == "like");
    }
    if request.method == "action.run" && v["action"] == "check" {
        let mut call = honeyamp_yandex_music::account_status();
        call["state"] = json!({"op":"account"});
        return Ok(json!({"$call":call}));
    }
    if request.method == "resume" {
        if v["state"]["op"].as_str().is_some_and(|op| op.starts_with("wave:")) {
            return wave::resume(&v);
        }
        if v["state"]["op"] == "related" && v["state"]["track_page"].is_object() {
            return discovery::similar(&v["state"], &v["result"]);
        }
        if v["state"]["op"] == "record" && v["state"]["track_page"].is_object() {
            return discovery::track_album(&v["state"], &v["result"]);
        }
        if let Some(reply) = cache::resume(&v) {
            return reply;
        }
        if v["error"].is_object() {
            return Err("Cannot reach Yandex Music. Check network access and try again.".into());
        }
        return resume(&v["state"], &v["result"]);
    }
    let p = &v["params"];
    if request.method != "interface.call" || !p.is_object() {
        return Err("Expected an interface call".into());
    }
    let method = v["method"].as_str().ok_or("Missing method")?;
    let id = p["id"].as_str().unwrap_or_default();
    if v["interface"] == "honeyamp.radio" {
        return match method {
            "start" => wave::start(p),
            "next" => wave::next(&p["cursor"]),
            _ => Err("Unknown radio request".into()),
        };
    }
    if v["interface"] == "honeyamp.playback-events" && method == "event" {
        return wave::event(p);
    }
    if v["interface"] == "honeyamp.playback" {
        return playback::request(method, p);
    }
    if v["interface"] != "honeyamp.music-source" {
        return Err("Unknown interface".into());
    }
    let cursor = match &p["cursor"] {
        Value::Null => None,
        Value::String(s) => Some(s.as_str()),
        _ => return Err("Invalid cursor".into()),
    };
    let tab = p["tab"].as_str().unwrap_or_default();
    if method == "browse" && tab == "picks" {
        return playlists::request("414787002", cursor, Some(tab));
    }
    if method == "search" {
        return search_request(p, cursor);
    }
    let page = page_index(cursor, u32::MAX)?;
    match method {
        "describe" => Ok(json!({"$call":{"method":"settings.get","params":{},"state":{"op":"describe"}}})),
        "browse" if tab == "home" || tab.starts_with("library-") => library::browse(tab, page),
        "detail" if id.starts_with("tab:library-") => library::browse(&id[4..], page),
        "browse" if matches!(tab, "albums" | "artists" | "chart" | "saved") && page == 0 => {
            Ok(json!({"$call":{"method":"settings.get","params":{},"state":{"op":"start"}}}))
        }
        "detail" if id.starts_with("find:") => {
            let (kind, term) = id[5..].split_once(':').ok_or("Invalid search")?;
            if !TYPES.contains(&kind) {
                return Err("Invalid search".into());
            }
            search(kind, term, page)
        }
        "detail" if p["links"] == true && page == 0 && id.starts_with("artist:") => {
            let (artist, album) = id.split_once(":album:").map_or((id, None), |(a, b)| (a, Some(b)));
            if !digits(&artist[7..]) || album.is_some_and(|n| !digits(n)) {
                return Err("Invalid artist".into());
            }
            let mut request = get(format!("/artists/{}/brief-info", &artist[7..]), "overview", page, id)?;
            if p["subject"] == true {
                request["$call"]["state"]["subject"] = json!(true);
            }
            Ok(request)
        }
        "detail" => detail(id, page),
        _ => Err("Unknown catalog request".into()),
    }
}

fn search_request(p: &Value, cursor: Option<&str>) -> Reply {
    let query = p["query"].as_str().unwrap_or_default().trim();
    if query.contains("://") {
        let path = query.strip_prefix("https://music.yandex.ru/").ok_or("Expected a Yandex Music link")?;
        let clean = path.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
        let id = match clean.split('/').collect::<Vec<_>>().as_slice() {
            ["album", a, "track", t] if digits(a) && digits(t) && p["release_metadata"] == true => {
                format!("track:{t}:album:{a}")
            }
            ["album", a, "track", t] if digits(a) => format!("track:{t}"),
            [kind @ ("album" | "artist" | "track"), n] => format!("{kind}:{n}"),
            ["users", u, "playlists", k] => format!("playlist:{u}:{k}"),
            ["users", u, "playlists"] => return playlists::request(u, cursor, None),
            _ => return Err("Unsupported Yandex Music link".into()),
        };
        return detail(&id, page_index(cursor, u32::MAX)?);
    }
    if let Some(uid) = query.strip_prefix("playlists:") {
        return playlists::request(uid.trim(), cursor, None);
    }
    let page = page_index(cursor, u32::MAX)?;
    if matches!(query, "collection:" | "collection:shelves") && p["links"] == true {
        return library::collection(page, query == "collection:shelves");
    }
    if public_id(query) {
        return detail(query, page);
    }
    let (kind, term) = query
        .split_once(':')
        .filter(|(k, _)| TYPES.contains(k))
        .unwrap_or((if p["links"] == true { "all" } else { "track" }, query));
    search(kind, term.trim(), page)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u64>().is_ok()
}

fn public_id(id: &str) -> bool {
    match id.split(':').collect::<Vec<_>>().as_slice() {
        ["playlist", uid, k] => digits(uid) && digits(k),
        ["track" | "album" | "artist", n] => digits(n),
        ["track", n, "album", a] => digits(n) && digits(a),
        _ => false,
    }
}

fn get(path: String, op: &str, page: u32, arg: &str) -> Reply {
    Ok(
        json!({"$call":{"method":"http.get","on_error":true,"params":{"host":"api.music.yandex.net","path":path,"include_status":true},
        "state":{"op":op,"page":page,"arg":arg}}}),
    )
}

fn search(kind: &str, term: &str, page: u32) -> Reply {
    if (!TYPES.contains(&kind) && kind != "all")
        || term.is_empty()
        || term.contains(char::is_control)
        || term.contains(['\u{2028}', '\u{2029}'])
        || term.chars().count() > 512
    {
        return Err("Invalid search".into());
    }
    let mut encoded = String::new();
    for b in term.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            encoded.push(b as char);
        } else {
            write!(encoded, "%{b:02X}").unwrap();
        }
    }
    get(format!("/search?type={kind}&text={encoded}&page={page}&page-size={SIZE}"), kind, page, term)
}

fn detail(id: &str, page: u32) -> Reply {
    let parts = id.split(':').collect::<Vec<_>>();
    let paging = format!("page={page}&page-size={SIZE}");
    match parts.as_slice() {
        ["track", n, "album", album] if page == 0 && digits(n) && digits(album) => {
            get(format!("/tracks/{n}:{album}"), "info", page, id)
        }
        ["personal", u, k] if digits(u) && digits(k) => {
            playback::account(format!("/users/{u}/playlists/{k}?{paging}"), json!({"op":"list","page":page,"arg":id}))
        }
        ["playlist", u, k] if digits(u) && digits(k) => {
            get(format!("/users/{u}/playlists/{k}?{paging}"), "list", page, id)
        }
        [kind, n] if digits(n) => match *kind {
            "album" => get(format!("/albums/{n}/with-tracks?{paging}"), "record", page, id),
            "artist" | "songs" => get(format!("/artists/{n}/tracks?{paging}"), "songs", page, id),
            "profile" => get(format!("/artists/{n}/similar"), "profile", page, id),
            "records" => get(format!("/artists/{n}/direct-albums?{paging}"), "records", page, id),
            "appearances" => get(format!("/artists/{n}/also-albums?{paging}"), "records", page, id),
            "artists" => get(format!("/artists/{n}/similar"), "artists", page, id),
            "related" => get(format!("/tracks/{n}/similar"), "related", page, id),
            "access" if page == 0 => get(format!("/tracks/{n}/download-info"), "access", page, id),
            "track" if page == 0 => get(format!("/tracks/{n}"), "info", page, id),
            _ => Err("Unknown page".into()),
        },
        _ => Err("Invalid catalog ID".into()),
    }
}

fn label(v: &Value) -> String {
    v.as_str()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(512)
        .collect()
}

fn number(v: &Value) -> Option<String> {
    v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().filter(|s| digits(s)).map(String::from))
}

fn link(id: &str, kind: &str, title: &str, sub: &str) -> Value {
    json!({"id":id,"kind":kind,"title":title,"subtitle":(!sub.is_empty()).then_some(sub),"open":true})
}

fn item_title(kind: &str, v: &Value) -> Option<String> {
    let title = label(&v[if kind == "artist" { "name" } else { "title" }]);
    if title.is_empty() {
        return None;
    }
    let version = label(&v["version"]);
    if version.is_empty() { Some(title) } else { Some(format!("{title} ({version})").chars().take(512).collect()) }
}

fn row(kind: &str, v: &Value) -> Option<Value> {
    let id = if kind == "playlist" {
        format!("playlist:{}:{}", number(&v["uid"])?, number(&v["kind"])?)
    } else {
        format!("{kind}:{}", number(&v["id"])?)
    };
    let title = item_title(kind, v)?;
    let mut names: Vec<_> = array(&v["artists"]).iter().map(|a| label(&a["name"])).collect();
    if kind == "artist" {
        names.extend(array(&v["genres"]).iter().take(3).map(label));
    }
    if kind != "album"
        && let Some(year) = v["year"].as_u64()
    {
        names.push(year.to_string());
    }
    if kind != "album"
        && let Some(count) = v["trackCount"].as_u64()
    {
        names.push(format!("{count} {}", if count == 1 { "track" } else { "tracks" }));
    }
    if kind != "album" && v["available"] == false {
        names.insert(0, "Unavailable".into());
    }
    let mut item = link(&id, kind, &title, &names.join(" · ").chars().take(512).collect::<String>());
    add_relations(&mut item, v);
    if let Some(url) = artwork(v) {
        item["artwork"] = json!(url);
    }
    if let Some(ms) = v["durationMs"].as_u64() {
        item["duration_ms"] = json!(ms);
    }
    if kind == "track" && (v["contentWarning"] == "explicit" || v["explicit"] == true) {
        item["explicit"] = json!(true);
    }
    if kind == "track" && v["available"] != false {
        item["play"] = json!(true);
    }
    Some(item)
}

fn add_relations(item: &mut Value, v: &Value) {
    for relation in ["artist", "album"] {
        if let Some(n) = number(&v[format!("{relation}s")][0]["id"]) {
            item[format!("{relation}_id")] = json!(format!("{relation}:{n}"));
        }
    }
}

fn artwork(v: &Value) -> Option<String> {
    artwork_sources(v).find_map(image_url)
}

fn add_position(item: &mut Value, position: &Value) {
    for (field, key) in [("disc", "volume"), ("number", "index")] {
        if let Some(n) = position[key].as_u64().filter(|n| (1..=u16::MAX as u64).contains(n)) {
            item[field] = json!(n);
        }
    }
}

fn artwork_sources(v: &Value) -> impl Iterator<Item = &str> {
    [&v["coverUri"], &v["ogImage"], &v["cover"]["uri"], &v["albums"][0]["coverUri"], &v["albums"][0]["ogImage"]]
        .into_iter()
        .filter_map(Value::as_str)
}

fn image_url(uri: &str) -> Option<String> {
    let uri = uri.strip_prefix("https://").unwrap_or(uri);
    let (bucket, tail) = uri.strip_prefix("avatars.yandex.net/")?.split_once('/')?;
    if !matches!(bucket, "get-music-content" | "get-music-user-playlist") {
        return None;
    }
    let path = match tail.split_once('?') {
        Some((base, version)) if digits(version) => base,
        Some(_) => return None,
        None => tail,
    }
    .strip_suffix("/%%")?;
    if path.len() > 400
        || !path.split('/').all(|segment| {
            !matches!(segment, "" | "." | "..")
                && segment.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
    {
        return None;
    }
    Some(format!("https://avatars.yandex.net/{bucket}/{path}/300x300"))
}

fn grid(items: Vec<Value>, more: bool, page: u64) -> Reply {
    let mut reply = finish(items, more, page)?;
    reply["layout"] = json!("grid");
    Ok(reply)
}

fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn finish(items: Vec<Value>, more: bool, page: u64) -> Reply {
    let index = u32::try_from(page).map_err(|_| "Invalid cursor")?;
    let next = next_cursor(index, u32::MAX, !items.is_empty() && more);
    let mut reply = json!({"next_cursor":next});
    reply["items"] = Value::Array(items);
    Ok(reply)
}

fn resume(state: &Value, result: &Value) -> Reply {
    let op = state["op"].as_str().ok_or("Missing operation")?;
    if op == "start" {
        return library::browse(if result["start"] == "library-albums" { "library-albums" } else { "home" }, 0);
    }
    if op == "describe" {
        let mut descriptor = json!({"name":"Yandex Music","icon":"cloud","search":true,"tabs":[
            {"id":"home","title":"Home"},{"id":"library-albums","title":"Albums"},
            {"id":"library-tracks","title":"Liked tracks"},{"id":"library-artists","title":"Artists"},
            {"id":"library-owned","title":"My playlists"},{"id":"library-playlists","title":"Liked playlists"},
            {"id":"picks","title":"Public playlists"}]});

        honeyamp_plugin_sdk::source::track_radio(state, &mut descriptor);
        if state["playlist_add_for_recent"] == true {
            descriptor["playlist_add_for_recent"] = json!(true);
        }
        if state["links"] == true {
            descriptor["tabs"].as_array_mut().unwrap().retain(|t| t["id"] != "library-playlists");
        }
        if result["start"] == "library-albums" {
            descriptor["tabs"].as_array_mut().unwrap().swap(0, 1);
        }
        honeyamp_plugin_sdk::source::Navigation {
            home: Some("home"),
            favorites: Some("library-tracks"),
            discover: Some("picks"),
            albums: Some("library-albums"),
            artists: Some("library-artists"),
            playlists: Some("library-owned"),
            playlists_detail: Some("tab:library-owned"),
            saved_playlists_link: Some("tab:library-playlists"),
            collection_query: (state["links"] == true).then_some("collection:"),
            release_separator: Some(":"),
        }
        .apply(state, &mut descriptor);
        if state["collection_tracks"] == true && descriptor["collection_query"].is_string() && state["roles"] == true {
            descriptor["roles"]["collection_tracks"] = json!("library-tracks");
            descriptor["collection_query"] = json!("collection:shelves");
        }
        return Ok(descriptor);
    }
    if op.starts_with("audio:") {
        return playback::resume(op, state, result);
    }
    if op.starts_with("library:") {
        return library::resume(op, state, result);
    }
    if op == "account" {
        use honeyamp_yandex_music::{Account, Error, response};
        let message = match response(result).and_then(|value| Account::parse(&value)) {
            Ok(account) if account.service_available == Some(false) => {
                "Account recognized. Music is unavailable. Check access in the Yandex Music app."
            }
            Ok(_) => "Yandex Music recognized your account. Playback access has not been tested.",
            Err(Error::Guest) => "Yandex Music returned a guest session. You can browse the public catalog.",
            Err(Error::SignIn) => "Sign in to Yandex Music again.",
            Err(Error::Denied) => "Yandex Music denied the account request.",
            Err(Error::RateLimited) => "Too many requests. Try again later.",
            Err(_) => return Err("Unexpected Yandex Music account response.".into()),
        };
        return Ok(json!({"message":message}));
    }
    if op == "release" && result["status"] == 404 {
        return discovery::release(state, &Value::Null);
    }
    let page = state["page"].as_u64().unwrap_or_default().min(u32::MAX as u64);
    let arg = state["arg"].as_str().unwrap_or_default();
    match result["status"].as_u64() {
        Some(401) if arg.starts_with("personal:") => return Err(SIGN_IN.into()),
        Some(403) if arg.starts_with("personal:") => return Err("This account cannot open the playlist.".into()),
        Some(401 | 403) => return Err("This page is not publicly available.".into()),
        Some(404) => return Err("Yandex Music could not find this page.".into()),
        Some(429) => {
            return Err(match result["retry_after_seconds"].as_u64() {
                Some(n) => format!("Too many requests. Try again in {n} seconds."),
                None => "Too many requests. Try again later.".into(),
            });
        }
        Some(200..=299) | None => (),
        Some(_) => return Err("Yandex Music could not load this page.".into()),
    }
    let body = catalog::parse(op, result["text"].as_str().ok_or("Missing response")?)
        .map_err(|_| "Invalid catalog response")?;
    let v = body.get("result").ok_or("Catalog unavailable")?;
    if op == "access" {
        let variants = v.as_array().ok_or("Missing audio formats")?;
        let title = if variants.is_empty() {
            "No audio formats returned"
        } else if variants.iter().all(|variant| variant["preview"] == true) {
            "Only previews available without signing in"
        } else if variants.iter().any(|variant| variant["preview"] == false) {
            "Full track listed, playback unverified"
        } else {
            "Unknown playback access"
        };
        return finish(vec![json!({"id":arg,"kind":"collection","title":title,"subtitle":"Guest access"})], false, 0);
    }
    if op == "public" {
        return playlists::page(state, v, arg, page);
    }
    if op == "all" {
        return discovery::mixed(v, arg);
    }
    if op == "release" {
        return discovery::release(state, v);
    }
    if op == "overview" {
        return discovery::overview(v, arg, state);
    }
    if op == "profile" {
        let artist = &v["artist"];
        let mut card = row("artist", artist).ok_or("Artist unavailable")?;
        card["open"] = json!(false);
        let counts = &artist["counts"];
        let mut items = vec![card];
        for (field, kind, title) in [
            ("tracks", "artist", "Tracks"),
            ("directAlbums", "records", "Albums"),
            ("alsoAlbums", "appearances", "Also appears on"),
        ] {
            if let Some(n) = counts[field].as_u64().filter(|n| *n > 0) {
                let id = arg.replace("profile:", &format!("{kind}:"));
                items.push(link(&id, "collection", &format!("{title} · {n}"), "Open list"));
            }
        }
        items.push(link(&arg.replace("profile:", "artists:"), "collection", "Similar artists", "Open grid"));
        return finish(items, false, 0);
    }
    if op == "info" {
        let mut data = v[0].clone();
        let (id, release) = playback::track_parts(&state["arg"])?;
        if number(&data["id"]).as_deref() != Some(id)
            || release.is_some_and(|album| !playback::select_release(&mut data, album))
        {
            return Err("Track unavailable".into());
        }
        let t = &data;
        let mut track = row("track", t).ok_or("Track unavailable")?;
        track["id"] = json!(arg);
        track["open"] = json!(false);
        if state["subject"] == true {
            return discovery::track_page(track, t, state);
        }
        let mut items = vec![track, link(&format!("related:{id}"), "collection", "Similar tracks", "")];
        for kind in ["artist", "album"] {
            items.extend(array(&t[format!("{kind}s")]).iter().filter_map(|a| row(kind, a)).take(15));
        }
        return finish(items, false, 0);
    }
    let mut items = Vec::new();
    let mut pager = &v["pager"];
    let (kind, rows): (&str, Vec<&Value>) = match op {
        "list" => ("track", array(&v["tracks"]).iter().map(|x| &x["track"]).collect()),
        "record" => ("track", array(&v["volumes"]).iter().flat_map(array).collect()),
        "songs" => {
            if page == 0 && arg.starts_with("artist:") {
                items.push(link(&arg.replace("artist:", "profile:"), "collection", "Artist details", ""));
                items.push(link(&arg.replace("artist:", "records:"), "collection", "Albums", ""));
                items.push(link(&arg.replace("artist:", "appearances:"), "collection", "Also appears on", ""));
                items.push(link(&arg.replace("artist:", "artists:"), "collection", "Similar artists", ""));
            }
            ("track", array(&v["tracks"]).iter().collect())
        }
        "records" => ("album", array(&v["albums"]).iter().collect()),
        "artists" | "related" => {
            let (kind, key) = if op == "artists" { ("artist", "similarArtists") } else { ("track", "similarTracks") };
            let rows = array(&v[key]);
            items.extend(
                rows.iter()
                    .skip(usize::try_from(page * SIZE).unwrap_or(usize::MAX))
                    .take(SIZE as usize)
                    .filter_map(|x| row(kind, x)),
            );
            let more = (page + 1) * SIZE < rows.len() as u64;
            return if kind == "artist" { grid(items, more, page) } else { finish(items, more, page) };
        }
        k if TYPES.contains(&k) => {
            pager = &v[format!("{k}s")];
            if pager.is_null() && v["type"] == k {
                return search_page(state, k, items, false, page);
            }
            (k, array(&pager["results"]).iter().collect())
        }
        _ => return Err("Unknown operation".into()),
    };
    let total = pager["total"].as_u64().ok_or("Missing page information")?;
    let size = if op == "record" && state["track_page"].is_object() { discovery::INLINE_SIZE } else { SIZE };
    let more = !rows.is_empty() && (page + 1) * size < total;
    for (i, r) in rows.into_iter().take(size as usize).enumerate() {
        let mut item = row(kind, r)
            .unwrap_or_else(|| json!({"id":format!("missing:{page}:{i}"),"kind":"track","title":"Unavailable"}));
        if op == "record" && item["play"] == true {
            album_track(&mut item, r, v, state);
        } else if op == "list"
            && state["playlist_edits"] == true
            && item["play"] == true
            && let Some(album) = number(&v["tracks"][i]["albumId"])
            && !album.starts_with('0')
        {
            item["album_id"] = json!(format!("album:{album}"));
        }
        items.push(item);
    }
    let mut reply = search_page(state, kind, items, more, page)?;
    if op == "list"
        && state["playlist_edits"] == true
        && let Some(context) = playlist_edit::list_context(v, arg, page)
    {
        reply["$playlist"] = context;
    }
    if op == "record" && page == 0 && state["subject"] == true && !label(&v["title"]).is_empty() {
        let mut heading = json!({"title":item_title("album",v)});
        let mut parts = array(&v["artists"]).iter().map(|a| label(&a["name"])).collect::<Vec<_>>();
        if let Some(year) = v["year"].as_u64() {
            parts.push(year.to_string());
        }
        parts.push(locale::tracks(total, state["display"] == "ru"));
        heading["subtitle"] = json!(parts.join(" · ").chars().take(512).collect::<String>());
        if let Some(url) = artwork(v) {
            heading["artwork"] = json!(url);
        }
        reply["heading"] = heading;
    }
    Ok(reply)
}

fn album_track(item: &mut Value, track: &Value, album: &Value, state: &Value) {
    let arg = state["arg"].as_str().unwrap_or_default();
    item["album_id"] = json!(arg);
    let release = array(&track["albums"])
        .iter()
        .find(|a| number(&a["id"]).is_some_and(|id| format!("album:{id}") == arg))
        .unwrap_or(&Value::Null);
    add_position(item, &release["trackPosition"]);
    if let Some(url) = artwork(album).or_else(|| artwork(release)) {
        item["artwork"] = json!(url);
    }
    if state["release_metadata"] == true {
        item["id"] = json!(format!("{}:{arg}", item["id"].as_str().unwrap_or_default()));
    }
    if state["queue_metadata"] == true
        && let Some(title) = item_title("album", album)
        && let Some(mut meta) = playback::stream(track)
    {
        meta["album_id"] = json!(arg);
        meta["album"] = json!(title);
        if let Some(url) = item.get("artwork") {
            meta["artwork"] = url.clone();
        }
        if state["release_metadata"] == true {
            playback::release_details(&mut meta, release);
            playback::release_details(&mut meta, album);
        }
        item["queue_metadata"] = meta;
    }
}

fn search_page(state: &Value, kind: &str, items: Vec<Value>, more: bool, page: u64) -> Reply {
    let mut reply = if kind == "track" { finish(items, more, page)? } else { grid(items, more, page)? };
    if state["categories"] == true {
        reply["categories"] = json!([{"title":"Tracks","prefix":"track:"},{"title":"Artists","prefix":"artist:"},{"title":"Albums","prefix":"album:"},{"title":"Playlists","prefix":"playlist:"}]);
        reply["selected_category"] = json!(format!("{kind}:"));
    }
    Ok(reply)
}

export!(handle);

#[cfg(test)]
mod tests;
