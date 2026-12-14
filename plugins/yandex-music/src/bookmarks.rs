use super::{Reply, array, finish, label, link, public_id};
use serde_json::{Value, json};

const LIMIT: usize = 200;
const PAGE: usize = 20;

fn load(state: Value) -> Reply {
    Ok(json!({"$call":{"method":"storage.get","params":{"area":"data","key":"bookmarks"},"state":state}}))
}

pub fn read(page: u32) -> Reply {
    load(json!({"op":"bookmarks","page":page}))
}

pub fn toggle(selection: &Value) -> Reply {
    let id = label(&selection["id"]);
    let title = label(&selection["title"]);
    if !public_id(&id) || title.is_empty() {
        return Err("Select a catalog track, album, artist or playlist.".into());
    }
    let kind = id.split_once(':').unwrap().0;
    let mut item = link(&id, kind, &title, &label(&selection["subtitle"]));
    if let Some(duration) = selection["duration_ms"].as_u64() {
        item["duration_ms"] = json!(duration);
    }
    load(json!({"op":"toggle","item":item}))
}

pub fn resume(state: &Value, result: &Value) -> Reply {
    if state["op"] == "write" {
        return Ok(json!({"message":if state["removed"]==true {"Bookmark removed."}else{"Bookmark saved."}}));
    }
    let saved = &result["value"];
    if !saved.is_null() && !saved.is_array() {
        return Err("Cannot read bookmarks.".into());
    }
    let mut items = array(saved).to_vec();
    if state["op"] == "bookmarks" {
        let page = state["page"].as_u64().unwrap_or_default();
        let start = usize::try_from(page).unwrap_or(usize::MAX).saturating_mul(PAGE);
        if items.is_empty() && page == 0 {
            items.push(json!({"id":"help","kind":"collection","title":"Right-click a catalog item to save it here."}));
        }
        let more = items.len() > start.saturating_add(PAGE);
        return finish(items.into_iter().skip(start).take(PAGE).collect(), more, page);
    }
    let item = &state["item"];
    let at = items.iter().position(|row| row["id"] == item["id"]);
    if let Some(i) = at {
        items.remove(i);
    } else {
        if items.len() >= LIMIT {
            return Err("Remove a bookmark before saving more than 200 items.".into());
        }
        items.insert(0, item.clone());
        if serde_json::to_vec(&items).map_err(|_| "Invalid bookmark")?.len() > 480 * 1024 {
            return Err("Bookmark storage is full.".into());
        }
    }
    let revision = result["revision"].as_u64().ok_or("Missing bookmark revision")?;
    Ok(json!({"$call":{"method":"storage.set","on_error":true,
        "params":{"area":"data","key":"bookmarks","if_revision":revision,"value":items},
        "state":{"op":"write","removed":at.is_some()}}}))
}
