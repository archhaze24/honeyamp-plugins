use super::{Reply, Value, json};

pub fn load(state: Value) -> Reply {
    Ok(json!({"$call":{"method":"storage.get","params":{"area":"data","key":"bookmarks"},"state":state}}))
}

pub fn finish(state: &Value, result: &Value) -> Reply {
    if state["op"] == "write" {
        return Ok(json!({"refresh_tabs":["bookmarks"],
            "message":if state["removed"]==true {"Bookmark removed."} else {"Bookmark saved."}}));
    }
    let mut items = match &result["value"] {
        Value::Null => Vec::new(),
        Value::Array(items) => items.clone(),
        _ => return Err("Cannot read bookmarks.".into()),
    };
    if state["op"] == "bookmarks" {
        return Ok(json!({"items":items}));
    }
    let item = &state["item"];
    let index = items.iter().position(|row| row["id"] == item["id"]);
    if let Some(i) = index {
        items.remove(i);
    } else {
        if items.len() >= 100 {
            return Err("Remove a bookmark before saving more than 100 items.".into());
        }
        items.insert(
            0,
            json!({"id":item["id"],"kind":item["kind"],"title":item["title"],
            "subtitle":item["subtitle"],"duration_ms":item["duration_ms"],"open":true}),
        );
    }
    let revision = result["revision"].as_u64().ok_or("Reopen Bookmarks and try again.")?;
    Ok(json!({"$call":{"method":"storage.set","on_error":true,
        "params":{"area":"data","key":"bookmarks","if_revision":revision,"value":items},
        "state":{"op":"write","removed":index.is_some()}}}))
}
