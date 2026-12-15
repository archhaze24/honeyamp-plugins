//! One connection per explicit request. Never retry a mutation after a lost reply.
use crate::catalog;
use serde_json::{Value, json};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket, client::client_with_config, protocol::WebSocketConfig};

const LOST: &str =
    "Soloist disconnected. Check playback before retrying. Check ws.port and update expired builds manually.";
const INACTIVE: &str = "Select your Soloist device in Spotify first. The setup example calls it My Mac.";
const INVALID: &str = "Unexpected Soloist response.";
const WAIT: Duration = Duration::from_secs(2);

struct Session {
    socket: WebSocket<TcpStream>,
    deadline: Instant,
}

impl Session {
    fn open(settings: &Value) -> Result<(Self, Value), String> {
        if settings["soloist-consent"] != true || settings["sample"] == true {
            return Err("Read the Spotify plugin README and allow local Soloist control in plugin settings.".into());
        }
        let port = settings["soloist-port"]
            .as_str()
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|n| *n >= 1024)
            .ok_or("Set the Soloist port from ws.port in plugin settings. Use a port above 1023.")?;
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let deadline = Instant::now() + WAIT;
        let stream = TcpStream::connect_timeout(&addr, WAIT).map_err(|_| LOST)?;
        stream.set_read_timeout(Some(WAIT)).map_err(|_| LOST)?;
        stream.set_write_timeout(Some(WAIT)).map_err(|_| LOST)?;
        let config = WebSocketConfig::default().max_message_size(Some(2 << 20)).max_frame_size(Some(2 << 20));
        let (socket, _) = client_with_config(format!("ws://{addr}/"), stream, Some(config)).map_err(|_| LOST)?;
        let mut session = Self { socket, deadline };
        session.receive("auth_state")?;
        let state = session.receive("playback_state")?;
        Ok((session, state))
    }

    fn send(&mut self, data: &Value) -> Result<(), String> {
        self.socket.send(Message::text(data.to_string())).map_err(|_| LOST.into())
    }

    fn receive(&mut self, expected: &str) -> Result<Value, String> {
        for _ in 0..64 {
            let time = self.deadline.checked_duration_since(Instant::now()).ok_or(LOST)?;
            self.socket.get_ref().set_read_timeout(Some(time)).map_err(|_| LOST)?;
            let text = match self.socket.read().map_err(|_| LOST)? {
                Message::Text(text) => text,
                Message::Ping(_) | Message::Pong(_) => continue,
                _ => return Err(LOST.into()),
            };
            let event: Value = serde_json::from_str(&text).map_err(|_| INVALID)?;
            let kind = event["type"].as_str().ok_or(INVALID)?;
            match kind {
                "error" => return Err("Soloist rejected the request. Check the device in Spotify.".into()),
                "auth_state" if event["logged_in"] != true => return Err(INACTIVE.into()),
                "auth_state" | "device_changed" | "playback_state" if event["is_active"] != true => {
                    return Err(INACTIVE.into());
                }
                _ => {}
            }
            if kind == expected {
                return Ok(event);
            }
        }
        Err(LOST.into())
    }
}

pub fn action(params: &Value, settings: &Value) -> Result<Value, String> {
    let name = params["action"].as_str().ok_or(INVALID)?;
    let command = match name {
        "soloist-play" | "soloist-play-item" => "play",
        "soloist-queue-item" => "add_to_queue",
        "soloist-pause" => "pause",
        "soloist-next" => "skip_next",
        "soloist-previous" => "skip_prev",
        "soloist-restart" => "seek",
        "soloist-status" => "status",
        _ => return Err(INVALID.into()),
    };
    let mut request = json!({"type":"command","command":command});
    if name.ends_with("-item") {
        let item = &params["context"]["selection"];
        let id = item["id"].as_str().ok_or("Select a Spotify item.")?;
        let (kind, _) = catalog::split(id)?;
        if item["kind"] != kind || kind == "artist" || (command == "add_to_queue" && kind != "track") {
            return Err("Choose a track to queue or a track, album or playlist to play.".into());
        }
        request["uri"] = format!("spotify:{id}").into();
    }
    if command == "seek" {
        request["position_ms"] = 0.into();
    }
    let (mut session, state) = Session::open(settings)?;
    if command == "status" {
        let status = state["status"].as_str().ok_or(INVALID)?;
        let title = title(&state["item"]);
        let message = catalog::clean(&format!("Soloist · {status} · {title}"));
        return Ok(json!({"message":message}));
    }
    if !state["available_actions"][command].is_object() {
        return Err("Soloist does not allow this action right now.".into());
    }
    session.send(&request)?;
    let reply = session.receive("command_result")?;
    if reply["command"] != command {
        return Err(LOST.into());
    }
    Ok(json!({"message":"Soloist accepted the command. Check playback in Spotify."}))
}

fn title(item: &Value) -> String {
    let name = catalog::clean(item["decorations"]["identity"]["name"].as_str().unwrap_or_default());
    if name.is_empty() { "Spotify item".into() } else { name }
}

pub fn queue(settings: &Value, cursor: &Value) -> Result<Value, String> {
    let offset = match cursor {
        Value::Null => 0,
        Value::String(s) => s.parse::<usize>().ok().filter(|n| *n <= 100_000).ok_or(INVALID)?,
        _ => return Err(INVALID.into()),
    };
    let (mut session, _) = Session::open(settings)?;
    session.send(&json!({"type":"command","command":"get_queue","limit":0}))?;
    let queue = session.receive("queue_changed")?;
    let entries = queue["upcoming"].as_array().ok_or(INVALID)?;
    let mut rows = Vec::new();
    for (i, entry) in entries.iter().enumerate().skip(offset).take(50) {
        let item = &entry["item"];
        let source = match entry["source"].as_str() {
            Some("context") => "Context",
            Some("queue") => "Queue",
            Some("autoplay") => "Autoplay",
            _ => "Spotify",
        };
        let id = item["uri"]
            .as_str()
            .and_then(|uri| uri.strip_prefix("spotify:"))
            .filter(|id| matches!(catalog::split(id), Ok(("track", _))));
        let mut row = json!({"title":title(item),"subtitle":format!("{} · {source}", i + 1)});
        if let Some(id) = id {
            row["id"] = id.into();
            row["kind"] = "track".into();
        } else {
            row["id"] = format!("soloist:{i}").into();
            row["kind"] = "collection".into();
        }
        rows.push(row);
    }
    let end = offset + rows.len();
    let next = (end < entries.len()).then(|| end.to_string());
    Ok(json!({"items":rows,"next_cursor":next}))
}
