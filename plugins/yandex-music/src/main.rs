use honeyamp_plugin_sdk::{Request, Value, export};
use serde_json::json;
use std::fmt::Write;
mod bookmarks;
mod cache;
mod catalog;

type Reply = Result<Value, String>;
const SIZE: u64 = 6;
const CHART: &str = "playlist:414787002:1076";
const TYPES: [&str; 4] = ["track", "artist", "album", "playlist"];

fn handle(request: Request) -> Reply {
    let v = request.params;
    if request.method == "action.run" && v["action"] == "bookmark" {
        return bookmarks::toggle(&v["context"]["selection"]);
    }
    if request.method == "resume" {
        if let Some(reply) = cache::resume(&v) {
            return reply;
        }
        if v["error"].is_object() {
            return Err(match v["error"]["code"].as_str() {
                Some("stale_revision") => "Bookmarks changed. Reopen the tab and try again.",
                Some("quota_exceeded") => "Bookmark storage is full.",
                _ if v["state"]["op"] == "write" => "Could not save bookmarks.",
                _ => "Cannot reach Yandex Music. Check network access and try again.",
            }
            .into());
        }
        return resume(&v["state"], &v["result"]);
    }
    let p = &v["params"];
    if request.method != "interface.call" || !p.is_object() {
        return Err("Expected an interface call".into());
    }
    let method = v["method"].as_str().ok_or("Missing method")?;
    let id = p["id"].as_str().unwrap_or_default();
    if v["interface"] == "honeyamp.playback" {
        return match method {
            "metadata" => {
                let ids = p["ids"].as_array().filter(|a| (1..=100).contains(&a.len())).ok_or("Invalid batch")?;
                Ok(Value::Array(ids.iter().map(|id| local(id.as_str().unwrap_or_default())).collect()))
            }
            "resolve" if !local(id).is_null() => Ok(local(id)),
            _ => Err("Only local files can play".into()),
        };
    }
    if v["interface"] != "honeyamp.music-source" {
        return Err("Unknown interface".into());
    }
    let page = match &p["cursor"] {
        Value::Null => 0,
        Value::String(s) if digits(s) => s.parse::<u32>().map_err(|_| "Invalid cursor")?,
        _ => return Err("Invalid cursor".into()),
    };
    match method {
        "describe" => Ok(json!({"name":"Yandex Music","icon":"cloud","search":true,"tabs":[
            {"id":"chart","title":"Chart"},{"id":"albums","title":"Chart albums"},
            {"id":"artists","title":"Chart artists"},{"id":"picks","title":"Public playlists"},
            {"id":"bookmarks","title":"Bookmarks"},
            {"id":"saved","title":"Saved pages"}]})),
        "browse" if p["tab"] == "chart" => cache::first(detail(CHART, page)?, "chart", page),
        "browse" if p["tab"] == "picks" => cache::first(playlists("414787002", page)?, "picks", page),
        "browse" if p["tab"] == "bookmarks" => bookmarks::read(page),
        "browse" if p["tab"] == "albums" || p["tab"] == "artists" => {
            let op = if p["tab"] == "albums" { "chart-albums" } else { "chart-artists" };
            cache::first(
                get(format!("/users/414787002/playlists/1076?page={page}&page-size=18"), op, page, CHART)?,
                op,
                page,
            )
        }
        "browse" if p["tab"] == "saved" && page == 0 => {
            Ok(json!({"$call":{"method":"settings.get","params":{},"state":{"op":"pins"}}}))
        }
        "detail" => detail(id, page),
        "search" => {
            let query = p["query"].as_str().unwrap_or_default().trim();
            if query.contains("://") {
                let path = query.strip_prefix("https://music.yandex.ru/").ok_or("Expected a Yandex Music link")?;
                let clean = path.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
                let id = match clean.split('/').collect::<Vec<_>>().as_slice() {
                    ["album", a, "track", t] if digits(a) => format!("track:{t}"),
                    [kind @ ("album" | "artist" | "track"), n] => format!("{kind}:{n}"),
                    ["users", u, "playlists", k] => format!("playlist:{u}:{k}"),
                    ["users", u, "playlists"] => return playlists(u, page),
                    _ => return Err("Unsupported Yandex Music link".into()),
                };
                return detail(&id, page);
            }
            if public_id(query) {
                return detail(query, page);
            }
            if let Some(uid) = query.strip_prefix("playlists:") {
                return playlists(uid.trim(), page);
            }
            let (kind, term) = query.split_once(':').filter(|(k, _)| TYPES.contains(k)).unwrap_or(("track", query));
            search(kind, term.trim(), page)
        }
        _ => Err("Unknown catalog request".into()),
    }
}

fn local(key: &str) -> Value {
    let hash = key.strip_prefix("h:").is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    let mb = key.strip_prefix("mb:").is_some_and(|s| {
        s.len() == 36
            && s != "00000000-0000-0000-0000-000000000000"
            && s.bytes()
                .enumerate()
                .all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
    });
    if hash || mb { json!({"track_key":key}) } else { Value::Null }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u64>().is_ok()
}

fn public_id(id: &str) -> bool {
    match id.split(':').collect::<Vec<_>>().as_slice() {
        ["playlist", uid, k] => digits(uid) && digits(k),
        ["track" | "album" | "artist", n] => digits(n),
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
    if !TYPES.contains(&kind) || term.is_empty() || term.contains(char::is_control) || term.chars().count() > 512 {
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

fn playlists(uid: &str, page: u32) -> Reply {
    if !digits(uid) {
        return Err("Use a numeric user ID for public playlists.".into());
    }
    get(format!("/users/{uid}/playlists/list?page={page}&page-size=18"), "public", page, uid)
}

fn detail(id: &str, page: u32) -> Reply {
    if let Some(target) = id.strip_prefix("matches:") {
        if !public_id(target) || !(target.starts_with("album:") || target.starts_with("playlist:")) {
            return Err("Invalid collection".into());
        }
        let mut call = detail(target, page)?;
        call["$call"]["state"]["match_files"] = json!(true);
        return Ok(call);
    }
    if let Some(q) = id.strip_prefix("find:").and_then(|s| s.split_once(':')) {
        return search(q.0, q.1, page);
    }
    let parts = id.split(':').collect::<Vec<_>>();
    let paging = format!("page={page}&page-size={SIZE}");
    match parts.as_slice() {
        ["playlist", u, k] if digits(u) && digits(k) => {
            get(format!("/users/{u}/playlists/{k}?{paging}"), "list", page, id)
        }
        [kind, n] if digits(n) => match *kind {
            "album" => get(format!("/albums/{n}/with-tracks?{paging}"), "record", page, id),
            "artist" => get(format!("/artists/{n}/tracks?{paging}"), "songs", page, id),
            "profile" => get(format!("/artists/{n}/similar"), "profile", page, id),
            "records" => get(format!("/artists/{n}/direct-albums?{paging}"), "records", page, id),
            "appearances" => get(format!("/artists/{n}/also-albums?{paging}"), "records", page, id),
            "artists" => get(format!("/artists/{n}/similar"), "artists", page, id),
            "related" => get(format!("/tracks/{n}/similar"), "related", page, id),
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
    json!({"id":id,"kind":kind,"title":title,"subtitle":if sub.is_empty(){id}else{sub},"open":true})
}

fn row(kind: &str, v: &Value) -> Option<Value> {
    let id = if kind == "playlist" {
        format!("playlist:{}:{}", number(&v["uid"])?, number(&v["kind"])?)
    } else {
        format!("{kind}:{}", number(&v["id"])?)
    };
    let mut title = label(&v[if kind == "artist" { "name" } else { "title" }]);
    if title.is_empty() {
        return None;
    }
    let version = label(&v["version"]);
    if !version.is_empty() {
        title = format!("{title} ({version})").chars().take(512).collect();
    }
    let mut names: Vec<_> = array(&v["artists"]).iter().map(|a| label(&a["name"])).collect();
    names.extend(array(&v["genres"]).iter().take(3).map(label));
    if let Some(year) = v["year"].as_u64() {
        names.push(year.to_string());
    }
    if let Some(count) = v["trackCount"].as_u64() {
        names.push(format!("{count} tracks"));
    }
    if v["available"] == false {
        names.insert(0, "Unavailable".into());
    }
    let mut item = link(&id, kind, &title, &names.join(" · ").chars().take(512).collect::<String>());
    if let Some(url) = artwork(v) {
        item["artwork"] = json!(url);
    }
    if let Some(ms) = v["durationMs"].as_u64() {
        item["duration_ms"] = json!(ms);
    }
    Some(item)
}

fn artwork(v: &Value) -> Option<String> {
    let uri = [&v["coverUri"], &v["ogImage"], &v["cover"]["uri"]].into_iter().find_map(Value::as_str)?;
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
    let next = (!items.is_empty() && more).then(|| (page + 1).to_string());
    Ok(json!({"items":items,"next_cursor":next}))
}

// Keep each lookup inside the broker. No local metadata goes into a network request.
fn match_files(mut state: Value, result: &Value) -> Reply {
    let mut pending = array(&state["pending"]).iter();
    let mut items = array(&state["items"]).to_vec();
    if let Some(song) = state.get("current") {
        let title = label(&song["title"]).to_lowercase();
        let artist = label(&song["artist"]).to_lowercase();
        let mut candidates = array(&result["items"]).iter().filter(|t| {
            !artist.is_empty()
                && label(&t["artist"]).to_lowercase() == artist
                && label(&t["title"]).to_lowercase() == title
                && !local(t["id"].as_str().unwrap_or_default()).is_null()
        });
        let mut item = json!({"kind":"track","id":song["id"],"title":song["title"],"subtitle":"No unique local match","open":true});
        if let Some(t) = candidates.next()
            && candidates.next().is_none()
            && result["total"].as_u64().is_some_and(|n| n <= 50)
        {
            item = json!({"kind":"track","id":t["id"],"title":t["title"],
                "subtitle":format!("Local file · {} · {}",label(&t["artist"]),label(&t["album"])).chars().take(512).collect::<String>(),
                "play":true,"duration_ms":t["duration_ms"]});
        }
        items.push(item);
    }
    while let Some(next) = pending.next().cloned() {
        if next["title"].is_null() {
            items.push(json!({"id":next["id"],"kind":"track","title":"Unavailable"}));
            continue;
        }
        state["pending"] = json!(pending.as_slice());
        state["items"] = json!(items);
        state["current"] = next;
        return Ok(
            json!({"$call":{"method":"library.tracks","params":{"query":state["current"]["title"],"limit":50},"state":state}}),
        );
    }
    finish(items, state["more"] == true, state["page"].as_u64().unwrap_or_default().min(u32::MAX as u64))
}

fn resume(state: &Value, result: &Value) -> Reply {
    let op = state["op"].as_str().ok_or("Missing operation")?;
    let page = state["page"].as_u64().unwrap_or_default().min(u32::MAX as u64);
    let arg = state["arg"].as_str().unwrap_or_default();
    if matches!(op, "bookmarks" | "toggle" | "write") {
        return bookmarks::resume(state, result);
    }
    match result["status"].as_u64() {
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
    if op == "matches" {
        return match_files(state.clone(), result);
    }
    if op == "pins" {
        let mut items = Vec::new();
        for id in result["pins"].as_str().unwrap_or_default().split_whitespace() {
            if !public_id(id) {
                return Err("Check the IDs in Saved pages".into());
            }
            items.push(link(id, id.split(':').next().unwrap(), id, "Saved page"));
        }
        if items.is_empty() {
            items.push(json!({"id":"help","kind":"collection","title":"Save public IDs in Settings → Yandex Music"}));
        }
        return finish(items, false, 0);
    }
    if op == "local" {
        let mut items = array(&state["items"]).to_vec();
        let title = label(&state["title"]).to_lowercase();
        for t in array(&result["items"]) {
            let key = t["id"].as_str().unwrap_or_default();
            if label(&t["title"]).to_lowercase() == title && !local(key).is_null() {
                let sub = format!("Local file · {} · {}", label(&t["artist"]), label(&t["album"]));
                items.push(
                    json!({"id":key,"title":label(&t["title"]),"subtitle":sub.chars().take(512).collect::<String>(),
                    "kind":"track","duration_ms":t["duration_ms"],"play":true}),
                );
            }
        }
        return finish(items, false, 0);
    }
    let body = catalog::parse(op, result["text"].as_str().ok_or("Missing response")?)
        .map_err(|_| "Invalid catalog response")?;
    let v = body.get("result").ok_or("Catalog unavailable")?;
    if op == "public" {
        let rows = v.as_array().ok_or("Missing public playlists")?;
        let items = rows
            .iter()
            .filter(|x| x["visibility"] == "public" && number(&x["uid"]).as_deref() == Some(arg))
            .filter_map(|x| row("playlist", x))
            .take(18)
            .collect();
        return grid(items, rows.len() == 18, page);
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
    if matches!(op, "chart-albums" | "chart-artists") {
        let (key, kind) = if op == "chart-albums" { ("albums", "album") } else { ("artists", "artist") };
        let mut seen = std::collections::BTreeSet::new();
        let rows = array(&v["tracks"])
            .iter()
            .flat_map(|x| array(&x["track"][key]))
            .filter_map(|x| row(kind, x))
            .filter(|item| seen.insert(label(&item["id"])))
            .take(100)
            .collect();
        let total = v["pager"]["total"].as_u64().ok_or("Missing chart size")?;
        return grid(rows, (page + 1) * 18 < total, page);
    }
    if op == "info" {
        let t = &v[0];
        let title = label(&t["title"]);
        if title.is_empty() {
            return Err("Track unavailable".into());
        }
        let lyrics = if t["lyricsInfo"]["hasAvailableSyncLyrics"] == true {
            " · Synced lyrics on Yandex"
        } else if t["lyricsInfo"]["hasAvailableTextLyrics"] == true {
            " · Lyrics on Yandex"
        } else {
            ""
        };
        let mut items = vec![
            json!({"id":arg,"kind":"collection","title":title,"subtitle":format!("{arg} · Catalog only{lyrics}"),"duration_ms":t["durationMs"]}),
            link(&arg.replace("track:", "related:"), "collection", "Similar tracks", arg),
        ];
        for kind in ["artist", "album"] {
            items.extend(array(&t[format!("{kind}s")]).iter().filter_map(|a| row(kind, a)).take(15));
        }
        return Ok(json!({"$call":{"method":"library.tracks","params":{"query":title,"limit":50},
            "state":{"op":"local","title":title,"items":items}}}));
    }
    let mut items = Vec::new();
    let mut pager = &v["pager"];
    let (kind, rows): (&str, Vec<&Value>) = match op {
        "list" => ("track", array(&v["tracks"]).iter().map(|x| &x["track"]).collect()),
        "record" => ("track", array(&v["volumes"]).iter().flat_map(array).collect()),
        "songs" => {
            if page == 0 {
                items.push(link(&arg.replace("artist:", "profile:"), "collection", "Artist details", arg));
                items.push(link(&arg.replace("artist:", "records:"), "collection", "Albums", arg));
                items.push(link(&arg.replace("artist:", "artists:"), "collection", "Similar artists", arg));
            }
            ("track", array(&v["tracks"]).iter().collect())
        }
        "records" => ("album", array(&v["albums"]).iter().collect()),
        "artists" | "related" => {
            let (kind, key) = if op == "artists" { ("artist", "similarArtists") } else { ("track", "similarTracks") };
            let rows = array(&v[key]);
            items.extend(rows.iter().skip((page * SIZE) as usize).take(SIZE as usize).filter_map(|x| row(kind, x)));
            let more = (page + 1) * SIZE < rows.len() as u64;
            return if kind == "artist" { grid(items, more, page) } else { finish(items, more, page) };
        }
        k if TYPES.contains(&k) => {
            if page == 0 && arg.chars().count() <= 240 {
                for other in TYPES.into_iter().filter(|other| *other != k) {
                    items.push(link(&format!("find:{other}:{arg}"), "collection", &format!("Search {other}s"), arg));
                }
            }
            pager = &v[format!("{k}s")];
            if pager.is_null() && v["type"] == k {
                return finish(items, false, page);
            }
            (k, array(&pager["results"]).iter().collect())
        }
        _ => return Err("Unknown operation".into()),
    };
    if page == 0 && matches!(op, "list" | "record") && !label(&v["title"]).is_empty() {
        items.push(json!({"id":arg,"title":label(&v["title"]),"subtitle":arg,"kind":"collection"}));
    }
    let total = pager["total"].as_u64().ok_or("Missing page information")?;
    let more = !rows.is_empty() && (page + 1) * SIZE < total;
    if state["match_files"] == true {
        let pending: Vec<_> = rows
            .iter()
            .take(SIZE as usize)
            .enumerate()
            .map(|(i, t)| {
                let title = label(&t["title"]);
                match number(&t["id"]) {
                    Some(id) if !title.is_empty() => {
                        json!({"id":format!("track:{id}"),"title":title,"artist":label(&t["artists"][0]["name"])})
                    }
                    _ => json!({"id":format!("missing:{page}:{i}")}),
                }
            })
            .collect();
        return match_files(json!({"op":"matches","pending":pending,"page":page,"more":more}), &Value::Null);
    }
    if page == 0 && matches!(op, "list" | "record") && !rows.is_empty() {
        items.push(link(&format!("matches:{arg}"), "collection", "Find local files", "Match title and first artist"));
    }
    for (i, r) in rows.into_iter().take(SIZE as usize).enumerate() {
        items.push(
            row(kind, r)
                .unwrap_or_else(|| json!({"id":format!("missing:{page}:{i}"),"kind":"track","title":"Unavailable"})),
        );
    }
    if kind == "track" { finish(items, more, page) } else { grid(items, more, page) }
}

export!(handle);

#[cfg(test)]
mod tests;
