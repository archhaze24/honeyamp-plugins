//! The host runs each manual service in its own synchronous SDK session.
use crate::{catalog, connect};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::time::{Duration, Instant};

struct Device {
    target: Option<String>,
    launched: bool,
    pending: Option<(String, Instant)>,
    snapshot: Value,
    observed: Instant,
    refresh: Instant,
    acquired: bool,
    external_artwork: bool,
    queue_dirty: bool,
}

thread_local! {
    static SESSION: RefCell<Option<Device>> = const { RefCell::new(None) };
}

fn request(params: Value, command: &str) -> Value {
    json!({"$call":{"method":"account.request","params":params,
        "state":{"device":true,"command":command},"on_error":true}})
}

fn read(external_artwork: bool) -> Value {
    let mut effect = request(json!({"path":"/v1/me/player"}), "read");
    effect["$call"]["state"]["external_artwork"] = external_artwork.into();
    effect
}

const MISSING: &str = "Start librespot and check its device name in Spotify settings.";

pub fn discover(context: &Value) -> Result<Value, String> {
    if context["network_allowed"] == false {
        return Err("Enable network access to find librespot.".into());
    }
    Ok(json!({"$call":{"method":"settings.get","params":{},"state":{
        "device":true,"command":"settings","external_artwork":context["external_artwork"]==true}}}))
}

fn receiver(data: &Value, name: &str) -> Result<(String, bool), String> {
    let mut found = data["devices"].as_array().ok_or(MISSING)?.iter().filter(|d| d["name"] == name);
    let device = found.next().ok_or(MISSING)?;
    if found.next().is_some() {
        return Err("Several Spotify devices have that name. Give librespot a unique name.".into());
    }
    if device["is_restricted"] != false {
        return Err("Spotify does not allow control of this receiver.".into());
    }
    let id = device["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 256).ok_or(MISSING)?;
    Ok((id.to_owned(), device["is_active"] == true))
}

pub fn named_step(context: &Value) -> Result<Value, String> {
    if !SESSION.with_borrow(|s| s.as_ref().is_some_and(|d| d.target.is_some())) {
        return Err(MISSING.into());
    }
    step(context)
}

pub(super) fn playback_body(control: &Value) -> Result<Value, String> {
    let id = control["id"].as_str().ok_or("Select a Spotify item.")?;
    let (kind, _) = catalog::split(id)?;
    if control["kind"] != kind || !matches!(kind, "track" | "album" | "playlist") {
        return Err("Select a Spotify track, album or playlist.".into());
    }
    let uri = format!("spotify:{id}");
    let body = if kind != "track" {
        json!({"context_uri":uri})
    } else if let Some(context) = control["event_context"].as_str() {
        let invalid = "Select a Spotify track, album or playlist.";
        let mut parts = context.split('_');
        let group = parts.next().filter(|v| matches!(*v, "playlist" | "album")).ok_or(invalid)?;
        let key = parts.next().filter(|key| catalog::valid_key(key)).ok_or(invalid)?;
        let position = parts.next().and_then(|s| s.parse::<u32>().ok()).ok_or(invalid)?;
        if parts.next().is_some() {
            return Err(invalid.into());
        }
        json!({"context_uri":format!("spotify:{group}:{key}"),"offset":{"position":position}})
    } else {
        let mut uris = vec![uri];
        if let Some(rows) = control["following"].as_array() {
            for row in rows.iter().take(99) {
                let id = row.as_str().ok_or("Invalid Spotify track.")?;
                if catalog::split(id)?.0 != "track" {
                    return Err("Invalid Spotify track.".into());
                }
                uris.push(format!("spotify:{id}"));
            }
        }
        json!({"uris":uris})
    };
    Ok(body)
}

fn command(control: &Value, name: &str, duration: u64) -> Result<Value, String> {
    let mut params = match name {
        "play_item" => json!({"method":"PUT","path":"play","body":playback_body(control)?}),
        "queue_item" => {
            let (kind, key) = catalog::split(control["id"].as_str().ok_or("Select a Spotify item.")?)?;
            if kind != "track" || control["kind"] != kind {
                return Err("Select one track for the Spotify queue.".into());
            }
            json!({"method":"POST","path":format!("queue?uri=spotify%3Atrack%3A{key}")})
        }
        "seek" => {
            let position = control["position_ms"].as_u64().ok_or("Missing seek position.")?.min(duration - 1);
            json!({"method":"PUT","path":format!("seek?position_ms={position}")})
        }
        "shuffle" | "repeat" | "volume" => {
            let param = match name {
                "shuffle" => format!("state={}", control["shuffle"].as_bool().ok_or(MISSING)?),
                "volume" => {
                    format!("volume_percent={}", control["volume"].as_u64().filter(|v| *v <= 100).ok_or(MISSING)?)
                }
                _ => match control["repeat"].as_str() {
                    Some("off") => "state=off",
                    Some("all") => "state=context",
                    Some("one") => "state=track",
                    _ => return Err(MISSING.into()),
                }
                .into(),
            };
            json!({"method":"PUT","path":format!("{name}?{param}")})
        }
        "stop" | "pause" => json!({"method":"PUT","path":"pause"}),
        "play" => json!({"method":"PUT","path":"play"}),
        "previous" | "next" => json!({"method":"POST","path":name}),
        _ => return Err("Unsupported Spotify control.".into()),
    };
    params["path"] = format!("/v1/me/player/{}", params["path"].as_str().unwrap()).into();
    let mut effect = request(params, name);
    if matches!(name, "shuffle" | "volume" | "repeat") {
        effect["$call"]["state"]["value"] = control[name].clone();
    }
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
        self.snapshot["duration_ms"].as_u64().unwrap_or(1)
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
        let Some(device) = session else { return Ok(read(context["external_artwork"] == true)) };
        match name {
            Some("acquired") => device.acquired = true,
            Some(cmd) if device.acquired => {
                if !device.launched && cmd != "play_item" {
                    if cmd == "stop" {
                        *session = None;
                        return Ok(json!({}));
                    }
                    return Err("Select a Spotify track to start librespot.".into());
                }
                let mut effect = command(control, cmd, device.duration())?;
                if let Some(target) = &device.target {
                    let path = &mut effect["$call"]["params"]["path"];
                    let base = path.as_str().ok_or(MISSING)?;
                    let sep = if base.contains('?') { "&" } else { "?" };
                    let query =
                        form_urlencoded::Serializer::new(String::new()).append_pair("device_id", target).finish();
                    *path = format!("{base}{sep}{query}").into();
                }
                return Ok(effect);
            }
            None if Instant::now() >= device.refresh => return Ok(read(device.external_artwork)),
            _ => {}
        }
        Ok(device.report())
    })
}

fn track(item: &Value) -> Option<Value> {
    if item["type"] != "track" || item["is_local"] == true {
        return None;
    }
    let id = format!("track:{}", item["id"].as_str().filter(|s| catalog::valid_key(s))?);
    let title = item["name"].as_str().filter(|s| !s.trim().is_empty())?;
    let artist = item["artists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["name"].as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let album = item["album"]["name"].as_str().unwrap_or_default();
    let duration = item["duration_ms"].as_u64().filter(|n| *n > 0)?;
    Some(json!({"id":id,"title":title,"artist":artist,"album":album,"duration_ms":duration}))
}

fn release(item: &Value, row: &mut Value) {
    if let Some(album) = item["album"]["id"].as_str().filter(|s| catalog::valid_key(s)) {
        row["album_id"] = format!("album:{album}").into();
    }
    if let Some(year) =
        item["album"]["release_date"].as_str().and_then(|d| d.get(..4)).and_then(|v| v.parse::<u16>().ok())
    {
        row["year"] = year.into();
    }
    for (field, key) in [("disc_number", "disc"), ("track_number", "number")] {
        if let Some(n) = item[field].as_u64().filter(|n| (1..=65535).contains(n)) {
            row[key] = n.into();
        }
    }
}

fn upcoming(result: &Value, current: &Value) -> Option<Value> {
    if result["status"] != 200 {
        return None;
    }
    let data: Value = serde_json::from_str(result["text"].as_str()?).ok()?;
    // Spotify reports the current item separately. The queue can contain intentional repeats.
    if let Some(id) = data["currently_playing"]["id"].as_str()
        && current["id"] != format!("track:{id}")
    {
        return None;
    }
    Some(Value::Array(
        data["queue"]
            .as_array()?
            .iter()
            .filter_map(|item| {
                let mut row = track(item)?;
                release(item, &mut row);
                if let Some(url) = catalog::artwork(&item["album"]) {
                    row["artwork_url"] = url.into();
                }
                Some(row)
            })
            .take(20)
            .collect(),
    ))
}

fn snapshot(result: &Value, external_artwork: bool) -> Result<Value, String> {
    let missing = "Play and pause a track in Spotify, then try again in honeyamp.";
    if result["status"] == 204 {
        return Err(missing.into());
    }
    let data: Value = serde_json::from_str(result["text"].as_str().ok_or(missing)?)
        .map_err(|_| "Invalid Spotify playback response.")?;
    if data["device"]["is_restricted"] == true {
        return Err(connect::problem(403).into());
    }
    let item = &data["item"];
    let mut snapshot = track(item).ok_or(missing)?;
    let duration = snapshot["duration_ms"].as_u64().unwrap();
    snapshot["position_ms"] = data["progress_ms"].as_u64().unwrap_or_default().min(duration).into();
    snapshot["playing"] = data["is_playing"].as_bool().ok_or(missing)?.into();
    let blocked = &data["actions"]["disallows"];
    if data["device"]["supports_volume"] != false
        && let Some(volume) = data["device"]["volume_percent"].as_u64().filter(|v| *v <= 100)
    {
        snapshot["volume"] = volume.into();
    }
    if blocked["toggling_shuffle"] != true && data["shuffle_state"].is_boolean() {
        snapshot["shuffle"] = data["shuffle_state"].clone();
    }
    if blocked["toggling_repeat_context"] != true && blocked["toggling_repeat_track"] != true {
        match data["repeat_state"].as_str() {
            Some("off") => snapshot["repeat"] = "off".into(),
            Some("context") => snapshot["repeat"] = "all".into(),
            Some("track") => snapshot["repeat"] = "one".into(),
            _ => {}
        }
    }
    if external_artwork {
        if let Some(url) = catalog::large_artwork(&item["album"]) {
            snapshot["artwork_url"] = url.into();
        }
        release(item, &mut snapshot);
        if let Some(artist) = item["artists"][0]["id"].as_str().filter(|s| catalog::valid_key(s)) {
            snapshot["artist_id"] = format!("artist:{artist}").into();
        }
    }
    Ok(snapshot)
}

pub fn resume(state: &Value, result: &Value, error: &Value) -> Result<Value, String> {
    if state["command"] == "settings" {
        let name = result["librespot-name"].as_str().unwrap_or("librespot").trim();
        if name.is_empty() || result["sample"] == true {
            return Err(MISSING.into());
        }
        let mut effect = request(json!({"path":"/v1/me/player/devices"}), "devices");
        effect["$call"]["state"]["name"] = name.into();
        effect["$call"]["state"]["external_artwork"] = state["external_artwork"].clone();
        return Ok(effect);
    }
    if state["command"] == "read_queue" {
        return SESSION.with_borrow_mut(|session| {
            let device = session.as_mut().ok_or("Missing Spotify playback state.")?;
            if error.is_null()
                && let Some(queue) = upcoming(result, &device.snapshot)
            {
                device.snapshot["upcoming"] = queue;
            }
            Ok(device.report())
        });
    }
    if error["code"] == "sign_in_required" || result["status"] == 401 {
        return Err("Run :spotify login, then start Spotify Connect again.".into());
    }
    if !error.is_null() {
        return Err("Spotify connection failed. Check playback before retrying.".into());
    }
    let code = result["status"].as_u64().and_then(|v| u16::try_from(v).ok()).ok_or("Missing Spotify status.")?;
    // Terminate on rate limits. An automatic retry could repeat a queue or skip command.
    if matches!(code, 403 | 404) && SESSION.with_borrow(|slot| slot.as_ref().is_some_and(|d| d.target.is_some())) {
        return Err(
            "Spotify declined this command on librespot. Check playback on the receiver or select another device."
                .into(),
        );
    }
    if !(200..300).contains(&code) {
        return Err(connect::problem(code).into());
    }
    SESSION.with_borrow_mut(|session| {
        let now = Instant::now();
        let cmd = state["command"].as_str().ok_or("Missing Spotify command.")?;
        if cmd == "devices" {
            let data = serde_json::from_str(result["text"].as_str().ok_or(MISSING)?).map_err(|_| MISSING)?;
            let name = state["name"].as_str().ok_or(MISSING)?;
            let (target, active) = receiver(&data, name)?;
            let device = session.insert(Device {
                target: Some(target),
                launched: false,
                pending: None,
                snapshot: json!({"title":name, "playing":false, "position_ms":0}),
                observed: now,
                refresh: now + Duration::from_secs(10),
                acquired: false,
                external_artwork: state["external_artwork"] == true,
                queue_dirty: true,
            });
            return Ok(if active { read(device.external_artwork) } else { device.report() });
        }
        if cmd == "stop" {
            *session = None;
            return Ok(json!({}));
        }
        if cmd == "read" {
            // A receiver can be active without a current track. Let the user start a selection.
            if code == 204 && let Some(device) = session.as_ref().filter(|d| !d.launched && !d.acquired) {
                return Ok(device.report());
            }
            let target = session.as_ref().and_then(|d| d.target.clone());
            if let Some(id) = &target {
                let data: Value = serde_json::from_str(result["text"].as_str().unwrap_or_default()).unwrap_or_default();
                if data["device"]["id"] != *id {
                    return Err("Spotify is not playing on the selected librespot receiver. Check the device or choose Soloist.".into());
                }
            }
            let acquired = session.as_ref().is_some_and(|d| d.acquired);
            let external_artwork = state["external_artwork"] == true;
            let mut snapshot = snapshot(result, external_artwork)?;
            let pending = session
                .as_mut()
                .and_then(|d| d.pending.take())
                .filter(|(id, _)| snapshot["id"] != *id || snapshot["playing"] != true);
            if pending.as_ref().is_some_and(|(_, until)| now >= *until) {
                return Err(
                    "Spotify did not confirm playback. Check your Connect device or choose Soloist in Settings.".into(),
                );
            }
            let delay = if pending.is_some() { Duration::from_millis(450) } else { Duration::from_secs(5) };
            let refresh_queue = external_artwork
                && session.as_ref().is_none_or(|d| d.queue_dirty || d.snapshot["id"] != snapshot["id"]);
            if !refresh_queue && let Some(queue) = session.as_mut().and_then(|d| d.snapshot.get_mut("upcoming")) {
                snapshot["upcoming"] = queue.take();
            }
            let device = session.insert(Device {
                pending,
                target, launched:true,
                snapshot,
                observed: now,
                refresh: now + delay,
                acquired,
                external_artwork,
                queue_dirty: false,
            });
            if refresh_queue {
                return Ok(request(json!({"path":"/v1/me/player/queue"}), "read_queue"));
            }
            return Ok(device.report());
        }
        let device = session.as_mut().ok_or("Missing Spotify playback state.")?;
        device.snapshot = device.report()["external"].take();
        device.launched = true;
        device.observed = now;
        if matches!(cmd, "queue_item" | "shuffle" | "repeat") {
            device.queue_dirty = true;
        } else if matches!(cmd, "play_item" | "previous" | "next" | "pause") {
            device.pending = state["expected"].as_str().map(|id| (id.to_owned(), now + Duration::from_secs(6)));
        }
        match cmd {
            "volume" | "repeat" | "shuffle" => device.snapshot[cmd] = state["value"].clone(),
            "pause" => device.snapshot["playing"] = false.into(),
            "play" => device.snapshot["playing"] = true.into(),
            _ => {}
        }
        // Spotify applies commands asynchronously.
        device.refresh = now + Duration::from_millis(if matches!(cmd, "play_item" | "previous" | "next") { 150 } else { 500 });
        Ok(device.report())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789012345678901";

    #[test]
    fn soloist_and_connect_share_the_album_offset_and_following_list() {
        let track = format!("track:{KEY}");
        let mut item = json!({"kind":"track","id":track,"event_context":format!("album_{KEY}_2")});
        assert_eq!(
            playback_body(&item).unwrap(),
            json!({"context_uri":format!("spotify:album:{KEY}"),"offset":{"position":2}})
        );
        item["event_context"] = Value::Null;
        item["following"] = json!([track]);
        let uri = format!("spotify:{track}");
        assert_eq!(playback_body(&item).unwrap(), json!({"uris":[uri,uri]}));
    }

    #[test]
    fn named_receiver_never_redirects_controls_to_the_active_device() {
        let mut data = json!({"devices":[{"name":"Other","id":"active","is_restricted":false,"is_active":true},
            {"name":"Desk","id":"one&two","is_restricted":false,"is_active":false}]});
        assert!(receiver(&data, "missing").is_err());
        let state = json!({"command":"devices","name":"Desk"});
        let idle = resume(&state, &json!({"status":200,"text":data.to_string()}), &Value::Null).unwrap();
        assert_eq!(idle["external"]["title"], "Desk");
        named_step(&json!({"external_control":{"command":"acquired"}})).unwrap();
        let effect =
            named_step(&json!({"external_control":{"command":"play_item","kind":"album","id":format!("album:{KEY}")}}))
                .unwrap();
        assert_eq!(effect["$call"]["params"]["path"], "/v1/me/player/play?device_id=one%26two");
        resume(&effect["$call"]["state"], &json!({"status":204}), &Value::Null).unwrap();
        let effect = named_step(&json!({"external_control":{"command":"stop"}})).unwrap();
        assert_eq!(effect["$call"]["params"]["path"], "/v1/me/player/pause?device_id=one%26two");
        resume(&effect["$call"]["state"], &json!({"status":204}), &Value::Null).unwrap();
        data["devices"][0]["name"] = "Desk".into();
        assert!(receiver(&data, "Desk").is_err());
        data["devices"][0]["name"] = "Elsewhere".into();
        data["devices"][1]["is_restricted"] = true.into();
        assert!(receiver(&data, "Desk").is_err());
    }

    fn control(cmd: &str) -> Value {
        json!({"external_control":{"command":cmd}})
    }

    fn active_receiver() -> Value {
        let state = json!({"command":"devices","name":"Desk","external_artwork":true});
        let data = json!({"devices":[{"name":"Desk","id":"desk","is_restricted":false,"is_active":true}]});
        let effect = resume(&state, &json!({"status":200,"text":data.to_string()}), &Value::Null).unwrap();
        assert_eq!(effect["$call"]["params"], json!({"path":"/v1/me/player"}));
        effect["$call"]["state"].clone()
    }

    #[test]
    fn active_receiver_reports_the_track_before_the_first_control() {
        let read = active_receiver();
        let item = json!({"id":KEY,"type":"track","name":"Song","duration_ms":5000});
        let data = json!({"device":{"id":"desk"},"is_playing":true,"progress_ms":320,"item":item});
        let queue = resume(&read, &json!({"status":200,"text":data.to_string()}), &Value::Null).unwrap();
        assert_eq!(queue["$call"]["params"]["path"], "/v1/me/player/queue");
        let rows = json!({"currently_playing":item,"queue":[item]});
        let result = json!({"status":200,"text":rows.to_string()});
        let report = resume(&queue["$call"]["state"], &result, &Value::Null).unwrap();
        assert_eq!(report["external"]["title"], "Song");
        assert_eq!(report["external"]["playing"], true);
        assert_eq!(report["external"]["upcoming"][0]["id"], format!("track:{KEY}"));
        assert!(named_step(&control("pause")).unwrap().get("$call").is_none());
        named_step(&control("acquired")).unwrap();
        let pause = named_step(&control("pause")).unwrap();
        assert_eq!(pause["$call"]["params"]["path"], "/v1/me/player/pause?device_id=desk");
        let paused = resume(&pause["$call"]["state"], &json!({"status":204}), &Value::Null).unwrap();
        assert_eq!(paused["external"]["playing"], false);
    }

    #[test]
    fn active_receiver_rejects_a_different_device_before_attaching() {
        let read = active_receiver();
        let data = json!({"device":{"id":"other"},"is_playing":true,
            "item":{"id":KEY,"type":"track","name":"Song","duration_ms":5000}});
        let error = resume(&read, &json!({"status":200,"text":data.to_string()}), &Value::Null).unwrap_err();
        assert!(error.contains("selected librespot receiver"));
    }

    #[test]
    fn active_receiver_without_a_track_still_accepts_a_selection() {
        let read = active_receiver();
        let idle = resume(&read, &json!({"status":204}), &Value::Null).unwrap();
        assert_eq!(idle["external"]["playing"], false);
        named_step(&control("acquired")).unwrap();
        let play = named_step(&json!({"external_control":{
            "command":"play_item","kind":"track","id":format!("track:{KEY}")}}))
        .unwrap();
        assert_eq!(play["$call"]["params"]["path"], "/v1/me/player/play?device_id=desk");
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
    fn idle_read_explains_how_to_activate_spotify() {
        let state = json!({"device":true,"command":"read"});
        let idle = json!({"status":204,"text":""});
        assert_eq!(
            resume(&state, &idle, &Value::Null).unwrap_err(),
            "Play and pause a track in Spotify, then try again in honeyamp."
        );
    }

    #[test]
    fn artwork_requires_host_support_and_a_valid_album_image() {
        let url = "https://i.scdn.co/image/sample";
        for (context, image, expected) in [
            (json!({}), url, None),
            (json!({"external_artwork":true}), "https://example.org/image", None),
            (json!({"external_artwork":true}), url, Some(url)),
        ] {
            let read = step(&context).unwrap();
            let data = json!({"is_playing":false,"item":{"id":KEY,"type":"track",
                "name":"Song","duration_ms":5000,"album":{"images":[{"url":image}]}}});
            let result = json!({"status":200,"text":data.to_string()});
            let mut report = resume(&read["$call"]["state"], &result, &Value::Null).unwrap();
            if context["external_artwork"] == true {
                assert_eq!(report["$call"]["params"]["path"], "/v1/me/player/queue");
                report = resume(&report["$call"]["state"], &Value::Null, &json!({"code":"offline"})).unwrap();
                assert!(report["external"].get("upcoming").is_none());
            }
            assert_eq!(report["external"].get("artwork_url"), expected.map(Value::from).as_ref());
            step(&control("stop")).unwrap();
        }
    }

    #[test]
    fn queue_refreshes_on_track_change_and_after_enqueue() {
        let first = step(&json!({"external_artwork":true})).unwrap();
        let state = &first["$call"]["state"];
        let item = json!({"id":KEY,"type":"track","name":"Song","duration_ms":5000,
            "album":{"name":"Album","id":KEY},"artists":[{"name":"Artist","id":KEY}]});
        let mut data = json!({"is_playing":false,"item":item});
        let result = json!({"status":200,"text":data.to_string()});
        let queue = resume(state, &result, &Value::Null).unwrap();
        let list = json!({"currently_playing":item,"queue":vec![item.clone(); 21]});
        let reply = json!({"status":200,"text":list.to_string()});
        let report = resume(&queue["$call"]["state"], &reply, &Value::Null).unwrap();
        let external = &report["external"];
        assert_eq!(external["album_id"], format!("album:{KEY}"));
        assert_eq!(external["artist_id"], format!("artist:{KEY}"));
        assert_eq!(external["upcoming"].as_array().unwrap().len(), 20);
        assert_eq!(
            external["upcoming"][0],
            json!({"id":format!("track:{KEY}"),"album_id":format!("album:{KEY}"),"title":"Song",
            "artist":"Artist","album":"Album","duration_ms":5000})
        );
        assert_eq!(resume(state, &result, &Value::Null).unwrap()["external"], *external);
        step(&control("acquired")).unwrap();
        let enqueue = step(&json!({"external_control":{"command":"queue_item",
            "kind":"track","id":format!("track:{KEY}")}}))
        .unwrap();
        resume(&enqueue["$call"]["state"], &json!({"status":204}), &Value::Null).unwrap();
        assert_eq!(resume(state, &result, &Value::Null).unwrap(), queue);
        let failed = resume(&queue["$call"]["state"], &json!({"status":429}), &Value::Null).unwrap();
        assert!(failed["external"].get("upcoming").is_none());
        assert_eq!(resume(state, &result, &Value::Null).unwrap()["external"], failed["external"]);
        data["item"]["id"] = "1123456789012345678901".into();
        let next = json!({"status":200,"text":data.to_string()});
        assert_eq!(resume(state, &next, &Value::Null).unwrap(), queue);
        let stale = resume(&queue["$call"]["state"], &reply, &Value::Null).unwrap();
        assert!(stale["external"].get("upcoming").is_none());
    }

    #[test]
    fn device_modes_follow_capabilities_and_validate_commands() {
        for (command_name, input, path) in [
            ("volume", json!({"volume":32}), "volume?volume_percent=32"),
            ("repeat", json!({"repeat":"one"}), "repeat?state=track"),
            ("repeat", json!({"repeat":"all"}), "repeat?state=context"),
            ("shuffle", json!({"shuffle":false}), "shuffle?state=false"),
        ] {
            let request = command(&input, command_name, 1000).unwrap();
            assert_eq!(request["$call"]["params"]["path"], format!("/v1/me/player/{path}"));
        }
        assert!(command(&json!({"volume":101}), "volume", 1000).is_err());
        assert!(command(&json!({"repeat":"block"}), "repeat", 1000).is_err());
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
    fn a_list_starts_with_the_selection_and_preserves_repeats() {
        let track = format!("track:{KEY}");
        let next = "track:1123456789012345678901";
        let mut item = json!({"kind":"track","id":track,"following":[next,track]});
        let play = command(&item, "play_item", 5000).unwrap();
        assert_eq!(
            play["$call"]["params"]["body"]["uris"],
            json!([format!("spotify:{track}"), format!("spotify:{next}"), format!("spotify:{track}")])
        );
        item["following"][0] = format!("album:{KEY}").into();
        assert!(command(&item, "play_item", 5000).is_err());
    }

    #[test]
    fn starts_at_the_selected_occurrence_without_losing_the_rest_of_the_album_or_playlist() {
        for group in ["album", "playlist"] {
            let mut item =
                json!({"kind":"track","id":format!("track:{KEY}"),"event_context":format!("{group}_{KEY}_12")});
            let effect = command(&item, "play_item", 5000).unwrap();
            assert_eq!(
                effect["$call"]["params"]["body"],
                json!({"context_uri":format!("spotify:{group}:{KEY}"),"offset":{"position":12}})
            );
            item["event_context"] = "invalid".into();
            assert!(command(&item, "play_item", 5000).is_err());
        }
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
