//! Optional membership checks for a page or queue batch. Never persist account
//! data in the public cache or send playback URLs through a continuation.
use super::*;
use honeyamp_yandex_music::{Account, Shelf, account_status, response};
use std::collections::HashSet;

fn request(mut call: Value, state: Value) -> Reply {
    call["on_error"] = json!(true);
    call["state"] = state;
    let mut reply = json!({});
    reply["$call"] = call;
    Ok(reply)
}

fn start(page: Value, ids: Value, kinds: Vec<&str>, list: Option<Value>) -> Reply {
    if (kinds.is_empty() && list.is_none()) || serde_json::to_vec(&page).map_or(true, |v| v.len() > 96 * 1024) {
        return Ok(page);
    }
    let mut state = json!({"op":"likes","kinds":kinds});
    state["page"] = page;
    state["ids"] = ids;
    if let Some(list) = list {
        state["playlist"] = list;
    }
    request(account_status(), state)
}

pub fn catalog(mut page: Value) -> Reply {
    let list = page.as_object_mut().and_then(|v| v.remove("$playlist"));
    let rows = array(&page["items"]).iter().chain(page.get("subject"));
    let mut kinds = Vec::new();
    for row in rows {
        if row["liked"].is_boolean() || row["actions"][0] != "like" {
            continue;
        }
        if let Some(&kind) = TYPES.iter().find(|&&k| row["kind"] == k)
            && !kinds.contains(&kind)
        {
            kinds.push(kind);
        }
    }
    // A playlist can contain only unavailable tracks. Ownership still matters
    // for removal even when there are no likes to look up.
    let list = list.filter(|_| array(&page["items"]).iter().any(playlist_edit::can_identify_track));
    start(page, Value::Null, kinds, list)
}

pub fn streams(mut page: Value, ids: Value) -> Reply {
    let rows = if page.is_array() { &mut page } else { &mut page["items"] };
    let mut any = false;
    for row in rows.as_array_mut().into_iter().flatten().filter(|v| v["stream"].is_object()) {
        row["stream"]["actions"] = library::like_actions(false);
        any = true;
    }
    if !any {
        return Ok(page);
    }
    start(page, ids, vec!["track"], None)
}

fn shelf(kind: &str) -> Option<Shelf> {
    match kind {
        "track" => Some(Shelf::Tracks),
        "artist" => Some(Shelf::Artists),
        "album" => Some(Shelf::Albums),
        "playlist" => Some(Shelf::Playlists),
        _ => None,
    }
}

fn membership(account: &Account, shelf: Shelf, data: &Value) -> Option<HashSet<String>> {
    let mut offset = 0;
    let mut ids = HashSet::new();
    loop {
        let chunk = account.page(shelf, data, offset).ok()?;
        ids.extend(chunk.items.into_iter().collect::<Option<Vec<_>>>()?);
        let Some(next) = chunk.next else { return Some(ids) };
        offset = next;
    }
}

fn apply(row: &mut Value, kind: &str, ids: &HashSet<String>, metadata_id: &Value) {
    let id = metadata_id.as_str().or_else(|| row["id"].as_str());
    let Some(id) = id else { return };
    let id = id.split_once(":album:").map_or(id, |(artist, _)| artist);
    let liked = ids.contains(id);
    let item = if row["stream"].is_object() {
        &mut row["stream"]
    } else if row["kind"] == kind && row["actions"][0] == "like" && !row["liked"].is_boolean() {
        row
    } else {
        return;
    };
    item["liked"] = json!(liked);
    item["actions"] = library::like_actions(liked);
}

pub fn resume(mut input: Value) -> Reply {
    let mut state = input["state"].take();
    let account = if state["uid"].is_number() {
        let Ok(account) = Account::parse(&json!({"account":{"uid":state["uid"]}})) else {
            return Ok(state["page"].take());
        };
        let key = state["kind"].take();
        let kind = key.as_str().unwrap_or_default();
        let result = &input["result"];
        let ids = if kind == "track" && result["status"] == 200 {
            result["text"]
                .as_str()
                .and_then(|text| account.track_ids(text).ok())
                .and_then(|rows| rows.into_iter().map(|id| id.map(|n| format!("track:{n}"))).collect())
        } else {
            response(result).ok().and_then(|data| membership(&account, shelf(kind)?, &data))
        };
        let Some(ids) = ids else {
            return Ok(state["page"].take());
        };
        let metadata = state["ids"].take();
        let page = &mut state["page"];
        if let Some(subject) = page.get_mut("subject") {
            apply(subject, kind, &ids, &Value::Null);
        }
        let rows = if page.is_array() { page } else { &mut page["items"] };
        for (i, row) in rows.as_array_mut().into_iter().flatten().enumerate() {
            apply(row, kind, &ids, &metadata[i]);
        }
        account
    } else {
        let Ok(data) = response(&input["result"]) else { return Ok(state["page"].take()) };
        let Ok(account) = Account::parse(&data) else { return Ok(state["page"].take()) };
        // Use the existing membership lookup to prove ownership. An item in
        // My playlists may also be someone else's followed playlist.
        if let Some(list) = state.as_object_mut().and_then(|v| v.remove("playlist")) {
            playlist_edit::offer_remove(&mut state["page"], &list, account.uid());
        }
        state["uid"] = json!(account.uid());
        account
    };
    let Some(kind) = state["kinds"].as_array_mut().and_then(Vec::pop) else {
        return Ok(state["page"].take());
    };
    let Some(shelf) = kind.as_str().and_then(shelf) else { return Ok(state["page"].take()) };
    state["kind"] = kind;
    request(account.request(shelf), state)
}
