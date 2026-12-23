//! The host runs each manual service in its own synchronous SDK session.
use crate::{catalog, connect};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::time::{Duration, Instant};

struct Device {
    pending: Option<(String, Instant)>,
    snapshot: Value,
    observed: Instant,
    refresh: Instant,
    acquired: bool,
}

thread_local! {
    static SESSION: RefCell<Option<Device>> = const { RefCell::new(None) };
}

fn request(params: Value, command: &str) -> Value {
    json!({"$call":{"method":"account.request","params":params,
        "state":{"device":true,"command":command},"on_error":true}})
}

fn read() -> Value {
    request(json!({"path":"/v1/me/player"}), "read")
}

fn command(control: &Value, name: &str, duration: u64) -> Result<Value, String> {
    let mut params = match name {
        "play_item" | "queue_item" => {
            let id = control["id"].as_str().ok_or("Select a Spotify item.")?;
            let (kind, key) = catalog::split(id)?;
            if control["kind"] != kind || !matches!(kind, "track" | "album" | "playlist") {
                return Err("Select a Spotify track, album or playlist.".into());
            }
            if name == "queue_item" {
                if kind != "track" {
                    return Err("Select one track for the Spotify queue.".into());
                }
                json!({"method":"POST","path":format!("queue?uri=spotify%3Atrack%3A{key}")})
            } else {
                let uri = format!("spotify:{id}");
                let body = if kind == "track" { json!({"uris":[uri]}) } else { json!({"context_uri":uri}) };
                json!({"method":"PUT","path":"play","body":body})
            }
        }
        "seek" => {
            let position = control["position_ms"].as_u64().ok_or("Missing seek position.")?.min(duration - 1);
            json!({"method":"PUT","path":format!("seek?position_ms={position}")})
        }
        "stop" | "pause" => json!({"method":"PUT","path":"pause"}),
        "play" => json!({"method":"PUT","path":"play"}),
        "previous" | "next" => json!({"method":"POST","path":name}),
        _ => return Err("Unsupported Spotify control.".into()),
    };
    params["path"] = format!("/v1/me/player/{}", params["path"].as_str().unwrap()).into();
    let mut effect = request(params, name);
    if name == "play_item" && control["kind"] == "track" {
        effect["$call"]["state"]["expected"] = control["id"].clone();
    }
    Ok(effect)
}

impl Device {
    fn report(&self) -> Value {
        let mut external = self.snapshot.clone();
        if external["playing"] == true {
            let position = external["position_ms"].as_u64().unwrap() + self.observed.elapsed().as_millis() as u64;
            external["position_ms"] = position.min(self.duration()).into();
        }
        // The host wakes at least once per second, even with a longer interval.
        let delay = self.refresh.saturating_duration_since(Instant::now()).as_millis().clamp(100, 1000);
        json!({"next_ms":delay,"external":external})
    }

    fn duration(&self) -> u64 {
        self.snapshot["duration_ms"].as_u64().unwrap()
    }
}

pub fn step(context: &Value) -> Result<Value, String> {
    SESSION.with_borrow_mut(|session| {
        let control = &context["external_control"];
        let name = control["command"].as_str();
        if context["network_allowed"] == false
            || (name == Some("stop") && !session.as_ref().is_some_and(|s| s.acquired))
        {
            *session = None;
            return Ok(json!({}));
        }
        let Some(device) = session else { return Ok(read()) };
        match name {
            Some("acquired") => device.acquired = true,
            Some(cmd) if device.acquired => return command(control, cmd, device.duration()),
            None if Instant::now() >= device.refresh => return Ok(read()),
            _ => {}
        }
        Ok(device.report())
    })
}

fn snapshot(result: &Value) -> Result<Value, String> {
    let missing = "Start a track on a Spotify Connect device first.";
    let data: Value = serde_json::from_str(result["text"].as_str().ok_or(missing)?)
        .map_err(|_| "Invalid Spotify playback response.")?;
    if data["device"]["is_restricted"] == true {
        return Err(connect::problem(403).into());
    }
    let item = &data["item"];
    if item["type"] != "track" {
        return Err(missing.into());
    }
    let id = format!("track:{}", item["id"].as_str().ok_or(missing)?);
    catalog::split(&id)?;
    let title = item["name"].as_str().ok_or(missing)?;
    let artist = item["artists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["name"].as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let album = item["album"]["name"].as_str().unwrap_or_default();
    let duration = item["duration_ms"].as_u64().filter(|n| *n > 0).ok_or(missing)?;
    let position = data["progress_ms"].as_u64().unwrap_or_default().min(duration);
    let playing = data["is_playing"].as_bool().ok_or(missing)?;
    Ok(json!({"id":id,"title":title,"artist":artist,"album":album,
        "position_ms":position,"duration_ms":duration,"playing":playing}))
}

pub fn resume(state: &Value, result: &Value, error: &Value) -> Result<Value, String> {
    if error["code"] == "sign_in_required" || result["status"] == 401 {
        return Err("Run :plugin honeyamp.spotify login, then start Spotify Connect again.".into());
    }
    if !error.is_null() {
        return Err("Spotify connection failed. Check playback before retrying.".into());
    }
    let code = result["status"].as_u64().and_then(|v| u16::try_from(v).ok()).ok_or("Missing Spotify status.")?;
    // Terminate on rate limits. An automatic retry could repeat a queue or skip command.
    if !(200..300).contains(&code) {
        return Err(connect::problem(code).into());
    }
    SESSION.with_borrow_mut(|session| {
        let now = Instant::now();
        let cmd = state["command"].as_str().ok_or("Missing Spotify command.")?;
        if cmd == "stop" {
            *session = None;
            return Ok(json!({}));
        }
        if cmd == "read" {
            let acquired = session.as_ref().is_some_and(|d| d.acquired);
            let snapshot = snapshot(result)?;
            let pending = session
                .as_mut()
                .and_then(|d| d.pending.take())
                .filter(|(id, _)| snapshot["id"] != *id || snapshot["playing"] != true);
            if pending.as_ref().is_some_and(|(_, until)| now >= *until) {
                return Err(
                    "Spotify did not confirm playback. Check your Connect device or choose Soloist in Settings.".into(),
                );
            }
            let delay = if pending.is_some() { 2 } else { 5 };
            let device = session.insert(Device {
                pending,
                snapshot,
                observed: now,
                refresh: now + Duration::from_secs(delay),
                acquired,
            });
            return Ok(device.report());
        }
        let device = session.as_mut().ok_or("Missing Spotify playback state.")?;
        device.snapshot = device.report()["external"].take();
        device.observed = now;
        if cmd != "queue_item" {
            device.pending = state["expected"].as_str().map(|id| (id.to_owned(), now + Duration::from_secs(6)));
        }
        match cmd {
            "pause" => device.snapshot["playing"] = false.into(),
            "play" => device.snapshot["playing"] = true.into(),
            _ => {}
        }
        // Spotify applies commands asynchronously.
        device.refresh = now + Duration::from_millis(500);
        Ok(device.report())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789012345678901";

    fn control(cmd: &str) -> Value {
        json!({"external_control":{"command":cmd}})
    }

    #[test]
    fn grant_precedes_control_and_ticks_reuse_the_snapshot() {
        let read = step(&control("play")).unwrap();
        assert_eq!(read["$call"]["params"], json!({"path":"/v1/me/player"}));
        let data = json!({"is_playing":false,"progress_ms":320,"item":{"id":KEY,"type":"track",
            "name":"Song","duration_ms":5000,"album":{"name":"Album"},"artists":[{"name":"Artist"}]}});
        let result = json!({"status":200,"text":data.to_string()});
        let first = resume(&read["$call"]["state"], &result, &Value::Null).unwrap();
        assert_eq!(
            first["external"],
            json!({"id":format!("track:{KEY}"),"title":"Song","artist":"Artist",
            "album":"Album","position_ms":320,"duration_ms":5000,"playing":false})
        );
        assert_eq!(step(&control("play")).unwrap(), first);
        assert_eq!(step(&control("acquired")).unwrap(), first);
        assert_eq!(step(&json!({})).unwrap(), first);
        let play = step(&control("play")).unwrap();
        assert_eq!(play["$call"]["params"]["path"], "/v1/me/player/play");
        let ok = json!({"status":204});
        assert_eq!(resume(&play["$call"]["state"], &ok, &Value::Null).unwrap()["external"]["playing"], true);
        let stop = step(&control("stop")).unwrap();
        assert_eq!(stop["$call"]["params"]["path"], "/v1/me/player/pause");
        assert_eq!(resume(&stop["$call"]["state"], &ok, &Value::Null).unwrap(), json!({}));
    }

    #[test]
    fn validates_item_and_seek_before_sending() {
        for kind in ["track", "album", "playlist"] {
            let item = json!({"id":format!("{kind}:{KEY}"),"kind":kind});
            let play = command(&item, "play_item", 5000).unwrap();
            let uri = format!("spotify:{kind}:{KEY}");
            let body = if kind == "track" { json!({"uris":[uri]}) } else { json!({"context_uri":uri}) };
            assert_eq!(play["$call"]["params"]["body"], body);
            assert_eq!(command(&item, "queue_item", 5000).is_ok(), kind == "track");
        }
        let seek = command(&json!({"position_ms":5000}), "seek", 5000).unwrap();
        assert_eq!(seek["$call"]["params"]["path"], "/v1/me/player/seek?position_ms=4999");
        assert!(command(&json!({"id":"track:x&extra","kind":"track"}), "queue_item", 5000).is_err());
    }

    #[test]
    fn offline_and_throttled_sessions_end_without_retrying() {
        assert_eq!(step(&json!({"network_allowed":false})).unwrap(), json!({}));
        let state = json!({"device":true,"command":"read"});
        for code in [204, 429] {
            assert!(resume(&state, &json!({"status":code}), &Value::Null).is_err());
        }
    }
}
