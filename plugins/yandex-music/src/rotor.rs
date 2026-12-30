//! Only actual playback events may drive Rotor feedback.
use super::{Error, Result, id};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;

fn post(path: &str, body: Value) -> Value {
    json!({"method":"account.request","params":{"method":"POST","path":path,"body":body}})
}

pub fn start(track: Option<u64>) -> Value {
    let seed = track.map_or_else(|| "user:onyourwave".into(), |n| format!("track:{n}"));
    post(
        "/rotor/session/new",
        json!({
            "seeds":[seed],"queue":[],"includeTracksInResponse":true,"includeWaveModel":true,"interactive":true
        }),
    )
}

#[derive(Serialize, Deserialize)]
pub struct Session {
    session: String,
    from: Option<String>,
    tail: VecDeque<String>,
    batch: String,
    started: bool,
    ended: bool,
    expired: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Entry {
    session: String,
    batch: String,
    from: Option<String>,
    // Keep repeated tracks tied to their own metadata until the batch is buffered.
    #[serde(skip)]
    pub index: usize,
    pub track: u64,
    pub album: Option<u64>,
    // The requested release can differ from Rotor's first album. Feedback must
    // match the exact ID returned to the player, then use Rotor's numeric ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release: Option<u64>,
    state: State,
    playback: Option<(u64, u64)>,
}

impl Entry {
    pub fn item_id(&self) -> String {
        let track = self.track;
        self.release.map_or_else(|| format!("track:{track}"), |album| format!("track:{track}:album:{album}"))
    }

    pub fn done(&self) -> bool {
        self.state == State::Done
    }
}

#[derive(PartialEq, Serialize, Deserialize)]
enum State {
    Pending,
    Playing,
    Done,
}

enum Event {
    Started,
    Skipped(u64),
    Finished(u64),
}

fn identifier(value: &Value) -> Result<&str> {
    value
        .as_str()
        .filter(|s| (1..=256).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or(Error::Invalid)
}

impl Session {
    pub fn ended(&self) -> bool {
        self.ended
    }

    pub fn open(result: &Value) -> Result<(Self, Vec<Entry>)> {
        let session = identifier(&result["radioSessionId"])?;
        if !session.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
            return Err(Error::Invalid);
        }
        let mut wave = Self {
            session: session.into(),
            from: None,
            tail: VecDeque::new(),
            batch: String::new(),
            started: false,
            ended: false,
            expired: false,
        };
        let items = wave.accept(result)?;
        Ok((wave, items))
    }

    pub fn next_request(&self) -> Result<Value> {
        if self.ended {
            return Err(Error::Expired);
        }
        Ok(post(&format!("/rotor/session/{}/tracks", self.session), json!({"queue":self.tail,"feedbacks":[]})))
    }

    pub fn accept(&mut self, result: &Value) -> Result<Vec<Entry>> {
        if self.ended {
            return Err(Error::Expired);
        }
        if let Some(session) = result.get("radioSessionId")
            && identifier(session)? != self.session
        {
            return Err(Error::Invalid);
        }
        if result["unknownSession"] == true {
            self.expired = true;
            self.ended = true;
            return Err(Error::Expired);
        }
        let batch = identifier(&result["batchId"])?;
        let rows = result["sequence"].as_array().ok_or(Error::Invalid)?;
        if self.batch == batch || rows.len() > 20 {
            return Err(Error::Invalid);
        }
        if let Some(from) = result["wave"].get("idForFrom") {
            self.from = Some(identifier(from)?.into());
        }
        self.batch = batch.into();
        self.ended = result["terminated"] == true;
        let mut entries = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let item = &row["track"];
            if row.get("type").is_some_and(|kind| kind != "track") || item["available"] != true {
                continue;
            }
            let Ok(track) = id(&item["id"]) else { continue };
            let album = id(&item["albums"][0]["id"]).ok();
            self.tail.push_back(album.map_or_else(|| track.to_string(), |a| format!("{track}:{a}")));
            if self.tail.len() > 5 {
                self.tail.pop_front();
            }
            entries.push(Entry {
                session: self.session.clone(),
                batch: batch.into(),
                from: self.from.clone(),
                index,
                track,
                album,
                release: None,
                state: State::Pending,
                playback: None,
            });
        }
        Ok(entries)
    }

    /// The caller must look up this occurrence by its in-memory event context.
    /// Ignore seeks and pauses. A decoder error is not a skip.
    pub fn playback(&mut self, entry: &mut Entry, params: &Value) -> Result<Vec<Value>> {
        if entry.session != self.session || params["id"] != entry.item_id() {
            return Err(Error::Invalid);
        }
        let number = |name: &str| params[name].as_u64().ok_or(Error::Invalid);
        let playback = (number("entry")?, number("play_id")?);
        let kind = params["kind"].as_str().ok_or(Error::Invalid)?;
        if kind != "started" && (entry.playback != Some(playback) || entry.state != State::Playing) {
            return Err(Error::Invalid);
        }
        let event = match kind {
            "started" => Event::Started,
            "finished" => Event::Finished(number("played_ms")?),
            "skipped" => Event::Skipped(number("played_ms")?),
            "paused" | "resumed" | "seeked" => return Ok(Vec::new()),
            "stopped" | "failed" => {
                entry.state = State::Done;
                return Ok(Vec::new());
            }
            _ => return Err(Error::Invalid),
        };
        let calls = self.feedback(entry, event, &utc(number("at_ms")?)?)?;
        entry.playback = Some(playback);
        Ok(calls)
    }

    /// The caller supplies an RFC 3339 timestamp and elapsed listening time in milliseconds.
    /// Each queue occurrence owns its state, even for consecutive copies of one track.
    fn feedback(&mut self, entry: &mut Entry, event: Event, timestamp: &str) -> Result<Vec<Value>> {
        if self.expired {
            return Err(Error::Expired);
        }
        if entry.session != self.session || timestamp.is_empty() {
            return Err(Error::Invalid);
        }
        let mut calls = Vec::new();
        let mut emit = |kind: &str, elapsed: Option<u64>| {
            let mut payload = json!({"type":kind,"timestamp":timestamp});
            if kind != "radioStarted" {
                payload["trackId"] = json!(entry.track.to_string());
            }
            if let Some(from) = &entry.from {
                payload["from"] = json!(from);
            }
            if let Some(ms) = elapsed {
                payload["totalPlayedSeconds"] = json!(ms as f64 / 1000.0);
            }
            calls.push(post(
                &format!("/rotor/session/{}/feedback", self.session),
                json!({"batchId":entry.batch,"event":payload}),
            ));
        };
        match (event, &entry.state) {
            (Event::Started, State::Pending) => {
                if !self.started {
                    emit("radioStarted", None);
                    self.started = true;
                }
                emit("trackStarted", None);
                entry.state = State::Playing;
            }
            (Event::Skipped(ms), State::Playing) => {
                emit("skip", Some(ms));
                entry.state = State::Done;
            }
            (Event::Finished(ms), State::Playing) => {
                emit("trackFinished", Some(ms));
                entry.state = State::Done;
            }
            _ => return Err(Error::Invalid),
        }
        Ok(calls)
    }
}

// Wasm guests use the host event time, never a clock sampled during delivery.
fn utc(ms: u64) -> Result<String> {
    let mut days = ms / 86_400_000;
    for year in 1970..=9999 {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let length = if leap { 366 } else { 365 };
        if days >= length {
            days -= length;
            continue;
        }
        let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for (index, length) in months.into_iter().enumerate() {
            if days < length {
                let (month, day) = (index + 1, days + 1);
                let (h, m, s, fraction) = (ms / 3_600_000 % 24, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
                return Ok(format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{fraction:03}Z"));
            }
            days -= length;
        }
    }
    Err(Error::Invalid)
}
