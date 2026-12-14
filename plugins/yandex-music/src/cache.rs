//! Keep only the first public page of each discovery tab. Never cache searches or audio.
use super::{Reply, array};
use serde_json::{Value, json};

pub fn first(mut request: Value, key: &str, page: u32) -> Reply {
    if page == 0 {
        request["$call"]["state"]["cache"] = json!(key);
    }
    Ok(request)
}

pub fn resume(input: &Value) -> Option<Reply> {
    let state = &input["state"];
    let result = &input["result"];
    match state["op"].as_str()? {
        // A failed cache write must not hide a successful live page.
        "cached" => return Some(Ok(state["page"].clone())),
        "offline" => return Some(offline(&result["value"])),
        _ => (),
    }
    let key = state["cache"].as_str()?;
    if input["error"].is_object() || result["status"].as_u64().is_some_and(|s| s >= 500) {
        return Some(Ok(json!({"$call":{"method":"storage.get","params":{"area":"cache","key":key},
            "state":{"op":"offline"}}})));
    }
    Some(super::resume(state, result).map(|page| {
        if array(&page["items"]).is_empty() {
            return page;
        }
        json!({"$call":{"method":"storage.set","on_error":true,"params":{"area":"cache","key":key,"value":page},
            "state":{"op":"cached","page":page}}})
    }))
}

fn offline(page: &Value) -> Reply {
    if array(&page["items"]).is_empty() {
        return Err("Cannot load this page. Check network access.".into());
    }
    let mut items = vec![
        json!({"kind":"collection","id":"offline","title":"Saved copy","subtitle":"Reconnect to open items or refresh this tab."}),
    ];
    for mut item in array(&page["items"]).iter().take(99).cloned() {
        if let Some(fields) = item.as_object_mut() {
            fields.remove("artwork");
            fields.remove("open");
            fields.remove("play");
        }
        items.push(item);
    }
    Ok(json!({"items":items}))
}
