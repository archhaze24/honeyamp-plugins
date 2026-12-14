mod rules;
mod scan;
mod storage;
#[cfg(test)]
mod tests;

use honeyamp_plugin_sdk::{Request, Value, export};
use rules::{Filter, Groups, Options};
use scan::Scan;
use serde::{Deserialize, Serialize};
use serde_json::json;
use storage::{Current, Edits, Plan, Saved};

export!(handle);

type Reply = Result<Value, String>;
const PAGE: usize = 500;

#[derive(Default, Serialize, Deserialize)]
struct Work {
    op: String,
    #[serde(default)]
    name: String,
    playlist_id: Option<u64>,
    revision: Option<u64>,
    #[serde(default)]
    groups: Groups,
    options: Option<Options>,
    #[serde(default)]
    pending: Vec<u64>,
    #[serde(default)]
    updated: usize,
    #[serde(default)]
    skipped: usize,
    #[serde(default)]
    retried: bool,
    #[serde(default)]
    version: u64,
    saved: Option<Saved>,
    #[serde(default)]
    current: Current,
    #[serde(default)]
    edits: Edits,
    #[serde(default)]
    scan: Scan,
    #[serde(default)]
    step: String,
    #[serde(default)]
    plan: Plan,
    #[serde(default)]
    same_order: bool,
    #[serde(default)]
    wrote: bool,
    #[serde(default)]
    override_options: bool,
}

fn decode<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("Invalid playlist data: {e}"))
}

impl Work {
    fn call(mut self, method: &str, params: Value, step: &str) -> Reply {
        self.step = step.into();
        let mut reply = json!({"$call":{"method":method,"state":self,"on_error":true}});
        reply["$call"]["params"] = params;
        Ok(reply)
    }

    fn key(&self) -> Result<String, String> {
        Ok(format!("list-{}", self.playlist_id.ok_or("Missing playlist ID.")?))
    }

    fn read(self) -> Reply {
        let key = self.key()?;
        self.call("storage.get", json!({"area":"data","key":key}), "read")
    }

    fn next(mut self, updated: bool, skipped: bool) -> Reply {
        if self.op != "refresh" {
            return Ok(json!({"id":self.playlist_id}));
        }
        self.updated += usize::from(updated);
        self.skipped += usize::from(skipped);
        let Some(id) = self.pending.pop() else { return Ok(json!({"updated":self.updated,"skipped":self.skipped})) };
        Self {
            op: self.op,
            playlist_id: Some(id),
            pending: self.pending,
            updated: self.updated,
            skipped: self.skipped,
            ..Self::default()
        }
        .read()
    }

    fn entries(self) -> Reply {
        let params = json!({"id":self.playlist_id,"offset":self.current.rows.len(),"limit":PAGE});
        self.call("playlists.get", params, "entries")
    }

    fn tracks(self) -> Reply {
        let params = json!({"offset":self.scan.offset,"limit":PAGE});
        self.call("library.tracks", params, "tracks")
    }

    fn accept(mut self, stats: Option<&Value>) -> Reply {
        let options = self.options.as_ref().ok_or("Missing sort order.")?;
        if let Err(message) = self.scan.accept(options, stats) {
            if self.op == "refresh" {
                return self.next(false, true);
            }
            return Err(message);
        }
        let full = options.order == "Library" && options.limit > 0 && self.scan.best.len() == options.limit;
        if !full && self.scan.total != Some(self.scan.offset) {
            return self.tracks();
        }
        if self.op == "refresh" && self.scan.offset == 0 {
            return self.next(false, true);
        }
        if self.op == "preview" {
            let matches = self.scan.best.len();
            let manual = self.edits.pins.len();
            let order = &options.order;
            let kept = if self.edits.ordered || manual > 0 { " · manual order" } else { "" };
            let plays = if options.plays == "Any" { String::new() } else { format!(", {}", options.plays) };
            let limit = if options.limit == 0 { String::new() } else { format!(", limit {}", options.limit) };
            let message = format!(
                "{} tracks · {order}{limit}{plays}{kept} · {manual} manual, {} excluded",
                matches + manual,
                self.edits.excluded.len()
            );
            return Ok(json!({"message":message}));
        }
        self.apply()
    }

    fn apply(mut self) -> Reply {
        let generated = std::mem::take(&mut self.scan.best);
        self.scan.ranks.clear();
        self.plan = self.edits.plan(&self.current, &generated);
        self.plan.base = self.current.rows.len();
        let changed = self.plan.replace || !self.plan.add.is_empty();
        let saved = Saved {
            groups: std::mem::take(&mut self.groups),
            options: self.options.take().ok_or("Missing options.")?,
            generated,
            excluded: std::mem::take(&mut self.edits.excluded),
            ordered: self.edits.ordered,
        };
        let dirty = if self.same_order && !changed {
            self.saved.as_ref().is_none_or(|old| old.groups != saved.groups || old.options != saved.options)
        } else {
            self.saved.as_ref() != Some(&saved)
        };
        self.saved = (dirty || changed).then_some(saved);
        self.edits = Edits::default();
        self.current.rows.clear();
        if self.playlist_id.is_none() {
            let params = json!({"name":self.name});
            return self.call("playlists.create", params, "created");
        }
        if self.plan.add.len() > 250 || !self.plan.replace && !self.plan.add.is_empty() {
            return self.append();
        }
        self.replace()
    }

    fn replace(mut self) -> Reply {
        if !self.plan.replace {
            return self.finish();
        }
        let mut params = json!({"id":self.playlist_id,"revision":self.current.revision});
        let ids = self.saved.as_ref().ok_or("Missing planned tracks.")?;
        params["items"] = Value::Array(self.plan.items(&ids.generated));
        self.plan = Plan::default();
        self.call("playlists.replace", params, "replaced")
    }

    // Large nested replies exceed the Wasm execution budget. Append in bounded
    // chunks before removing anything, then reorder using occurrence IDs.
    fn append(mut self) -> Reply {
        if self.plan.appended == self.plan.add.len() {
            if self.plan.replace {
                return self.read_back();
            }
            return self.finish();
        }
        let ids = &self.saved.as_ref().ok_or("Missing new playlist.")?.generated;
        let items = self.plan.add[self.plan.appended..]
            .iter()
            .take(250)
            .map(|i| json!({"track":{"source":"local","id":ids[*i]}}))
            .collect::<Vec<_>>();
        let mut params = json!({"id":self.playlist_id,"revision":self.current.revision,"offset":self.plan.base+self.plan.appended,"remove":0});
        self.plan.appended += items.len();
        params["items"] = Value::Array(items);
        self.call("playlists.splice", params, "appended")
    }

    fn read_back(self) -> Reply {
        let params = json!({"id":self.playlist_id,"offset":self.plan.base+self.plan.received,"limit":PAGE});
        self.call("playlists.get", params, "read-back")
    }

    fn inserted(mut self, result: &Value) -> Reply {
        if result["offset"] != self.plan.base + self.plan.received
            || result["playlist"]["revision"].as_u64() != self.current.revision
            || result["playlist"]["id"].as_u64() != self.playlist_id
        {
            return Err("The playlist changed during the update. Check your edits.".into());
        }
        let entries = result["entries"].as_array().filter(|v| !v.is_empty()).ok_or("Missing inserted entries.")?;
        let ids = &self.saved.as_ref().ok_or("Missing saved rule.")?.generated;
        let mut slots = self.plan.order.iter_mut().filter(|entry| **entry == 0);
        for row in entries {
            let index = *self.plan.add.get(self.plan.received).ok_or("Unexpected playlist size.")?;
            if row["track"]["source"] != "local" || row["track"]["id"] != ids[index] {
                return Err("Inserted tracks have changed.".into());
            }
            *slots.next().ok_or("Unexpected playlist entry.")? =
                row["entry_id"].as_u64().filter(|n| *n > 0).ok_or("Invalid entry ID.")?;
            self.plan.received += 1;
        }
        if self.plan.received < self.plan.appended { self.read_back() } else { self.replace() }
    }

    fn finish(mut self) -> Reply {
        if self.op == "save" && self.current.name != self.name {
            let params = json!({"id":self.playlist_id,"revision":self.current.revision,"name":self.name});
            return self.call("playlists.rename", params, "renamed");
        }
        if let Some(value) = self.saved.take() {
            let params = json!({"area":"data","key":self.key()?,"if_revision":self.version,"value":value});
            return self.call("storage.set", params, "stored");
        }
        let updated = self.step == "replaced";
        self.next(updated, false)
    }

    fn error(self, error: &Value) -> Reply {
        let message = error["message"].as_str().unwrap_or("Playlist request failed.");
        if self.op == "refresh" {
            if self.step == "entries" && message == "playlist no longer exists" {
                let params = json!({"area":"data","key":self.key()?,"if_revision":self.version});
                return self.call("storage.remove", params, "removed");
            }
            if error["code"] == "stale_revision" && !self.retried && !self.wrote {
                return Self {
                    op: self.op,
                    playlist_id: self.playlist_id,
                    pending: self.pending,
                    updated: self.updated,
                    skipped: self.skipped,
                    retried: true,
                    ..Self::default()
                }
                .read();
            }
            return self.next(false, true);
        }
        match error["code"].as_str() {
            Some("stale_revision") => Err("The playlist changed. Reopen the editor and check your edits.".into()),
            Some("quota_exceeded") => {
                Err("Plugin storage is full. Check the playlist and reduce the match limit.".into())
            }
            _ => Err(message.to_owned()),
        }
    }

    fn resume(mut self, mut result: Value) -> Reply {
        match self.step.as_str() {
            "keys" => {
                let keys = result["keys"].as_array().ok_or("Missing saved playlists.")?;
                self.pending = keys.iter().filter_map(|v| v.as_str()?.strip_prefix("list-")?.parse().ok()).collect();
                self.next(false, false)
            }
            "settings" => {
                self.override_options = result["apply-to-edits"] == true;
                self.options = Some(decode(result)?);
                if self.playlist_id.is_some() { self.read() } else { self.tracks() }
            }
            "read" => {
                self.version = result["revision"].as_u64().ok_or("Missing rule revision.")?;
                if self.version != 0 {
                    self.saved = Some(decode(result["value"].take())?)
                }
                if self.op == "load" {
                    return Ok(json!({"groups":self.saved.map(|r|r.groups).unwrap_or_default()}));
                }
                if self.op == "refresh" {
                    let Some(record) = &self.saved else { return self.next(false, false) };
                    self.groups.clone_from(&record.groups);
                    self.options = Some(record.options.clone());
                } else if !self.override_options
                    && let Some(record) = &self.saved
                {
                    self.options = Some(record.options.clone());
                }
                self.entries()
            }
            "entries" => {
                let id = self.playlist_id.ok_or("Missing playlist ID.")?;
                match self.current.page(id, self.revision, &result) {
                    Ok(false) => self.entries(),
                    Ok(true) => {
                        // Do not carry two copies of every track ID through the scan.
                        if let Some(record) = &mut self.saved
                            && record.generated.len() == self.current.rows.len()
                            && record
                                .generated
                                .iter()
                                .zip(&self.current.rows)
                                .all(|(id, (_, key))| key.as_ref() == Some(id))
                        {
                            record.generated.clear();
                            self.same_order = true;
                            self.edits.excluded.clone_from(&record.excluded);
                            self.edits.skip.clone_from(&record.excluded);
                            self.edits.ordered = record.ordered;
                        } else {
                            self.edits = Edits::detect(&self.current, self.saved.as_ref());
                        }
                        self.tracks()
                    }
                    Err(_) if self.op == "refresh" => self.next(false, true),
                    Err(message) => Err(message),
                }
            }
            "tracks" => {
                let options = self.options.as_ref().ok_or("Missing playlist options.")?;
                self.scan.page(&self.groups, options, &result, &self.edits.skip)?;
                if options.history() && !self.scan.batch.is_empty() {
                    let ids = self.scan.batch.iter().map(|(id, _)| id).collect::<Vec<_>>();
                    let params = json!({"track_ids":ids});
                    return self.call("history.counts", params, "history");
                }
                self.accept(None)
            }
            "history" => self.accept(Some(&result)),
            "read-back" => self.inserted(&result),
            "created" | "appended" | "replaced" | "renamed" => {
                let id = result["id"].as_u64().filter(|n| *n > 0).ok_or("Missing playlist ID.")?;
                if self.playlist_id.is_some_and(|known| known != id) {
                    return Err("Unexpected playlist ID.".into());
                }
                self.wrote = true;
                self.playlist_id = Some(id);
                self.current.name = result["name"].as_str().ok_or("Missing playlist name.")?.into();
                self.current.revision = Some(result["revision"].as_u64().ok_or("Missing revision.")?);
                if matches!(self.step.as_str(), "created" | "appended") {
                    if result["entry_count"] != self.plan.base + self.plan.appended {
                        return Err("Unexpected playlist size.".into());
                    }
                    return self.append();
                }
                self.finish()
            }
            "stored" => self.next(true, false),
            "removed" => self.next(false, false),
            _ => Err("Invalid playlist continuation.".into()),
        }
    }
}

fn handle(request: Request) -> Reply {
    let mut p = request.params;
    if request.method == "resume" {
        let state: Work = decode(p["state"].take())?;
        if !p["error"].is_null() {
            return state.error(&p["error"]);
        }
        return state.resume(p["result"].take());
    }
    if request.method != "interface.call" || p["interface"] != "honeyamp.playlist-rules" {
        return Err("Open Smart playlist in Playlists.".into());
    }
    if p["method"] == "refresh" && p["params"] == json!({}) {
        return Work { op: "refresh".into(), ..Work::default() }.call("storage.list", json!({"area":"data"}), "keys");
    }
    let input = &p["params"];
    if input["op"] != p["method"] {
        return Err("Invalid playlist operation.".into());
    }
    let state = Work {
        op: p["method"].as_str().ok_or("Missing operation.")?.into(),
        name: input["name"].as_str().unwrap_or_default().trim().to_owned(),
        playlist_id: decode(input["playlist_id"].clone())?,
        revision: decode(input["revision"].clone())?,
        groups: decode(input["groups"].clone())?,
        ..Work::default()
    };
    match state.op.as_str() {
        "load" => state.read(),
        "save" | "preview" => {
            if state.name.is_empty() {
                return Err("Enter a playlist name.".into());
            }
            if state.playlist_id.is_some() != state.revision.is_some() {
                return Err("Missing playlist revision.".into());
            }
            Filter::compile(&state.groups)?;
            state.call("settings.get", json!({}), "settings")
        }
        _ => Err("Unknown playlist operation.".into()),
    }
}
