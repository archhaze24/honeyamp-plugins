use honeyamp_plugin_sdk::{Request, Value, run_session, source};
use serde_json::json;

#[path = "../../apple-music/src/catalog.rs"]
mod catalog;
mod service;
mod transport;

type Reply = Result<Value, String>;

fn main() -> std::io::Result<()> {
    let mut session = None;
    run_session(move |request| handle(request, &mut session, transport::Pipe::launch))
}

fn read(state: Value) -> Reply {
    Ok(json!({"$call":{"method":"storage.get","params":{"area":"data","key":"queue"},"state":state}}))
}

fn song_id(item: &Value) -> Result<catalog::Item, String> {
    let id = catalog::Item::parse(item["id"].as_str().ok_or("Select a song.")?)?;
    if item["kind"] != "track" || id.kind != "song" {
        return Err("Open the album and select a song.".into());
    }
    Ok(id)
}

fn queue(state: &Value, result: &Value) -> Reply {
    let mut items = match &result["value"] {
        Value::Null => Vec::new(),
        Value::Array(rows) if rows.len() <= 25 => rows.clone(),
        _ => return Err("Cannot read the Mac queue.".into()),
    };
    let ids = items.iter().map(song_id).collect::<Result<Vec<_>, _>>()?;
    if state["op"] == "list" {
        return page(state, json!({"items":items}));
    }
    let item = &state["item"];
    let id = song_id(item)?;
    let removed = if let Some(index) = ids.iter().position(|v| *v == id) {
        items.remove(index);
        true
    } else {
        if ids.iter().any(|v| v.id == id.id) {
            return Err("This song is already in the Mac queue for another catalog country. Remove it first.".into());
        }
        if items.len() == 25 {
            return Err("The Mac queue holds up to 25 songs. Remove one first.".into());
        }
        items.push(json!({"id":id.key(),"kind":"track","title":item["title"],
            "subtitle":item["subtitle"],"duration_ms":item["duration_ms"],"open":true}));
        false
    };
    let revision = result["revision"].as_u64().ok_or("Reopen the Mac queue and try again.")?;
    Ok(json!({"$call":{"method":"storage.set","on_error":true,
        "params":{"area":"data","key":"queue","value":items,"if_revision":revision},
        "state":{"op":"saved","removed":removed}}}))
}

fn capabilities(mut call: Value, params: &Value) -> Reply {
    let state = &mut call["$call"]["state"];
    state["external_service"] = json!(params["external_service"] == true);
    state["item_actions"] = json!(params["item_actions"] == true);
    Ok(call)
}

fn page(state: &Value, mut page: Value) -> Reply {
    for row in page["items"].as_array_mut().ok_or("Invalid catalog page.")? {
        if row["kind"] == "track" && state["external_service"] == true {
            row["play"] = json!(true);
        }
        if row["kind"] != "track" && state["item_actions"] == true {
            row["actions"] = json!(["open"]);
        }
    }
    Ok(page)
}

fn browse(method: &Value, p: &Value) -> Reply {
    match method.as_str() {
        Some("describe") => {
            let mut descriptor = json!({"name":"Apple Music for Mac","icon":"music","search":true,"tabs":[
                {"id":"topsongs","title":"Top songs"},{"id":"topalbums","title":"Top albums"},
                {"id":"queue","title":"Mac queue"}]});
            source::external_service(p, &mut descriptor, "session");
            Ok(descriptor)
        }
        Some("browse") if p["tab"] == "queue" => capabilities(read(json!({"op":"list"}))?, p),
        Some("detail") => capabilities(catalog::detail(p)?, p),
        Some("browse" | "search") => Ok(json!({"$call":{"method":"settings.get","params":{},
            "state":{"op":"settings","method":method,"params":p}}})),
        _ => Err("Unknown catalog request.".into()),
    }
}

fn handle<T: service::Player>(
    request: Request,
    session: &mut Option<service::Session<T>>,
    launch: impl FnOnce() -> Result<T, String>,
) -> Reply {
    let v = request.params;
    let context = &v["context"];
    match request.method.as_str() {
        "action.cancel" => {
            *session = None;
            Ok(json!({}))
        }
        "action.tick" if v["action"] == "session" => {
            let result = session.as_mut().ok_or("No Apple Music session.")?.step(context);
            if !matches!(&result, Ok(r) if r["next_ms"].is_u64() || r["$call"].is_object()) {
                *session = None;
            }
            result
        }
        "action.run" => {
            let item = &context["selection"];
            match v["action"].as_str() {
                Some("session") if context["network_allowed"] != true => {
                    Err("Turn on network access to start Apple Music.".into())
                }
                Some("session") if session.is_none() => {
                    let mut active = service::Session::new(launch()?)?;
                    let reply = active.step(context)?;
                    if reply["next_ms"].is_u64() {
                        *session = Some(active);
                    }
                    Ok(reply)
                }
                Some("queue") => {
                    song_id(item)?;
                    read(json!({"op":"toggle","item":item}))
                }
                Some("open") => {
                    Ok(json!({"open_url":catalog::Item::parse(item["id"].as_str().unwrap_or_default())?.url()}))
                }
                _ => Err("Unknown action.".into()),
            }
        }
        "interface.call" if v["interface"] == "honeyamp.music-source" => browse(&v["method"], &v["params"]),
        "resume" => {
            let s = &v["state"];
            let result = &v["result"];
            if matches!(s["op"].as_str(), Some("play_queue" | "play_album")) {
                let active = session.as_mut().ok_or("No Apple Music session.")?;
                let reply = active.resume(s, result, &v["error"]);
                if reply.is_err() {
                    *session = None;
                }
                return reply;
            }
            if v["error"].is_object() {
                return Err(if s["op"] == "saved" {
                    "Could not save changes. Reopen the Mac queue and try again."
                } else {
                    "Cannot reach the iTunes Store. Check network access."
                }
                .into());
            }
            match s["op"].as_str() {
                Some("catalog") => page(s, catalog::finish(s, result)?),
                Some("settings") => {
                    let p = &s["params"];
                    capabilities(catalog::start(&s["method"], p, result["country"].as_str().unwrap_or("US"))?, p)
                }
                Some("saved") => Ok(json!({"refresh_tabs":["queue"],
                    "message":if s["removed"]==true {"Removed from the Mac queue."} else {"Added to the Mac queue."}})),
                Some("list" | "toggle") => queue(s, result),
                _ => Err("Unknown queue request.".into()),
            }
        }
        _ => Err("Unknown Apple Music request.".into()),
    }
}

#[cfg(test)]
mod tests;
