//! Keep one connection per service or standalone request. Never retry a mutation after a lost reply.
use crate::catalog;
use serde_json::{Value, json};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tungstenite::{Message, WebSocket, client::client_with_config, protocol::WebSocketConfig};

const LOST: &str =
    "Soloist disconnected. Check playback before retrying. Check ws.port and update expired builds manually.";
const INACTIVE: &str = "Select your Soloist device in Spotify first. The setup example calls it honeyamp-Soloist.";
const INVALID: &str = "Unexpected Soloist response.";
const WAIT: Duration = Duration::from_secs(2);
const MISSING: &str = "Start Soloist or enter the port from ws.port.";

struct Session {
    name: Option<String>,
    queue_changed: bool,
    socket: WebSocket<TcpStream>,
    deadline: Instant,
    port: u16,
}

impl Session {
    fn port(settings: &Value) -> Result<Option<u16>, String> {
        if settings["soloist-consent"] != true || settings["sample"] == true {
            return Err("Read the Spotify plugin README and allow local Soloist control in plugin settings.".into());
        }
        let value = settings["soloist-port"].as_str().unwrap_or_default();
        let detected;
        let value = if value == "auto" {
            let home = std::env::home_dir();
            let dir = if cfg!(target_os = "macos") {
                home.map(|h| h.join("Library/Application Support/soloist"))
            } else if cfg!(target_os = "linux") {
                std::env::var_os("XDG_DATA_HOME")
                    .map(std::path::PathBuf::from)
                    .or_else(|| home.map(|h| h.join(".local/share")))
                    .map(|p| p.join("soloist"))
            } else {
                None
            };
            let path = dir.filter(|dir| dir.is_absolute()).ok_or(MISSING)?.join("ws.port");
            let meta = match path.symlink_metadata() {
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                result => result.map_err(|_| MISSING)?,
            };
            if !meta.is_file() || meta.len() > 16 {
                return Err(MISSING.into());
            }
            detected = std::fs::read_to_string(path).map_err(|_| MISSING)?;
            detected.trim()
        } else {
            value
        };
        value
            .parse::<u16>()
            .ok()
            .filter(|n| *n >= 1024)
            .map(Some)
            .ok_or_else(|| "Set the Soloist port from ws.port in plugin settings. Use a port above 1023.".into())
    }

    fn open(settings: &Value) -> Result<(Self, Value), String> {
        let port = Self::port(settings)?.ok_or(MISSING)?;
        Self::connect(port)?.ok_or_else(|| LOST.into())
    }

    // Only a refused TCP connection means the recorded port is stale. Never
    // start a second receiver after a handshake or authentication failure.
    fn connect(port: u16) -> Result<Option<(Self, Value)>, String> {
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let deadline = Instant::now() + WAIT;
        let stream = match TcpStream::connect_timeout(&addr, WAIT) {
            Err(error) if error.kind() == ErrorKind::ConnectionRefused => return Ok(None),
            result => result.map_err(|_| LOST)?,
        };
        stream.set_read_timeout(Some(WAIT)).map_err(|_| LOST)?;
        stream.set_write_timeout(Some(WAIT)).map_err(|_| LOST)?;
        let config = WebSocketConfig::default().max_message_size(Some(2 << 20)).max_frame_size(Some(2 << 20));
        let (socket, _) = client_with_config(format!("ws://{addr}/"), stream, Some(config)).map_err(|_| LOST)?;
        let mut session = Self { socket, deadline, port, queue_changed: false, name: None };
        let auth = session.receive("auth_state")?;
        session.name = auth["device_name"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        let state = session.receive("playback_state")?;
        Ok(Some((session, state)))
    }

    fn send(&mut self, data: &Value) -> Result<(), String> {
        self.socket.send(Message::text(data.to_string())).map_err(|_| LOST.into())
    }

    fn command(&mut self, state: &Value, request: &Value) -> Result<(), String> {
        let command = request["command"].as_str().ok_or(INVALID)?;
        let action = match command {
            "set_shuffle" => "shuffle",
            "set_repeat_track" | "set_repeat_context" => "set_repeat",
            other => other,
        };
        if command != "set_volume" && !state["available_actions"][action].is_object() {
            return Err("Soloist does not allow this action right now.".into());
        }
        self.send(request)?;
        let reply = self.receive("command_result")?;
        if reply["command"] != command {
            return Err(LOST.into());
        }
        Ok(())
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
            if kind == "queue_changed" && expected != kind {
                self.queue_changed = true;
            }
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

fn option_commands(control: &Value) -> Result<Vec<Value>, String> {
    let toggle = |command: &str, enabled: bool| json!({"type":"command","command":command,"enabled":enabled});
    match control["command"].as_str() {
        Some("shuffle") => Ok(vec![toggle("set_shuffle", control["shuffle"].as_bool().ok_or(INVALID)?)]),
        Some("volume") => {
            let volume = control["volume"].as_u64().filter(|v| *v <= 100).ok_or(INVALID)?;
            Ok(vec![json!({"type":"command","command":"set_volume","volume":volume})])
        }
        Some("repeat") => match control["repeat"].as_str() {
            Some("one") => Ok(vec![toggle("set_repeat_context", false), toggle("set_repeat_track", true)]),
            Some("off" | "all") => {
                Ok(vec![toggle("set_repeat_track", false), toggle("set_repeat_context", control["repeat"] == "all")])
            }
            _ => Err(INVALID.into()),
        },
        _ => Err(INVALID.into()),
    }
}

fn selection_uri(item: &Value, queue: bool) -> Result<String, String> {
    let id = item["id"].as_str().ok_or("Select a Spotify item.")?;
    let (kind, _) = catalog::split(id)?;
    if item["kind"] != kind || kind == "artist" || (queue && kind != "track") {
        return Err("Choose a track to queue or a track, album or playlist to play.".into());
    }
    Ok(format!("spotify:{id}"))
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
        request["uri"] = selection_uri(&params["context"]["selection"], command == "add_to_queue")?.into();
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
    session.command(&state, &request)?;
    Ok(json!({"message":"Soloist accepted the command. Check playback in Spotify."}))
}

fn autostart(settings: &Value) -> bool {
    settings["player"] == "Soloist"
        && settings["soloist-consent"] == true
        && settings["soloist-start"] == true
        && settings["soloist-port"] == "auto"
        && settings["sample"] != true
}

fn executable(dir: &Path) -> Option<PathBuf> {
    if !dir.is_absolute() {
        return None;
    }
    let path = dir.join("soloist").canonicalize().ok()?;
    if !path.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let owner = std::env::home_dir()?.metadata().ok()?.uid();
        if path.metadata().ok()?.mode() & 0o111 == 0 {
            return None;
        }
        let directory = dir.canonicalize().ok()?;
        for parent in directory.ancestors().chain(path.ancestors()) {
            let meta = parent.metadata().ok()?;
            if meta.mode() & 0o002 != 0 || (meta.uid() != 0 && meta.uid() != owner) {
                return None;
            }
        }
    }
    Some(path)
}

struct Receiver {
    child: Child,
    started: Instant,
}

impl Receiver {
    fn start() -> Result<Self, String> {
        let home = std::env::home_dir().filter(|dir| dir.is_absolute()).ok_or(MISSING)?;
        let path = std::env::var_os("HONEYAMP_EXEC_PATH").unwrap_or_default();
        let dirs = [
            home.join(".local/bin"),
            home.join("bin"),
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/usr/bin"),
            home.join("Applications/Soloist.app/Contents/MacOS"),
            PathBuf::from("/Applications/Soloist.app/Contents/MacOS"),
        ];
        let program = std::env::split_paths(&path)
            .chain(dirs)
            .find_map(|dir| executable(&dir))
            .ok_or("Install the Soloist executable in ~/.local/bin or start Soloist manually.")?;
        let mut command = Command::new(program);
        command.env_clear().env("HOME", &home);
        // The native plugin starts with a clean environment. PipeWire needs the
        // user's runtime directory to find the desktop audio socket.
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::MetadataExt;
            if let Ok(meta) = home.metadata() {
                let uid = meta.uid();
                let dir = PathBuf::from(format!("/run/user/{uid}"));
                if dir.symlink_metadata().is_ok_and(|m| m.is_dir() && m.uid() == uid && m.mode() & 0o077 == 0) {
                    command.env("XDG_RUNTIME_DIR", dir);
                }
            }
        }
        let child = command
            .args(["--ws", "127.0.0.1:0", "--device-name", "honeyamp-Soloist"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Could not start Soloist. Run it manually to check the installation.")?;
        Ok(Self { child, started: Instant::now() })
    }

    fn check(&mut self) -> Result<(), String> {
        if let Some(status) = self.child.try_wait().map_err(|_| LOST)? {
            return Err(if status.code() == Some(10) {
                "This Soloist build expired. Download a new version from Spotify."
            } else {
                "Soloist exited. Run it manually to check the installation and setup."
            }
            .into());
        }
        Ok(())
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
pub struct Service {
    receiver: Option<Receiver>,
    selection: Option<(Value, Value)>,
    pub rich: bool,
    queue_track: Option<String>,
    settle_queue: Option<Instant>,
    upcoming: Vec<Value>,
    session: Option<Session>,
    acquired: bool,
    waiting_since: Option<Instant>,
}

impl Service {
    // The local play command takes one URI. The Web API also accepts a list or an offset.
    pub fn selected(&mut self, p: &Value) -> Result<Value, String> {
        let reply = self.finish_selection(p);
        if reply.is_err() {
            self.receiver = None;
        }
        reply
    }

    fn finish_selection(&mut self, p: &Value) -> Result<Value, String> {
        let result = &p["result"];
        let code = result["status"].as_u64().ok_or("Could not reach Spotify for this selection.")?;
        if !(200..300).contains(&code) {
            return Err(crate::connect::problem(code as u16).into());
        }
        if p["state"]["soloist_selection"] == "play" {
            let (_, external) = self.selection.take().ok_or(INVALID)?;
            self.queue_track = None;
            return Ok(json!({"next_ms":100,"external":external}));
        }
        let name = self.session.as_ref().and_then(|s| s.name.as_deref()).ok_or(INACTIVE)?;
        let data: Value = serde_json::from_str(result["text"].as_str().ok_or(INVALID)?).map_err(|_| INVALID)?;
        let mut matches = data["devices"].as_array().ok_or(INACTIVE)?.iter().filter(|d| d["name"] == name);
        let d = matches.next().ok_or(INACTIVE)?;
        if matches.next().is_some() || d["is_active"] != true || d["is_restricted"] != false {
            return Err(INACTIVE.into());
        }
        let id = d["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 256).ok_or(INACTIVE)?;
        let query = form_urlencoded::Serializer::new(String::new()).append_pair("device_id", id).finish();
        let (body, _) = self.selection.as_ref().ok_or(INVALID)?;
        Ok(
            json!({"$call":{"method":"account.request","params":{"method":"PUT","path":format!("/v1/me/player/play?{query}"),"body":body},"state":{"soloist_selection":"play"},"on_error":true}}),
        )
    }

    pub fn disconnect(&mut self) -> Result<Value, String> {
        if self.acquired
            && let Some(session) = &self.session
        {
            return self.step(
                &json!({"soloist-consent":true,"soloist-port":session.port.to_string()}),
                &json!({"command":"stop"}),
            );
        }
        self.receiver = None;
        Err("Network access disabled.".into())
    }

    pub fn step(&mut self, settings: &Value, control: &Value) -> Result<Value, String> {
        let reply = self.tick(settings, control);
        // The host can terminate the plugin as soon as it receives a final reply.
        if reply.is_err() || control["command"] == "stop" {
            self.receiver = None;
        }
        reply
    }

    fn tick(&mut self, settings: &Value, control: &Value) -> Result<Value, String> {
        let command = control["command"].as_str();
        if !self.acquired && command == Some("stop") {
            return Ok(json!({}));
        }
        if let Some(receiver) = &mut self.receiver {
            receiver.check()?;
            if command != Some("stop") && !autostart(settings) {
                return Err("Soloist startup settings changed. Restart playback.".into());
            }
        }
        let state = match &mut self.session {
            None => {
                let port = Session::port(settings)?;
                let connection = match port {
                    Some(port) => Session::connect(port),
                    None => Ok(None),
                };
                let (session, state) = match connection {
                    Ok(Some(pair)) => pair,
                    Err(error) if self.receiver.is_none() || error != INACTIVE => return Err(error),
                    _ if !autostart(settings) => return Err(if port.is_some() { LOST } else { MISSING }.into()),
                    _ => {
                        if let Some(receiver) = &self.receiver {
                            if receiver.started.elapsed() > Duration::from_secs(90) {
                                return Err(INACTIVE.into());
                            }
                        } else {
                            self.receiver = Some(Receiver::start()?);
                        }
                        return Ok(json!({"next_ms":500,"progress":{"message":INACTIVE}}));
                    }
                };
                self.session = Some(session);
                self.waiting_since = Some(Instant::now());
                state
            }
            Some(session) => {
                if Session::port(settings)? != Some(session.port) {
                    return Err(
                        "Soloist port changed. Copy the number from ws.port to settings and restart the session."
                            .into(),
                    );
                }
                session.deadline = Instant::now() + WAIT;
                session.send(&json!({"type":"command","command":"get_state"}))?;
                session.receive("playback_state")?
            }
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        let mut external = snapshot(&state, now)?;
        if command == Some("acquired") {
            self.acquired = true;
        }
        if !self.acquired && self.waiting_since.is_some_and(|start| start.elapsed() > Duration::from_secs(5)) {
            return Err("Honeyamp did not grant control. Use a build with external playback support.".into());
        }
        if self.rich && command != Some("stop") {
            enrich(&mut external, &state["item"]);
            let track = external["id"].as_str().map(str::to_owned);
            let session = self.session.as_mut().ok_or(LOST)?;
            let changed = track != self.queue_track;
            if changed || session.queue_changed || self.settle_queue.is_some_and(|at| Instant::now() >= at) {
                // Soloist can publish a partial queue while the new context loads.
                self.settle_queue = changed.then(|| Instant::now() + Duration::from_secs(2));
                session.queue_changed = false;
                session.send(&json!({"type":"command","command":"get_queue","limit":20}))?;
                let queue = session.receive("queue_changed")?;
                self.upcoming = queue["upcoming"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(20)
                    .filter_map(|row| upcoming(&row["item"]))
                    .collect();
                self.queue_track = track;
            }
            external["upcoming"] = json!(self.upcoming);
        }
        if self.acquired
            && let Some(cmd) = command
        {
            let paused = matches!(state["status"].as_str(), Some("paused" | "idle"));
            let name = match cmd {
                "acquired" => None,
                "play_item" => Some("play"),
                "queue_item" => Some("add_to_queue"),
                "play" if state["status"] == "playing" => None,
                "play" => Some("play"),
                "pause" | "stop" if paused && !state["available_actions"]["pause"].is_object() => None,
                "pause" | "stop" => Some("pause"),
                "next" => Some("skip_next"),
                "previous" => Some("skip_prev"),
                "seek" => Some("seek"),
                "volume" | "shuffle" | "repeat" => {
                    let session = self.session.as_mut().ok_or(LOST)?;
                    for request in option_commands(control)? {
                        session.command(&state, &request)?;
                    }
                    None
                }
                _ => return Err(INVALID.into()),
            };
            if let Some(name) = name {
                let mut request = json!({"type":"command","command":name});
                if name == "seek" {
                    request["position_ms"] = control["position_ms"].as_u64().ok_or(INVALID)?.into();
                }
                if matches!(cmd, "play_item" | "queue_item") {
                    request["uri"] = selection_uri(control, cmd == "queue_item")?.into();
                    if cmd == "play_item"
                        && (control["event_context"].is_string()
                            || control["following"].as_array().is_some_and(|v| !v.is_empty()))
                    {
                        let body = crate::device::playback_body(control)?;
                        if body["offset"]["position"] == 0 {
                            request["uri"] = body["context_uri"].clone();
                        } else {
                            self.selection = Some((body, external));
                            return Ok(
                                json!({"$call":{"method":"account.request","params":{"path":"/v1/me/player/devices"},"state":{"soloist_selection":"find"},"on_error":true}}),
                            );
                        }
                    }
                }
                self.session.as_mut().ok_or(LOST)?.command(&state, &request)?;
                if matches!(cmd, "queue_item" | "play_item" | "next" | "previous") {
                    self.queue_track = None;
                }
            }
            if cmd == "stop" {
                return Ok(json!({}));
            }
        }
        // A command_result only confirms dispatch. Publish the last observed snapshot.
        Ok(json!({"next_ms":100,"external":external}))
    }
}

fn enrich(row: &mut Value, item: &Value) {
    let d = &item["decorations"];
    if let Some(covers) = d["visual_identity"]["cover"].as_array() {
        let images: Vec<_> = covers
            .iter()
            .map(|cover| {
                let width = match cover["size"].as_str() {
                    Some("large" | "xlarge") => 640,
                    Some("default") => 300,
                    _ => 64,
                };
                json!({"url":cover["url"],"width":width})
            })
            .collect();
        if let Some(url) = catalog::large_artwork(&json!({"images":images})) {
            row["artwork_url"] = url.into();
        }
    }
    for (field, kind, entity) in
        [("album_id", "album", &d["parent"]["entity"]), ("artist_id", "artist", &d["creators"][0]["entity"])]
    {
        if let Some(id) = entity["uri"].as_str().and_then(|v| v.strip_prefix("spotify:"))
            && catalog::split(id).is_ok_and(|(k, _)| k == kind)
        {
            row[field] = id.into();
        }
    }
}

fn upcoming(item: &Value) -> Option<Value> {
    let mut row = snapshot(&json!({"item":item,"status":"paused"}), 0).ok()?;
    row["id"].as_str()?;
    row["duration_ms"].as_u64()?;
    enrich(&mut row, item);
    let mut out = json!({"id":row["id"],"duration_ms":row["duration_ms"],"title":row["title"],
        "artist":row["artist"].as_str().unwrap_or_default(),"album":row["album"].as_str().unwrap_or_default()});
    for name in ["album_id", "artwork_url"] {
        if row[name].is_string() {
            out[name] = row[name].take();
        }
    }
    Some(out)
}

fn field(text: &str) -> String {
    let mut value = catalog::clean(text);
    value.truncate(value.floor_char_boundary(1024));
    value
}

fn snapshot(state: &Value, now: u64) -> Result<Value, String> {
    const MAX_MS: u64 = 604_800_000;
    let playing = match state["status"].as_str() {
        Some("playing") => true,
        Some("paused" | "idle" | "buffering") => false,
        _ => return Err(INVALID.into()),
    };
    let item = &state["item"];
    let mut external = json!({"playing":playing,"title":field(&title(item))});
    if let Some(volume) = state["volume"].as_u64().filter(|v| *v <= 100) {
        external["volume"] = volume.into();
    }
    if state["available_actions"]["shuffle"].is_object()
        && let Some(enabled) = state["options"]["shuffle"].as_bool()
    {
        external["shuffle"] = enabled.into();
    }
    if state["available_actions"]["set_repeat"].is_object() {
        let mode = match state["options"]["repeat"].as_str() {
            Some("track") => Some("one"),
            Some("context") => Some("all"),
            Some("off") => Some("off"),
            _ => None,
        };
        if let Some(mode) = mode {
            external["repeat"] = mode.into();
        }
    }
    if let Some(id) = item["uri"].as_str().and_then(|s| s.strip_prefix("spotify:"))
        && matches!(catalog::split(id), Ok(("track", _)))
    {
        external["id"] = id.into();
    }
    let decorations = &item["decorations"];
    let album = &decorations["parent"]["entity"];
    if album["entity_type"] == "album" {
        let name = field(album["decorations"]["identity"]["name"].as_str().unwrap_or_default());
        if !name.is_empty() {
            external["album"] = name.into();
        }
    }
    if let Some(creators) = decorations["creators"].as_array() {
        let names = creators.iter().filter_map(|c| c["entity"]["decorations"]["identity"]["name"].as_str());
        let artist = field(&names.collect::<Vec<_>>().join(", "));
        if !artist.is_empty() {
            external["artist"] = artist.into();
        }
    }
    let duration = decorations["playback"]["duration_ms"].as_u64().filter(|n| (1..=MAX_MS).contains(n));
    if let Some(ms) = duration {
        external["duration_ms"] = ms.into();
    }
    let position = &state["position"];
    if let Some(ms) = position["position_ms"].as_u64().filter(|n| *n <= MAX_MS) {
        // Soloist timestamps the position anchor, not the snapshot itself.
        let elapsed = match (playing, position["timestamp_ms"].as_u64(), position["speed"].as_f64()) {
            (true, Some(time), Some(speed)) if speed > 0.0 => (now.saturating_sub(time) as f64 * speed) as u64,
            _ => 0,
        };
        external["position_ms"] = ms.saturating_add(elapsed).min(duration.unwrap_or(MAX_MS)).into();
    }
    Ok(external)
}

#[test]
fn service_controls_follow_soloist_permissions_and_volume_range() {
    let mut state = json!({"status":"paused","volume":0,"options":{"shuffle":true,"repeat":"context"},
        "available_actions":{"shuffle":{},"set_repeat":{}}});
    for (reported, mode) in [("off", "off"), ("context", "all"), ("track", "one")] {
        state["options"]["repeat"] = reported.into();
        let row = snapshot(&state, 0).unwrap();
        assert_eq!(row["repeat"], mode);
        assert_eq!(row["shuffle"], true);
        assert_eq!(row["volume"], 0);
    }
    state["available_actions"] = json!({});
    state["volume"] = 101.into();
    let row = snapshot(&state, 0).unwrap();
    assert!(row.get("volume").is_none() && row.get("shuffle").is_none() && row.get("repeat").is_none());
    assert!(option_commands(&json!({"command":"volume","volume":101})).is_err());
    assert!(option_commands(&json!({"command":"repeat","repeat":"block"})).is_err());
}

#[test]
fn repeat_disables_the_other_mode_first() {
    for (mode, first, second, enabled) in [
        ("one", "set_repeat_context", "set_repeat_track", true),
        ("all", "set_repeat_track", "set_repeat_context", true),
        ("off", "set_repeat_track", "set_repeat_context", false),
    ] {
        let commands = option_commands(&json!({"command":"repeat","repeat":mode})).unwrap();
        assert_eq!(
            commands,
            [
                json!({"type":"command","command":first,"enabled":false}),
                json!({"type":"command","command":second,"enabled":enabled})
            ]
        );
    }
}

#[test]
fn service_sends_only_supported_option_commands_over_the_existing_socket() {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let settings = json!({"soloist-consent":true,"soloist-port":port});
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let read = |ws: &mut WebSocket<TcpStream>| {
            serde_json::from_str::<Value>(ws.read().unwrap().to_text().unwrap()).unwrap()
        };
        let send = |ws: &mut WebSocket<TcpStream>, data: Value| ws.send(Message::text(data.to_string())).unwrap();
        send(&mut ws, json!({"type":"auth_state","logged_in":true,"is_active":true}));
        for turn in 0..5 {
            if turn != 0 {
                assert_eq!(read(&mut ws), json!({"type":"command","command":"get_state"}));
            }
            send(
                &mut ws,
                json!({"type":"playback_state","status":"paused","is_active":true,"volume":50,
                "options":{"shuffle":false,"repeat":"off"},"available_actions":{"shuffle":{},"set_repeat":{}}}),
            );
            let requests = match turn {
                2 => vec![json!({"type":"command","command":"set_volume","volume":100})],
                3 => vec![json!({"type":"command","command":"set_shuffle","enabled":true})],
                4 => vec![
                    json!({"type":"command","command":"set_repeat_track","enabled":false}),
                    json!({"type":"command","command":"set_repeat_context","enabled":true}),
                ],
                _ => continue,
            };
            for request in requests {
                assert_eq!(read(&mut ws), request);
                send(&mut ws, json!({"type":"command_result","command":request["command"]}));
            }
        }
    });
    let mut service = Service::default();
    for control in [
        Value::Null,
        json!({"command":"acquired"}),
        json!({"command":"volume","volume":100}),
        json!({"command":"shuffle","shuffle":true}),
        json!({"command":"repeat","repeat":"all"}),
    ] {
        let reply = service.step(&settings, &control).unwrap();
        assert_eq!(reply["external"]["volume"], 50);
        assert!(service.receiver.is_none());
    }
    server.join().unwrap();
}

#[test]
fn autostart_requires_the_local_player_and_explicit_consent() {
    let settings = json!({"player":"Soloist","soloist-consent":true,"soloist-start":true,"soloist-port":"auto"});
    assert!(autostart(&settings));
    for (name, value) in [
        ("player", json!("Spotify Connect")),
        ("soloist-consent", json!(false)),
        ("soloist-start", Value::Null),
        ("soloist-port", json!("5678")),
        ("sample", json!(true)),
    ] {
        let mut disabled = settings.clone();
        disabled[name] = value;
        assert!(!autostart(&disabled));
    }
    assert!(executable(Path::new(".")).is_none());
    assert!(executable(Path::new("")).is_none());
}

#[test]
fn soloist_queue_uses_native_ids_and_large_album_art() {
    let item = json!({"uri":"spotify:track:2vAts2sr7wl8NJwd8qmUEo","decorations":{
        "identity":{"name":"Myth"},"playback":{"duration_ms":258653},
        "visual_identity":{"cover":[{"url":"https://i.scdn.co/image/thumb","size":"small"},
            {"url":"https://i.scdn.co/image/full","size":"large"}]},
        "parent":{"entity":{"entity_type":"album","uri":"spotify:album:0AL7olZ75pi55q9p1eHaD8","decorations":{"identity":{"name":"Bloom"}}}}
    }});
    let row = upcoming(&item).unwrap();
    assert_eq!(row["album_id"], "album:0AL7olZ75pi55q9p1eHaD8");
    assert_eq!(row["artwork_url"], "https://i.scdn.co/image/full");
    assert_eq!(row["album"], "Bloom");
}

#[test]
fn external_position_follows_only_the_reported_anchor() {
    let mut state = json!({"status":"playing","item":{"decorations":{"identity":{"name":"界".repeat(500)},
        "playback":{"duration_ms":9000}}},"position":{"position_ms":1000,"timestamp_ms":2000,"speed":1.5}});
    let result = snapshot(&state, 3000).unwrap();
    assert_eq!(result["position_ms"], 2500);
    assert_eq!(result["title"].as_str().unwrap().len(), 1023);
    assert_eq!(snapshot(&state, 10000).unwrap()["position_ms"], 9000);
    state["status"] = "paused".into();
    assert_eq!(snapshot(&state, 3000).unwrap()["position_ms"], 1000);
    assert_eq!(snapshot(&json!({"status":"idle"}), 0).unwrap(), json!({"playing":false,"title":"Spotify item"}));
    assert!(snapshot(&json!({"status":"unknown"}), 0).is_err());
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
