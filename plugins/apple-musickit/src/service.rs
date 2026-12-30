use super::{Reply, Value, catalog, catalog::Item, json, read, song_id};
use serde::Deserialize;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub trait Player {
    fn send(&mut self, command: Value) -> Result<(), String>;
    fn receive(&mut self) -> Result<Option<Value>, String>;
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    id: String,
    title: String,
    artist: String,
    album: String,
    playing: bool,
    position_ms: u64,
    duration_ms: Option<u64>,
}

fn label(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).take(240).collect::<String>().trim().to_owned()
}

fn failure(code: &str) -> String {
    match code {
        "authorization" => "Allow HoneyampMusic in System Settings under Privacy & Security, Media & Apple Music.",
        "subscription" => "Check that your Mac is signed in to Apple Music with an active subscription.",
        "catalog" => "A queued song is unavailable. Check your catalog country and Mac queue.",
        "setup" => "Check your network and the signed app's MusicKit registration.",
        _ => "MusicKit could not play the queue. Check Apple Music on this Mac.",
    }
    .into()
}

enum Pending {
    Control(Value),
    Load(Vec<Item>),
    Append(Item),
}

pub struct Session<T> {
    player: T,
    ids: Vec<Item>,
    snapshot: Option<Value>,
    acquired: bool,
    loading: bool,
    sent: Option<Instant>,
    pending: VecDeque<Pending>,
}

impl<T: Player> Session<T> {
    pub fn new(mut player: T) -> Result<Self, String> {
        // The host sends its selection only after it has granted control.
        player.send(json!({"command":"prepare"}))?;
        Ok(Self {
            player,
            ids: Vec::new(),
            snapshot: None,
            acquired: false,
            loading: false,
            sent: Some(Instant::now()),
            pending: VecDeque::new(),
        })
    }

    fn update(&mut self, reply: Value) -> Result<bool, String> {
        if self.sent.take().is_none() {
            return Err("Unexpected MusicKit update. Restart the session.".into());
        }
        if let Some(code) = reply["error"].as_str() {
            if code == "catalog"
                && let Some(raw) = reply["id"].as_str().and_then(|id| catalog::number(id).ok())
                && let Some(index) = self.ids.iter().position(|song| song.id == raw)
            {
                return Err(format!("Song {} in the selection is unavailable. Check your catalog country.", index + 1));
            }
            return Err(failure(code));
        }
        if reply["ended"] == true {
            return Ok(false);
        }
        if reply == json!({"idle":true}) && self.ids.is_empty() {
            self.snapshot = Some(json!({"title":"Apple Music for Mac","playing":false}));
            return Ok(true);
        }
        let s: Snapshot =
            serde_json::from_value(reply).map_err(|_| "Invalid MusicKit response. Restart the session.")?;
        let raw = catalog::number(&s.id)?;
        let song = self.ids.iter().find(|song| song.id == raw).ok_or("Unexpected MusicKit song.")?;
        let title = label(&s.title);
        if !self.acquired
            || (self.loading && (s.playing || Some(song) != self.ids.first()))
            || title.is_empty()
            || s.duration_ms == Some(0)
            || s.duration_ms.unwrap_or(s.position_ms) > 604_800_000
        {
            return Err("Invalid MusicKit track or time.".into());
        }
        self.loading = false;
        self.snapshot = Some(json!({"id":song.key(),"playing":s.playing,"title":title,"artist":label(&s.artist),
            "album":label(&s.album),"duration_ms":s.duration_ms,"position_ms":s.position_ms.min(s.duration_ms.unwrap_or(u64::MAX))}));
        Ok(true)
    }

    fn select(&mut self, ids: Vec<Item>) -> Result<(), String> {
        if ids.is_empty() || ids.len() > 100 {
            return Err("Select between 1 and 100 songs for MusicKit.".into());
        }
        // MusicKit reports numeric IDs in the listener's subscription storefront.
        if ids.iter().enumerate().any(|(i, song)| ids[..i].iter().any(|s| s.id == song.id)) {
            return Err("Select each song only once, even across catalog countries.".into());
        }
        self.pending.clear();
        self.pending.push_back(Pending::Load(ids));
        // A later selection or Stop can still cancel playback while the helper loads songs.
        self.pending.push_back(Pending::Control(json!({"command":"play"})));
        Ok(())
    }

    pub fn resume(&mut self, state: &Value, result: &Value, error: &Value) -> Reply {
        if !self.acquired || error.is_object() {
            return Err("Could not load the selection. Check network access and try again.".into());
        }
        let ids = if state["op"] == "play_queue" {
            let rows = result["value"]
                .as_array()
                .filter(|v| !v.is_empty() && v.len() <= 25)
                .ok_or("Add a song to the Mac queue or select a track in the catalog.")?;
            rows.iter().map(song_id).collect::<Result<Vec<_>, _>>()?
        } else {
            catalog::rows(state, result)?
                .iter()
                .filter(|row| row["kind"] == "track")
                .map(song_id)
                .collect::<Result<Vec<_>, _>>()?
        };
        self.select(ids)?;
        // Check network_allowed again before the next request to MusicKit.
        Ok(json!({"next_ms":16,"external":self.snapshot}))
    }

    fn dispatch(&mut self) -> Result<Option<&'static str>, String> {
        let command = match self.pending.pop_front() {
            Some(Pending::Control(command)) => command,
            Some(Pending::Load(ids)) => {
                self.loading = true;
                self.ids = ids;
                let ids = self.ids.iter().map(|song| song.id.to_string()).collect::<Vec<_>>();
                json!({"command":"load","ids":ids})
            }
            Some(Pending::Append(song)) => {
                if self.ids.len() >= 100 || self.ids.iter().any(|s| s.id == song.id) {
                    return Ok(Some("The MusicKit queue holds up to 100 distinct songs."));
                }
                self.loading = self.ids.is_empty();
                let id = song.id.to_string();
                self.ids.push(song);
                json!({"command":"append","ids":[id]})
            }
            None => json!({"command":"status"}),
        };
        self.player.send(command)?;
        self.sent = Some(Instant::now());
        Ok(None)
    }

    pub fn step(&mut self, context: &Value) -> Reply {
        let control = &context["external_control"];
        if control["command"] == "stop" {
            return Ok(json!({}));
        }
        if context["network_allowed"] != true {
            return Ok(json!({"message":"Apple Music stopped because network access is off."}));
        }
        if let Some(reply) = self.player.receive()?
            && !self.update(reply)?
        {
            return Ok(json!({}));
        }
        let limit = if self.snapshot.is_none() { 120 } else { 20 };
        if self.sent.is_some_and(|t| t.elapsed() >= Duration::from_secs(limit)) {
            return Err("MusicKit did not respond. Start a new session.".into());
        }
        if self.snapshot.is_none() {
            return Ok(json!({"next_ms":100,"progress":{"done":0,"total":1,"message":"Waiting for MusicKit access…"}}));
        }
        match control["command"].as_str() {
            None if control.is_null() => (),
            Some("acquired") if !self.acquired => {
                self.acquired = true;
                self.pending.push_back(Pending::Control(json!({"command":"acquired"})));
            }
            Some("play_item") if self.acquired && control["kind"] == "album" => {
                let mut call = catalog::detail(&json!({"id":control["id"]}))?;
                let state = &mut call["$call"]["state"];
                if state["kind"] != "album" {
                    return Err("Select an Apple Music album.".into());
                }
                state["op"] = json!("play_album");
                return Ok(call);
            }
            Some("play_item") if self.acquired => {
                let mut ids = vec![song_id(control)?];
                if let Some(following) = control.get("following") {
                    for id in following.as_array().filter(|ids| ids.len() < 100).ok_or("Invalid song selection.")? {
                        ids.push(song_id(&json!({"kind":"track","id":id}))?);
                    }
                }
                self.select(ids)?;
            }
            Some("queue_item") if self.acquired => self.pending.push_back(Pending::Append(song_id(control)?)),
            Some("play") if self.acquired && self.ids.is_empty() && self.pending.is_empty() => {
                return read(json!({"op":"play_queue"}));
            }
            Some(cmd @ ("play" | "pause" | "previous" | "next")) if self.acquired => {
                if cmd == "pause" {
                    self.pending.retain(|p| !matches!(p, Pending::Control(v) if v["command"] == "play"));
                }
                self.pending.push_back(Pending::Control(json!({"command":cmd})))
            }
            Some("seek") if self.acquired => {
                let ms = control["position_ms"].as_u64().ok_or("Missing seek position.")?;
                let duration =
                    self.snapshot.as_ref().and_then(|s| s["duration_ms"].as_u64()).ok_or("Unknown song length.")?;
                self.pending.push_back(Pending::Control(json!({"command":"seek","position_ms":ms.min(duration)})));
            }
            _ => return Err("Unexpected Apple Music control.".into()),
        }
        if self.pending.len() > 16 {
            return Err("Too many pending Apple Music controls.".into());
        }
        let mut reply = json!({"next_ms":100,"external":self.snapshot,
            "progress":{"done":self.ids.len(),"message":"Songs in this Apple Music session"}});
        if self.acquired
            && self.sent.is_none()
            && let Some(message) = self.dispatch()?
        {
            reply["progress"] = json!({"message":message});
        }
        Ok(reply)
    }
}
