use super::*;
use honeyamp_yandex_music::{
    response,
    rotor::{self, Entry, Session},
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const EXPIRED: &str = "My Wave expired. Start it again.";
const EMPTY: &str = "My Wave returned no playable tracks.";

// Wasm instances are short lived. Keep one bounded station in cache, with
// opaque occurrence IDs in the player. Never persist media URLs or credentials.
#[derive(Deserialize, Serialize)]
struct Wave {
    session: Session,
    generation: String,
    page: u64,
    history: VecDeque<(String, Entry)>,
    pending: Vec<Value>,
}

fn call(mut req: Value, state: Value) -> Reply {
    req["state"] = state;
    req["on_error"] = json!(true);
    Ok(json!({"$call":req}))
}

fn load(state: Value) -> Reply {
    call(json!({"method":"storage.get","params":{"area":"cache","key":"wave"}}), state)
}

pub fn next(cursor: &Value) -> Reply {
    if cursor == "start:wave" {
        return call(rotor::start(None), json!({"op":"wave:open"}));
    }
    if !cursor.as_str().is_some_and(|s| s.starts_with("wave_")) {
        return Err(EXPIRED.into());
    }
    load(json!({"op":"wave:read","cursor":cursor}))
}

pub fn event(p: &Value) -> Reply {
    if !p["event_context"].as_str().is_some_and(|s| s.starts_with("ym_"))
        || !matches!(p["kind"].as_str(), Some("started" | "finished" | "skipped" | "stopped" | "failed"))
    {
        return Ok(Value::Null);
    }
    load(json!({"op":"wave:event","event":p}))
}

fn save(wave: Wave, revision: &Value, mut state: Value) -> Reply {
    let mut params = json!({"area":"cache","key":"wave","value":wave});
    if !revision.is_null() {
        params["if_revision"] = revision.clone();
    }
    state["op"] = json!("wave:saved");
    call(json!({"method":"storage.set","params":params}), state)
}

fn send(mut calls: Vec<Value>) -> Reply {
    if calls.is_empty() {
        return Ok(Value::Null);
    }
    call(calls.remove(0), json!({"op":"wave:sent","calls":calls}))
}

impl Wave {
    fn cursor(&self) -> String {
        format!("wave_{}_{}", self.generation, self.page)
    }

    fn batch(&mut self, data: &Value, entries: Vec<Entry>) {
        for (i, entry) in entries.into_iter().enumerate() {
            let Some(stream) = array(&data["sequence"])
                .iter()
                .map(|r| &r["track"])
                .find(|t| number(&t["id"]).as_deref() == Some(&entry.track.to_string()) && t["available"] == true)
                .and_then(playback::stream)
            else {
                continue;
            };
            let context = format!("ym_{}_{}_{}", self.generation, self.page, i);
            self.pending.push(json!({"id":format!("track:{}",entry.track),"stream":stream,"event_context":context}));
            self.history.push_back((context, entry));
            if self.history.len() > 60 {
                self.history.pop_front();
            }
        }
    }

    fn emit(mut self, first: bool, revision: &Value, retry: Value) -> Reply {
        if self.pending.is_empty() {
            return Err(EMPTY.into());
        }
        let items = if first { vec![self.pending.remove(0)] } else { std::mem::take(&mut self.pending) };
        self.page += 1;
        let more = !self.pending.is_empty() || !self.session.ended();
        let reply = json!({"items":items,"next_cursor":more.then(||self.cursor())});
        save(self, revision, json!({"reply":reply,"retry":retry}))
    }
}

fn batch_data(result: &Value) -> Reply {
    let data = response(result).map_err(playback::message)?;
    if data["unknownSession"] == true {
        return Err(EXPIRED.into());
    }
    Ok(data)
}

pub fn resume(v: &Value) -> Reply {
    let state = &v["state"];
    let result = &v["result"];
    let op = state["op"].as_str().ok_or(EXPIRED)?;
    if v["error"].is_object() {
        if v["error"]["code"] == "stale_revision" && state["retry"].is_object() {
            let mut retry = state["retry"].clone();
            retry["retried"] = json!(true);
            return load(retry);
        }
        return Err("Could not update My Wave.".into());
    }
    match op {
        "wave:open" => {
            let data = batch_data(result)?;
            let (session, entries) = Session::open(&data).map_err(playback::message)?;
            let generation = format!("{:x}", md5::compute(data["radioSessionId"].as_str().ok_or(EXPIRED)?));
            let mut wave = Wave { session, generation, page: 0, history: VecDeque::new(), pending: Vec::new() };
            wave.batch(&data, entries);
            if wave.pending.is_empty() && !wave.session.ended() {
                return call(
                    wave.session.next_request().map_err(playback::message)?,
                    json!({"op":"wave:initial","wave":wave}),
                );
            }
            wave.emit(true, &Value::Null, Value::Null)
        }
        "wave:initial" => {
            let mut wave: Wave = serde_json::from_value(state["wave"].clone()).map_err(|_| EXPIRED)?;
            let data = batch_data(result)?;
            let entries = wave.session.accept(&data).map_err(playback::message)?;
            wave.batch(&data, entries);
            wave.emit(true, &Value::Null, Value::Null)
        }
        "wave:received" => {
            let data = batch_data(result)?;
            load(json!({"op":"wave:read","cursor":state["cursor"],"batch":data}))
        }
        "wave:read" | "wave:event" => {
            let Ok(mut wave) = serde_json::from_value::<Wave>(result["value"].clone()) else {
                return if op == "wave:event" { Ok(Value::Null) } else { Err(EXPIRED.into()) };
            };
            let revision = &result["revision"];
            let retry = if state["retried"] == true { Value::Null } else { state.clone() };
            if op == "wave:event" {
                let p = &state["event"];
                let Some((_, entry)) = wave.history.iter_mut().find(|(k, _)| p["event_context"] == *k) else {
                    return Ok(Value::Null);
                };
                let Ok(calls) = wave.session.playback(entry, p) else { return Ok(Value::Null) };
                return save(wave, revision, json!({"calls":calls,"retry":retry}));
            }
            if state["cursor"] != wave.cursor() {
                return Err(EXPIRED.into());
            }
            if let Some(data) = state.get("batch") {
                let entries = wave.session.accept(data).map_err(playback::message)?;
                wave.batch(data, entries);
            } else if wave.pending.is_empty() {
                return call(
                    wave.session.next_request().map_err(playback::message)?,
                    json!({"op":"wave:received","cursor":state["cursor"]}),
                );
            }
            wave.emit(false, revision, retry)
        }
        "wave:saved" if state["reply"].is_object() => Ok(state["reply"].clone()),
        "wave:sent" if result["status"].as_u64().is_none_or(|s| !(200..300).contains(&s)) => {
            Err("My Wave feedback failed.".into())
        }
        "wave:saved" | "wave:sent" => send(array(&state["calls"]).to_vec()),
        _ => Err(EXPIRED.into()),
    }
}
