mod connect;
mod demo;
mod login;

use honeyamp_plugin_sdk::{Request, Value};
use serde_json::json;

fn action(name: &str) -> connect::Result<&'static str> {
    let page = match name {
        "library" => "collection",
        "liked" => "collection/tracks",
        "albums" => "collection/albums",
        "artists" => "collection/artists",
        "playlists" => "collection/playlists",
        "search" => "search",
        "discover" => "",
        other => return connect::run(other),
    };
    login::open(&format!("https://open.spotify.com/{page}"))?;
    Ok("Opened the Spotify web player.")
}

fn handle(request: Request) -> Result<Value, String> {
    let p = request.params;
    match request.method.as_str() {
        "action.run" => Ok(json!({"message":action(p["action"].as_str().ok_or("Missing action.")?)?})),
        "interface.call" if p["interface"] == "honeyamp.music-source" => {
            if p["method"] == "describe" {
                return Ok(demo::describe());
            }
            Ok(json!({"$call":{"method":"settings.get","params":{},"state":p}}))
        }
        "resume" => demo::page(&p["state"], p["result"]["page-size"].as_u64().unwrap_or(20) as usize),
        _ => Err("Unsupported Spotify request.".into()),
    }
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => honeyamp_plugin_sdk::run(handle).map_err(|_| "Plugin I/O failed.".into()),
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
