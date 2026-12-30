use super::*;
use honeyamp_yandex_music::{
    response,
    rotor::{self, Entry, Session},
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const EXPIRED: &str = "My Wave expired. Start it again.";
const EMPTY: &str = "My Wave returned no playable tracks.";
const SLOTS: u64 = 4;

// Wasm instances are short lived. Keep recent stations in separate cache slots
// so the previous track can report its final event after the next station opens.
#[derive(Deserialize, Serialize)]
struct Wave {
    session: Session,
    generation: String,
    page: u64,
    history: VecDeque<(String, Entry)>,
    pending: Vec<Value>,
    // A pause can discard a reply after storage.set advanced the cursor.
    // Keep just that refill until it starts playing or another one replaces it.
    #[serde(skip_serializing_if = "Option::is_none")]
    refill: Option<(String, Value)>,
}

fn call(mut req: Value, state: Value) -> Reply {
    req["state"] = state;
    req["on_error"] = json!(true);
    Ok(json!({"$call":req}))
}

fn get(key: &str, state: Value) -> Reply {
    call(json!({"method":"storage.get","params":{"area":"cache","key":key}}), state)
}

fn slot(number: u64) -> String {
    format!("wave-{}", number % SLOTS)
}

fn sequence(generation: &str) -> Option<u64> {
    generation.strip_prefix('g')?.split_once('-')?.0.parse().ok()
}

fn key(generation: &str) -> String {
    // Older versions used the session digest alone and a single cache key.
    sequence(generation).map_or_else(|| "wave".into(), slot)
}

fn load(state: Value) -> Reply {
    let token = state["cursor"].as_str().or_else(|| state["event"]["event_context"].as_str()).ok_or(EXPIRED)?;
    get(&key(token.split('_').nth(1).ok_or(EXPIRED)?), state)
}

fn reserve(seed: Value) -> Reply {
    get("wave-sequence", json!({"op":"wave:reserve","seed":seed}))
}

pub fn start(params: &Value) -> Reply {
    let id = &params["track_id"];
    let track = playback::track_id(id)?.parse::<u64>().map_err(|_| "Invalid Yandex Music track")?;
    let skip = params["skip_seed"].as_bool().ok_or("Invalid radio request")?;
    reserve(json!({"track":track,"id":id,"skip":skip}))
}

pub fn next(cursor: &Value) -> Reply {
    if cursor == "start:wave" {
        return reserve(Value::Null);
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
    let params = json!({"area":"cache","key":key(&wave.generation),"value":wave,"if_revision":revision});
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

    fn batch(&mut self, data: &Value, entries: Vec<Entry>, seed: &Value) {
        for (i, mut entry) in entries.into_iter().enumerate() {
            let mut track = std::borrow::Cow::Borrowed(&data["sequence"][entry.index]["track"]);
            if self.pending.is_empty() && seed["track"] == entry.track {
                if seed["skip"] == true {
                    continue;
                }
                if let Ok((_, Some(album))) = playback::track_parts(&seed["id"])
                    && playback::select_release(track.to_mut(), album)
                {
                    entry.release = album.parse().ok();
                }
            }
            let Some(stream) = playback::stream(&track) else { continue };
            let context = format!("ym_{}_{}_{}", self.generation, self.page, i);
            self.pending.push(json!({"id":entry.item_id(),"stream":stream,"event_context":context}));
            self.history.push_back((context, entry));
            // Keep a full 20-track response plus the tail playing during prefetch.
            // Serializing longer histories on every refill exhausts Wasm fuel.
            if self.history.len() > 24 {
                self.history.pop_front();
            }
        }
    }

    fn emit(mut self, first: bool, revision: &Value, retry: Value) -> Reply {
        if self.pending.is_empty() {
            return Err(EMPTY.into());
        }
        let items = if first { vec![self.pending.remove(0)] } else { std::mem::take(&mut self.pending) };
        let requested = (!first).then(|| self.cursor());
        self.page += 1;
        let more = !self.pending.is_empty() || !self.session.ended();
        let reply = json!({"items":items,"next_cursor":more.then(||self.cursor())});
        self.refill = requested.map(|cursor| (cursor, reply.clone()));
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

// Reload the cache after a network request so concurrent feedback survives.
// Carry only the fields needed by Session::accept and playback::stream across
// the cache read and a possible revision retry. Full catalog rows exhaust Wasm fuel.
fn compact_batch(mut data: Value) -> Value {
    if let Some(fields) = data.as_object_mut() {
        fields
            .retain(|key, _| matches!(key.as_str(), "batchId" | "radioSessionId" | "terminated" | "sequence" | "wave"));
        if let Some(wave) = fields.get_mut("wave").and_then(Value::as_object_mut) {
            wave.retain(|k, _| k == "idForFrom");
        }
    }
    if let Some(rows) = data.get_mut("sequence").and_then(Value::as_array_mut) {
        for row in rows.iter_mut().filter_map(Value::as_object_mut) {
            row.retain(|k, _| k == "type" || k == "track");
            let cover =
                row.get("track").and_then(|v| artwork_sources(v).find(|s| image_url(s).is_some())).map(str::to_owned);
            let Some(track) = row.get_mut("track").and_then(Value::as_object_mut) else { continue };
            track.retain(|k, _| {
                matches!(k.as_str(), "id" | "available" | "durationMs" | "title" | "artists" | "albums")
            });
            if let Some(uri) = cover {
                track.insert("coverUri".into(), json!(uri));
            }
            if let Some(albums) = track.get_mut("albums").and_then(Value::as_array_mut) {
                albums.truncate(1);
                if let Some(album) = albums.first_mut().and_then(Value::as_object_mut) {
                    album.retain(|k, _| k == "id" || k == "title");
                }
            }
            if let Some(artists) = track.get_mut("artists").and_then(Value::as_array_mut) {
                for artist in artists.iter_mut().filter_map(Value::as_object_mut) {
                    artist.retain(|k, _| k == "name" || k == "id");
                }
            }
        }
    }
    data
}

pub fn resume(v: &Value) -> Reply {
    let state = &v["state"];
    let result = &v["result"];
    let op = state["op"].as_str().ok_or(EXPIRED)?;
    if v["error"].is_object() {
        if v["error"]["code"] == "stale_revision" && op == "wave:reserved" && state["retried"] != true {
            return get("wave-sequence", json!({"op":"wave:reserve","seed":state["seed"],"retried":true}));
        }
        if v["error"]["code"] == "stale_revision" && state["retry"].is_object() {
            let mut retry = state["retry"].clone();
            retry["retried"] = json!(true);
            return load(retry);
        }
        return Err("Could not update My Wave.".into());
    }
    match op {
        // Reserve in request order. Read the slot revision before contacting
        // Rotor. A delayed reply cannot overwrite a station that reused it.
        "wave:reserve" => {
            let number = result["value"].as_u64().unwrap_or(0).checked_add(1).ok_or(EXPIRED)?;
            call(
                json!({"method":"storage.set","params":{"area":"cache","key":"wave-sequence",
                    "if_revision":result["revision"],"value":number}}),
                json!({"op":"wave:reserved","number":number,"seed":state["seed"],"retried":state["retried"]}),
            )
        }
        "wave:reserved" => {
            let number = state["number"].as_u64().ok_or(EXPIRED)?;
            get(&slot(number), json!({"op":"wave:slot","number":number,"seed":state["seed"]}))
        }
        "wave:slot" => {
            let number = state["number"].as_u64().ok_or(EXPIRED)?;
            if result["value"]["generation"].as_str().and_then(sequence).is_some_and(|n| n >= number) {
                return Err(EXPIRED.into());
            }
            let seed = &state["seed"];
            let track = if seed.is_null() { None } else { Some(seed["track"].as_u64().ok_or(EXPIRED)?) };
            call(
                rotor::start(track),
                json!({"op":"wave:open","number":number,"seed":seed,"revision":result["revision"]}),
            )
        }
        "wave:open" => {
            let data = batch_data(result)?;
            if let Some(track) = state["seed"]["track"].as_u64()
                && data["wave"]["stationId"] != format!("track:{track}")
            {
                return Err("Yandex Music did not start a station for this track.".into());
            }
            let (session, entries) = Session::open(&data).map_err(playback::message)?;
            let number = state["number"].as_u64().ok_or(EXPIRED)?;
            let generation = format!("g{number}-{:x}", md5::compute(data["radioSessionId"].as_str().ok_or(EXPIRED)?));
            let mut wave =
                Wave { session, generation, page: 0, history: VecDeque::new(), pending: Vec::new(), refill: None };
            wave.batch(&data, entries, &state["seed"]);
            if wave.pending.is_empty() && !wave.session.ended() {
                return call(
                    wave.session.next_request().map_err(playback::message)?,
                    json!({"op":"wave:initial","wave":wave,"seed":state["seed"],"revision":state["revision"]}),
                );
            }
            wave.emit(true, &state["revision"], Value::Null)
        }
        "wave:initial" => {
            let mut wave: Wave = serde_json::from_value(state["wave"].clone()).map_err(|_| EXPIRED)?;
            let data = batch_data(result)?;
            let entries = wave.session.accept(&data).map_err(playback::message)?;
            wave.batch(&data, entries, &state["seed"]);
            wave.emit(true, &state["revision"], Value::Null)
        }
        "wave:received" => {
            let data = compact_batch(batch_data(result)?);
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
                if let Some((_, page)) = &wave.refill
                    && array(&page["items"]).iter().any(|row| row["event_context"] == p["event_context"])
                {
                    wave.refill = None;
                }
                // The calls own their payloads. A terminal occurrence cannot emit another event.
                wave.history.retain(|(_, entry)| !entry.done());
                return save(wave, revision, json!({"calls":calls,"retry":retry}));
            }
            if let Some((cursor, page)) = wave.refill.take()
                && state["cursor"] == cursor
            {
                return Ok(page);
            }
            if state["cursor"] != wave.cursor() {
                return Err(EXPIRED.into());
            }
            if let Some(data) = state.get("batch") {
                let entries = wave.session.accept(data).map_err(playback::message)?;
                wave.batch(data, entries, &Value::Null);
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
