mod rules;
mod scan;
mod storage;
#[cfg(test)]
mod tests;

use honeyamp_plugin_sdk::{Request, Value, export};
use rules::Rule;
use scan::{History, Scan};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use storage::Storage;

export!(handle);

type Reply = Result<Value, String>;

fn call(method: &str, params: Value, state: Value) -> Value {
    json!({"$call":{"method":method,"params":params,"state":state}})
}
fn message(text: impl AsRef<str>) -> Value {
    json!({"message":text.as_ref()})
}

#[derive(Serialize, Deserialize, Default)]
struct Slot {
    // The host commits creation before delivering its ID to the next process.
    #[serde(default)]
    creating_since: Option<u64>,
    generation: u64,
    link: Option<Link>,
    job: Option<Job>,
}
#[derive(Serialize, Deserialize)]
struct Link {
    id: u64,
    tracks: Vec<String>,
}
#[derive(Serialize, Deserialize)]
struct Job {
    rule: Rule,
    preview: bool,
    scan: Scan,
    history: History,
    entries: Vec<(String, u64)>,
    revision: Option<u64>,
    name: String,
    phase: Phase,
}
#[derive(Serialize, Deserialize, PartialEq)]
enum Phase {
    Scan,
    Get,
    Create,
    Replace,
}

fn positive(v: &Value) -> Result<u64, String> {
    v.as_u64().filter(|n| *n > 0).ok_or_else(|| "Invalid playlist ID or revision.".into())
}

fn count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "track" } else { "tracks" })
}

impl Job {
    fn next(&mut self, link: &mut Option<Link>, result: Option<&Value>, left: u8) -> Result<Step, String> {
        if let Some(r) = result {
            match self.phase {
                Phase::Scan => self.scan.page(&self.rule, &self.history, r)?,
                Phase::Get => {
                    let summary = &r["playlist"];
                    let revision = positive(&summary["revision"])?;
                    if Some(positive(&summary["id"])?) != link.as_ref().map(|l| l.id)
                        || r["offset"] != self.entries.len()
                        || self.revision.is_some_and(|v| v != revision)
                    {
                        return Err("Playlist changed while reading. Refresh again.".into());
                    }
                    self.name = summary["name"].as_str().ok_or("Missing playlist name.")?.into();
                    self.revision = Some(revision);
                    let count = summary["entry_count"].as_u64().ok_or("Missing playlist size.")? as usize;
                    if count > 1000 {
                        return Err("Playlist edited. Unlink to keep it and start a new one.".into());
                    }
                    let entries = r["entries"].as_array().ok_or("Missing playlist entries.")?;
                    for entry in entries {
                        let track = &entry["track"];
                        if track["source"] != "local" {
                            return Err("Playlist contains manual additions. Unlink to keep it.".into());
                        }
                        self.entries.push((
                            track["id"].as_str().ok_or("Missing track ID.")?.into(),
                            positive(&entry["entry_id"])?,
                        ));
                    }
                    if self.entries.len() < count && !entries.is_empty() {
                        return Ok(Step::Call(
                            "playlists.get",
                            json!({"id":summary["id"],"offset":self.entries.len(),"limit":500}),
                        ));
                    }
                    if self.entries.len() != count {
                        return Err("Incomplete playlist page.".into());
                    }
                }
                Phase::Create => {
                    if r["entry_count"] != 0 {
                        return Err("Expected an empty new playlist.".into());
                    }
                    self.name = self.rule.name.clone();
                    let revision = positive(&r["revision"])?;
                    *link = Some(Link { id: positive(&r["id"])?, tracks: vec![] });
                    self.revision = Some(revision);
                }
                Phase::Replace => {
                    let stored = link.as_mut().ok_or("Missing playlist link.")?;
                    if r["id"] != stored.id || r["entry_count"] != self.scan.best.len() {
                        return Err("Unexpected playlist response.".into());
                    }
                    positive(&r["revision"])?;
                    stored.tracks = self.ids();
                    return Ok(Step::Done(format!("Updated {} in {}.", count(stored.tracks.len()), self.name)));
                }
            }
        }
        if !self.scan.complete {
            // Leave room for two playlist pages and the revision-checked replacement.
            if left <= 3 {
                return Ok(Step::Pause);
            }
            let (method, params) = self.scan.request();
            return Ok(Step::Call(method, params));
        }
        let ids = self.ids();
        if ids.is_empty() {
            return Ok(Step::Done("No matches. No playlist changed.".into()));
        }
        if self.preview {
            let sample = self.scan.best.iter().take(3).map(|t| t.title.as_str()).collect::<Vec<_>>().join(", ");
            return Ok(Step::Done(format!("{} after limit. First: {sample}", count(ids.len()))));
        }
        if self.phase == Phase::Scan {
            if let Some(stored) = link {
                self.phase = Phase::Get;
                return Ok(Step::Call("playlists.get", json!({"id":stored.id,"limit":500})));
            }
            self.phase = Phase::Create;
            return Ok(Step::Call("playlists.create", json!({"name":self.rule.name})));
        }
        let stored = link.as_mut().ok_or("Missing playlist link.")?;
        let current: Vec<_> = self.entries.iter().map(|(id, _)| id.clone()).collect();
        if current != stored.tracks && current != ids {
            return Err(format!(
                "Manual edits in {}. Restore the previous tracks or unlink and refresh to create a separate list.",
                self.name
            ));
        }
        let revision = self.revision.ok_or("Missing revision.")?;
        if current == ids {
            stored.tracks = ids;
            return Ok(Step::Done(format!("Already up to date. {} in {}.", count(current.len()), self.name)));
        }
        let existing: BTreeMap<_, _> = self.entries.iter().cloned().collect();
        let items: Vec<_> = ids
            .iter()
            .map(|id| match existing.get(id) {
                Some(entry) => json!({"entry_id":entry}),
                None => json!({"track":{"source":"local","id":id}}),
            })
            .collect();
        self.phase = Phase::Replace;
        Ok(Step::Call("playlists.replace", json!({"id":stored.id,"revision":revision,"items":items})))
    }
    fn ids(&self) -> Vec<String> {
        self.scan.best.iter().map(|track| track.id.clone()).collect()
    }
}
enum Step {
    Call(&'static str, Value),
    Pause,
    Done(String),
}

fn error(e: std::io::Error) -> String {
    format!("Smart Playlists: {e}")
}

fn action(slot: u8, path: &str, action: &str, settings: &Value, generation: Option<u64>) -> Reply {
    if !(1..=4).contains(&slot) {
        return Err("Invalid smart playlist number.".into());
    }
    let db = Storage::open(path).map_err(error)?;
    let key = format!("mix-{slot}.json");
    let mut state: Slot = db.read(&key).map_err(error)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    if generation.is_none() && state.creating_since.is_some_and(|t| now.abs_diff(t) < 8) {
        return Err("Playlist creation in progress. Try again in a few seconds.".into());
    }
    let left = if let Some(token) = generation {
        if state.generation != token {
            return Err("Another refresh started. Check the playlist and refresh again.".into());
        }
        settings["state"]["left"].as_u64().filter(|n| *n <= 14).ok_or("Invalid step.")? as u8
    } else {
        if action == "unlink" {
            state.link = None;
            state.job = None;
            state.generation += 1;
            db.save(&key, &state).map_err(error)?;
            return Ok(message(format!("Unlinked {slot}. Existing playlists are unchanged.")));
        }
        let rule = Rule::read(settings, slot)?;
        let preview = action == "preview";
        if !state
            .job
            .as_ref()
            .is_some_and(|j| j.rule == rule && j.preview == preview && j.phase == Phase::Scan && !j.scan.complete)
        {
            let history =
                if rule.uses_history() { db.read("history.json").map_err(error)? } else { History::default() };
            state.job = Some(Job {
                scan: Scan::new(rule.albums()),
                rule,
                preview,
                history,
                entries: vec![],
                revision: None,
                name: String::new(),
                phase: Phase::Scan,
            });
        }
        // The action and settings response have used two of the 16 invocations.
        14
    };
    state.generation += 1;
    let job = state.job.as_mut().ok_or("No scan in progress.")?;
    let result = job.next(&mut state.link, generation.map(|_| &settings["result"]), left);
    state.creating_since = matches!(result, Ok(Step::Call("playlists.create", _))).then_some(now);
    let response = match result {
        Ok(Step::Call(method, params)) if left > 0 => Ok(call(
            method,
            params,
            json!({"phase":"job","slot":slot,"path":path,"token":state.generation,"left":left-1}),
        )),
        Ok(Step::Pause) => Ok(message(format!(
            "Scanned {} {}. Repeat the same action to continue.",
            job.scan.offset,
            if job.scan.albums { "albums" } else { "tracks" }
        ))),
        Ok(Step::Done(text)) => {
            state.job = None;
            Ok(message(text))
        }
        Ok(Step::Call(..)) => Err("Refresh again to continue.".into()),
        Err(e) => {
            state.job = None;
            Err(e)
        }
    };
    db.save(&key, &state).map_err(error)?;
    response
}

fn handle(request: Request) -> Reply {
    let p = &request.params;
    let s = &p["state"];
    let r = &p["result"];
    match request.method.as_str() {
        "action.run" => Ok(call("settings.get", json!({}), json!({"phase":"settings","action":p["action"]}))),
        "player.changed" if p["playback"] == "playing" && p["entry_id"].is_u64() => {
            Ok(call("settings.get", json!({}), json!({"phase":"event","entry":p["entry_id"],"seq":p["seq"]})))
        }
        "player.changed" => Ok(Value::Null),
        "resume" => match s["phase"].as_str() {
            Some("settings") => {
                let (name, slot) = s["action"].as_str().and_then(|a| a.split_once('-')).ok_or("Invalid action.")?;
                if !matches!(name, "preview" | "refresh" | "unlink") {
                    return Err("Unknown action.".into());
                }
                action(
                    slot.parse().map_err(|_| "Invalid slot.")?,
                    r["data"].as_str().unwrap_or_default(),
                    name,
                    r,
                    None,
                )
            }
            Some("job") => action(
                u8::try_from(positive(&s["slot"])?).map_err(|_| "Invalid slot.")?,
                s["path"].as_str().ok_or("Missing path.")?,
                "",
                p,
                Some(positive(&s["token"])?),
            ),
            Some("event") if r["history"] == true => Ok(call(
                "events.read",
                json!({"after":s["seq"]}),
                json!({"phase":"session","entry":s["entry"],"path":r["data"]}),
            )),
            Some("event") => Ok(Value::Null),
            Some("session") => Ok(call(
                "player.state",
                json!({}),
                json!({"phase":"playing","entry":s["entry"],"path":s["path"],"session":r["session"]}),
            )),
            Some("playing") => {
                let db = Storage::open(s["path"].as_str().ok_or("Missing path.")?).map_err(error)?;
                let mut history: History = db.read("history.json").map_err(error)?;
                if history.observe(
                    s["session"].as_str().ok_or("Missing session.")?.into(),
                    s["entry"].as_u64().ok_or("Missing queue entry.")?,
                    r,
                ) {
                    db.save("history.json", &history).map_err(error)?;
                }
                Ok(Value::Null)
            }
            _ => Err("Invalid continuation.".into()),
        },
        _ => Err("Use a Smart Playlists action in the command palette.".into()),
    }
}
