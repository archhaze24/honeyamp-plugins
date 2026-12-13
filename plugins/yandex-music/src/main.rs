use honeyamp_plugin_sdk::{Request, Value, export};
use serde_json::json;
use std::fmt::Write;
mod catalog;

type Reply = Result<Value, String>;
const SIZE: u64 = 6;
const CHART: &str = "playlist:414787002:1076";
const TYPES: [&str; 4] = ["track", "artist", "album", "playlist"];

fn handle(request: Request) -> Reply {
    let v = request.params;
    if request.method == "resume" {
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
            {"id":"chart","title":"Chart"},{"id":"saved","title":"Saved pages"}]})),
        "browse" if p["tab"] == "chart" => detail(CHART, page),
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
                    _ => return Err("Unsupported Yandex Music link".into()),
                };
                return detail(&id, page);
            }
            if public_id(query) {
                return detail(query, page);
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
    Ok(json!({"$call":{"method":"http.get","params":{"host":"api.music.yandex.net","path":path},
        "state":{"op":op,"page":page,"arg":arg}}}))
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
            "records" => get(format!("/artists/{n}/direct-albums?{paging}"), "records", page, id),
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
    if let Some(ms) = v["durationMs"].as_u64() {
        item["duration_ms"] = json!(ms);
    }
    Some(item)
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
            return finish(items, (page + 1) * SIZE < rows.len() as u64, page);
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
    finish(items, more, page)
}

export!(handle);

#[cfg(test)]
mod tests;
