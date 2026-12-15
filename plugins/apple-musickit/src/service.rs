use super::{Reply, Value, json};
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

pub struct Session<T> {
    player: T,
    ids: Vec<String>,
    snapshot: Option<Value>,
    acquired: bool,
    sent: Option<Instant>,
    pending: VecDeque<Value>,
}

impl<T: Player> Session<T> {
    pub fn new(mut player: T, ids: Vec<String>) -> Result<Self, String> {
        player.send(json!({"command":"prepare","ids":ids}))?;
        Ok(Self { player, ids, snapshot: None, acquired: false, sent: Some(Instant::now()), pending: VecDeque::new() })
    }

    pub fn step(&mut self, control: &Value) -> Reply {
        if control["command"] == "stop" {
            return Ok(json!({}));
        }
        if let Some(reply) = self.player.receive()? {
            if self.sent.take().is_none() {
                return Err("Unexpected MusicKit update.".into());
            }
            if let Some(code) = reply["error"].as_str() {
                if code == "catalog"
                    && let Some(index) = self.ids.iter().position(|id| reply["id"] == *id)
                {
                    return Err(format!(
                        "Song {} in the queue at session start is unavailable. Check the Mac queue and try again.",
                        index + 1
                    ));
                }
                return Err(failure(code));
            }
            if reply["ended"] == true {
                return Ok(json!({}));
            }
            let s: Snapshot = serde_json::from_value(reply).map_err(|_| "Invalid MusicKit response.")?;
            let title = label(&s.title);
            if (!self.acquired && s.playing)
                || !self.ids.contains(&s.id)
                || title.is_empty()
                || s.duration_ms == Some(0)
                || s.duration_ms.unwrap_or(s.position_ms) > 604_800_000
            {
                return Err("Invalid MusicKit track or time.".into());
            }
            self.snapshot = Some(json!({"id":s.id,"playing":s.playing,"title":title,"artist":label(&s.artist),
                "album":label(&s.album),"duration_ms":s.duration_ms,"position_ms":s.position_ms.min(s.duration_ms.unwrap_or(u64::MAX))}));
        }
        let limit = if self.snapshot.is_none() { 120 } else { 20 };
        if self.sent.is_some_and(|t| t.elapsed() >= Duration::from_secs(limit)) {
            return Err("MusicKit did not respond. Start a new session.".into());
        }
        let Some(snapshot) = &self.snapshot else {
            return Ok(
                json!({"next_ms":100,"progress":{"done":0,"total":1,"message":"Waiting for MusicKit access and songs…"}}),
            );
        };
        match control["command"].as_str() {
            None if control.is_null() => (),
            Some("acquired") if !self.acquired => {
                self.acquired = true;
                self.pending.push_back(json!({"command":"acquired"}));
            }
            Some(cmd @ ("play" | "pause" | "previous" | "next")) if self.acquired => {
                self.pending.push_back(json!({"command":cmd}))
            }
            Some("seek") if self.acquired => {
                let ms = control["position_ms"].as_u64().ok_or("Missing seek position.")?;
                let duration = snapshot["duration_ms"].as_u64().ok_or("Unknown song length.")?;
                self.pending.push_back(json!({"command":"seek","position_ms":ms.min(duration)}));
            }
            _ => return Err("Unexpected Apple Music control.".into()),
        }
        if self.pending.len() > 16 {
            return Err("Too many pending Apple Music controls.".into());
        }
        if self.acquired && self.sent.is_none() {
            let cmd = self.pending.pop_front().unwrap_or_else(|| json!({"command":"status"}));
            self.player.send(cmd)?;
            self.sent = Some(Instant::now());
        }
        Ok(json!({"next_ms":100,"external":snapshot,
            "progress":{"done":self.ids.len(),"message":"Songs in this Apple Music session"}}))
    }
}
