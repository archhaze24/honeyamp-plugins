mod catalog;
mod connect;
mod demo;
mod device;
mod home;
mod login;
mod soloist;
#[cfg(test)]
mod tests;

use honeyamp_plugin_sdk::{Request, Value};
use serde_json::json;

fn action(params: &Value) -> Result<Value, String> {
    let name = params["action"].as_str().ok_or("Missing action.")?;
    if name.starts_with("soloist-") {
        return Ok(json!({"$call":{"method":"settings.get","params":{},"state":{"soloist":params}}}));
    }
    if matches!(name, "forward" | "backward") {
        return Ok(json!({"$call":{"method":"account.request","params":{"path":"/v1/me/player"},
            "state":{"seek":name},"on_error":true}}));
    }
    let page = match name {
        "library" => Some("collection"),
        "liked" => Some("collection/tracks"),
        "albums" => Some("collection/albums"),
        "artists" => Some("collection/artists"),
        "playlists" => Some("collection/playlists"),
        "search" => Some("search"),
        "discover" => Some(""),
        _ => None,
    };
    if let Some(page) = page {
        login::open(&format!("https://open.spotify.com/{page}"))?;
        return Ok(json!({"message":"Opened the Spotify web player."}));
    }
    let mut request = if matches!(name, "play-item" | "queue-item" | "open-item") {
        let selection = &params["context"]["selection"];
        let id = selection["id"].as_str().ok_or("Select a Spotify item.")?;
        if id.starts_with("sample:") {
            return Ok(json!({"message":"Sample data only. No device or browser was opened."}));
        }
        let (kind, key) = catalog::split(id)?;
        if selection["kind"] != kind {
            return Err("Select an available Spotify item.".into());
        }
        match name {
            "open-item" => {
                login::open(&format!("https://open.spotify.com/{kind}/{key}"))?;
                return Ok(json!({"message":"Opened in Spotify."}));
            }
            "queue-item" if kind == "track" => {
                json!({"method":"POST","path":format!("queue?uri=spotify%3Atrack%3A{key}")})
            }
            "queue-item" => return Err("Select one track for the Spotify queue.".into()),
            _ => {
                let uri = format!("spotify:{id}");
                let body = if kind == "track" { json!({"uris":[uri]}) } else { json!({"context_uri":uri}) };
                json!({"method":"PUT","path":"play","body":body})
            }
        }
    } else {
        let (path, post) = connect::command(name)?;
        json!({"path":path,"method":if post{"POST"}else{"PUT"}})
    };
    request["path"] = format!("/v1/me/player/{}", request["path"].as_str().unwrap_or_default()).into();
    Ok(json!({"$call":{"method":"account.request","params":request,"state":{"command":true},"on_error":true}}))
}

fn resume(p: &Value) -> Result<Value, String> {
    let state = &p["state"];
    if state["device"] == true {
        return device::resume(state, &p["result"], &p["error"]);
    }
    let result = &p["result"];
    if let Some(params) = state.get("soloist") {
        return soloist::action(params, result);
    }
    if let Some(call) = state.get("catalog") {
        return catalog::request(call, result);
    }
    if p["error"]["code"] == "sign_in_required" || result["status"] == 401 {
        return Err("Run :spotify login, then reopen this tab.".into());
    }
    if state["home"] == true {
        return home::resume(state.clone(), result, &p["error"]);
    }
    if !p["error"].is_null() {
        let message = match p["error"]["message"].as_str() {
            Some("Account access cancelled.") => "Check network access in Settings and try again.",
            Some("System credential storage unavailable.") => "System credential storage is unavailable.",
            Some("Account request failed.") => "Spotify connection failed. Check playback before retrying.",
            _ => "Check network access and system credentials. For large replies reduce Page size.",
        };
        return Err(message.into());
    }
    let code = result["status"].as_u64().and_then(|v| u16::try_from(v).ok()).ok_or("Missing Spotify status.")?;
    if !(200..300).contains(&code) {
        if state["view"].is_string() && state["view"] != "queue" {
            return Err(match code {
                403 if state["view"] == "playlist" => {
                    "Spotify limits playlist contents to owners and collaborators. Open this playlist in Spotify."
                }
                403 => "Spotify denied access to this page. Check the account and app permissions.",
                404 => "Spotify item not found.",
                429 => connect::problem(code),
                _ => "Spotify could not load this page. Try again later.",
            }
            .into());
        }
        return Err(connect::problem(code).into());
    }
    if state["command"] == true {
        return Ok(json!({"message":"Command sent to Spotify Connect."}));
    }
    if code == 204 && state["seek"].is_string() {
        return Err(connect::problem(404).into());
    }
    if code == 204 && state["view"] == "queue" {
        return Ok(json!({"items":[]}));
    }
    let data: Value =
        serde_json::from_str(result["text"].as_str().unwrap_or_default()).map_err(|_| "Invalid Spotify response.")?;
    if let Some(direction) = state["seek"].as_str() {
        let missing = "Start a seekable Spotify track on an active device.";
        if data["device"]["is_restricted"] == true
            || data["actions"]["disallows"]["seeking"] == true
            || data["currently_playing_type"] != "track"
        {
            return Err(missing.into());
        }
        let device = data["device"]["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 256).ok_or(missing)?;
        let current = data["progress_ms"].as_u64().ok_or(missing)?;
        let duration = data["item"]["duration_ms"].as_u64().filter(|n| *n > 0).ok_or(missing)?;
        let target = match direction {
            "forward" => current.saturating_add(15000).min(duration - 1),
            "backward" => current.saturating_sub(15000),
            _ => return Err(missing.into()),
        };
        let query = form_urlencoded::Serializer::new(String::new()).append_pair("device_id", device).finish();
        let path = format!("/v1/me/player/seek?position_ms={target}&{query}");
        return Ok(
            json!({"$call":{"method":"account.request","params":{"method":"PUT","path":path},"state":{"command":true},"on_error":true}}),
        );
    }
    catalog::page(state, &data)
}

fn handle(request: Request) -> Result<Value, String> {
    let p = request.params;
    match request.method.as_str() {
        "action.run" => action(&p),
        "interface.call" if p["interface"] == "honeyamp.music-source" => {
            Ok(json!({"$call":{"method":"settings.get","params":{},"state":{"catalog":p}}}))
        }
        "resume" => resume(&p),
        _ => Err("Unsupported Spotify request.".into()),
    }
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            let mut service = soloist::Service::default();
            let mut modes = false;
            honeyamp_plugin_sdk::run_session(move |request| {
                let p = &request.params;
                if request.method == "action.run" {
                    modes = p["context"]["external_modes"] == true;
                }
                let mut reply = match request.method.as_str() {
                    "action.run" | "action.tick" if p["action"] == "connect-session" => device::step(&p["context"]),
                    "action.run" if p["action"] == "librespot-session" => device::discover(&p["context"]),
                    "action.tick" if p["action"] == "librespot-session" => device::named_step(&p["context"]),
                    "action.run" | "action.tick" if p["action"] == "soloist-session" => {
                        if p["context"]["network_allowed"] == false {
                            return service.disconnect();
                        }
                        Ok(json!({"$call":{"method":"settings.get","params":{},
                            "state":{"control":p["context"]["external_control"],"rich":p["context"]["external_artwork"]}}}))
                    }
                    "resume" if p["state"]["soloist_selection"].is_string() => service.selected(p),
                    "resume" if p["state"].get("control").is_some() => {
                        service.rich = p["state"]["rich"] == true;
                        service.step(&p["result"], &p["state"]["control"])
                    }
                    "action.cancel" => Ok(json!({})),
                    _ => handle(request),
                }?;
                if !modes && let Some(row) = reply.get_mut("external").and_then(Value::as_object_mut) {
                    for key in ["volume", "shuffle", "repeat"] {
                        row.remove(key);
                    }
                }
                Ok(reply)
            })
            .map_err(|_| "Plugin I/O failed.".into())
        }
        [cmd, client] if cmd == "login" => {
            login::login(client)?;
            println!("Spotify Connect signed in.");
            Ok(())
        }
        [cmd] if cmd == "logout" => {
            println!("{}", connect::run("logout")?);
            Ok(())
        }
        [cmd, input] if matches!(cmd.as_str(), "play" | "queue" | "seek") => {
            println!("{}", connect::target(cmd, input)?);
            Ok(())
        }
        _ => Err("Use honeyamp-spotify login CLIENT_ID, logout, play LINK, queue LINK or seek SECONDS.".into()),
    }
}
