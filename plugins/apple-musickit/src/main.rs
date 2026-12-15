use honeyamp_plugin_sdk::{Request, Value, run_session};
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

fn song_id(item: &Value) -> Result<String, String> {
    let id = item["id"].as_str().ok_or("Select a song.")?;
    catalog::Item::parse(id)?;
    if item["kind"] != "track" || id.split(':').nth(1) != Some("song") {
        return Err("Open the album and select a song.".into());
    }
    Ok(id.rsplit(':').next().unwrap().into())
}

fn queue<T: service::Player>(
    state: &Value,
    result: &Value,
    session: &mut Option<service::Session<T>>,
    launch: impl FnOnce() -> Result<T, String>,
) -> Reply {
    let mut items = match &result["value"] {
        Value::Null => Vec::new(),
        Value::Array(rows) if rows.len() <= 25 => rows.clone(),
        _ => return Err("Cannot read the Mac queue.".into()),
    };
    let ids = items.iter().map(song_id).collect::<Result<Vec<_>, _>>()?;
    match state["op"].as_str() {
        Some("list") => Ok(json!({"items":items})),
        Some("start") => {
            if ids.is_empty() {
                return Err("Add a song to the Mac queue first.".into());
            }
            let mut active = service::Session::new(launch()?, ids)?;
            let reply = active.step(&Value::Null)?;
            *session = Some(active);
            Ok(reply)
        }
        Some("toggle") => {
            let item = &state["item"];
            let id = song_id(item)?;
            let removed = if let Some(index) = ids.iter().position(|v| *v == id) {
                items.remove(index);
                true
            } else {
                if items.len() == 25 {
                    return Err("The Mac queue holds up to 25 songs. Remove one first.".into());
                }
                items.push(json!({"id":item["id"],"kind":"track","title":item["title"],
                    "subtitle":item["subtitle"],"duration_ms":item["duration_ms"],"open":true}));
                false
            };
            let revision = result["revision"].as_u64().ok_or("Reopen the Mac queue and try again.")?;
            Ok(json!({"$call":{"method":"storage.set","on_error":true,
                "params":{"area":"data","key":"queue","value":items,"if_revision":revision},
                "state":{"op":"saved","removed":removed}}}))
        }
        _ => Err("Unknown queue request.".into()),
    }
}

fn handle<T: service::Player>(
    request: Request,
    session: &mut Option<service::Session<T>>,
    launch: impl FnOnce() -> Result<T, String>,
) -> Reply {
    let v = request.params;
    let p = &v["params"];
    match request.method.as_str() {
        "action.cancel" => {
            *session = None;
            Ok(json!({}))
        }
        "action.tick" if v["action"] == "session" => {
            let result = session.as_mut().ok_or("No Apple Music session.")?.step(&v["context"]["external_control"]);
            if !matches!(&result, Ok(r) if r["next_ms"].is_u64()) {
                *session = None;
            }
            result
        }
        "action.run" => {
            let item = &v["context"]["selection"];
            match v["action"].as_str() {
                Some("session") if session.is_none() => read(json!({"op":"start"})),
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
        "interface.call" if v["interface"] == "honeyamp.music-source" => match v["method"].as_str() {
            Some("describe") => Ok(json!({"name":"Apple Music for Mac","icon":"music","search":true,"tabs":[
                {"id":"topsongs","title":"Top songs"},{"id":"topalbums","title":"Top albums"},{"id":"queue","title":"Mac queue"}]})),
            Some("browse") if p["tab"] == "queue" => read(json!({"op":"list"})),
            Some("detail") => catalog::detail(p),
            Some("browse" | "search") => Ok(
                json!({"$call":{"method":"settings.get","params":{},"state":{"op":"settings","method":v["method"],"params":p}}}),
            ),
            _ => Err("Unknown catalog request.".into()),
        },
        "resume" => {
            let s = &v["state"];
            let result = &v["result"];
            if v["error"].is_object() {
                return Err(if s["op"] == "saved" {
                    "Could not save changes. Reopen the Mac queue and try again."
                } else {
                    "Cannot reach the iTunes Store. Check network access."
                }
                .into());
            }
            match s["op"].as_str() {
                Some("catalog") => catalog::finish(s, result),
                Some("settings") => {
                    catalog::start(&s["method"], &s["params"], result["country"].as_str().unwrap_or("US"))
                }
                Some("saved") => Ok(
                    json!({"message":if s["removed"]==true {"Removed from the Mac queue."} else {"Added to the Mac queue."}}),
                ),
                _ => queue(s, result, session, launch),
            }
        }
        _ => Err("Unknown Apple Music request.".into()),
    }
}

#[cfg(test)]
mod tests;
