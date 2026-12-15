use honeyamp_plugin_sdk::{Request, Value, export};
use serde_json::json;

mod bookmarks;
mod catalog;

type Reply = Result<Value, String>;

fn handle(request: Request) -> Reply {
    let v = request.params;
    match request.method.as_str() {
        "action.run" => {
            let item = &v["context"]["selection"];
            let id = catalog::Item::parse(item["id"].as_str().unwrap_or_default())?;
            match v["action"].as_str() {
                Some("open") => Ok(json!({"open_url":id.url()})),
                Some("bookmark") => bookmarks::load(json!({"op":"toggle","item":item})),
                _ => Err("Unknown action.".into()),
            }
        }
        "resume" => {
            let s = &v["state"];
            let result = &v["result"];
            if v["error"].is_object() {
                return Err(match v["error"]["code"].as_str() {
                    Some("stale_revision") => "Bookmarks changed. Try again.",
                    _ if s["op"] == "write" => "Could not save bookmarks.",
                    _ => "Cannot reach the iTunes Store. Check network access.",
                }
                .into());
            }
            match s["op"].as_str() {
                Some("settings") => {
                    catalog::start(&s["method"], &s["params"], result["country"].as_str().unwrap_or("US"))
                }
                Some("catalog") => catalog::finish(s, result),
                Some("toggle" | "write" | "bookmarks") => bookmarks::finish(s, result),
                _ => Err("Unknown response.".into()),
            }
        }
        "interface.call" if v["interface"] == "honeyamp.music-source" => {
            let p = &v["params"];
            match v["method"].as_str() {
                Some("describe") => Ok(json!({"name":"Apple Music","icon":"music","search":true,"tabs":[
                    {"id":"topsongs","title":"Top songs"},
                    {"id":"topalbums","title":"Top albums"},
                    {"id":"bookmarks","title":"Bookmarks"}]})),
                Some("browse") if p["tab"] == "bookmarks" => bookmarks::load(json!({"op":"bookmarks"})),
                Some("detail") => catalog::detail(p),
                Some("browse" | "search") => Ok(json!({"$call":{"method":"settings.get","params":{},
                    "state":{"op":"settings","method":v["method"],"params":p}}})),
                _ => Err("Unknown catalog request.".into()),
            }
        }
        _ => Err("Expected an Apple Music catalog request.".into()),
    }
}

export!(handle);

#[cfg(test)]
mod tests;
