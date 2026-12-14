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

    fn read(self) -> Reply {
        let id = self.playlist_id.ok_or("Missing playlist ID.")?;
        self.call("playlists.rule", json!({"id":id}), "read")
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
        self.scan.accept(options, stats)?;
        let full = options.order == "Library" && options.limit > 0 && self.scan.best.len() == options.limit;
        if !full && self.scan.total != Some(self.scan.offset) {
            return self.tracks();
        }
        if self.op == "refresh" && self.scan.offset == 0 {
            return Ok(json!({}));
        }
        if self.scan.best.len() + self.edits.pins.len() > 10_000 {
            return Err("Over 10,000 tracks including manual additions. Lower the match limit.".into());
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
        if self.op == "refresh"
            && self.same_order
            && generated.iter().zip(&self.current.rows).all(|(id, (_, key))| key.as_ref() == Some(id))
            && generated.len() == self.current.rows.len()
        {
            return Ok(json!({}));
        }
        self.plan = self.edits.plan(&self.current, &generated);
        let saved = Saved {
            groups: std::mem::take(&mut self.groups),
            options: self.options.take().ok_or("Missing options.")?,
            generated,
            excluded: std::mem::take(&mut self.edits.excluded),
            ordered: self.edits.ordered,
        };
        if self.op == "refresh"
            && self.edits.previous.as_ref().is_some_and(|indices| {
                indices.iter().map(|&i| self.current.rows[i].1.as_ref()).eq(saved.generated.iter().map(Some))
            })
            && self.plan.order.iter().copied().eq(self.current.rows.iter().map(|(entry, _)| Some(*entry)))
        {
            return Ok(json!({}));
        }
        self.saved = Some(saved);
        self.edits = Edits::default();
        self.current.rows.clear();
        self.stage()
    }

    fn stage(mut self) -> Reply {
        let saved = self.saved.as_ref().ok_or("Rule unavailable. Nothing saved. Reopen the playlist.")?;
        if self.plan.order.is_empty() {
            return Ok(json!({"commit":{"count":self.plan.offset,"value":saved}}));
        }
        let params = self.plan.batch(&saved.generated);
        self.call("playlists.stage", params, "staged")
    }

    fn resume(mut self, mut result: Value) -> Reply {
        match self.step.as_str() {
            "settings" => {
                self.override_options = result["apply-to-edits"] == true;
                self.options = Some(decode(result)?);
                if self.playlist_id.is_some() { self.read() } else { self.tracks() }
            }
            "read" if result["revision"] == 0 && self.op != "refresh" => {
                let key = format!("list-{}", self.playlist_id.ok_or("Missing playlist ID.")?);
                self.call("storage.get", json!({"area":"data","key":key}), "legacy")
            }
            "read" | "legacy" => {
                if result["revision"].as_u64().ok_or("Missing rule revision.")? != 0 {
                    self.saved = Some(decode(result["value"].take())?)
                }
                if self.op == "load" {
                    return Ok(json!({"groups":self.saved.map(|r|r.groups).unwrap_or_default()}));
                }
                if self.op == "refresh" {
                    let Some(record) = &self.saved else { return Ok(json!({})) };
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
                        if let Some(record) = &self.saved
                            && record.generated.len() == self.current.rows.len()
                            && record
                                .generated
                                .iter()
                                .zip(&self.current.rows)
                                .all(|(id, (_, key))| key.as_ref() == Some(id))
                        {
                            self.same_order = true;
                            self.edits.excluded.clone_from(&record.excluded);
                            self.edits.skip.clone_from(&record.excluded);
                            self.edits.ordered = record.ordered;
                        } else {
                            self.edits = Edits::detect(&self.current, self.saved.as_ref());
                        }
                        self.saved = None;
                        self.tracks()
                    }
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
            "staged" => {
                if result["count"] != self.plan.offset {
                    return Err("Incomplete playlist. Nothing saved. Reopen and try again.".into());
                }
                self.stage()
            }
            _ => Err("Invalid playlist continuation.".into()),
        }
    }
}

fn handle(request: Request) -> Reply {
    let mut p = request.params;
    if request.method == "resume" {
        let state: Work = decode(p["state"].take())?;
        if !p["error"].is_null() {
            return Err(p["error"]["message"].as_str().unwrap_or("Playlist request failed.").to_owned());
        }
        return state.resume(p["result"].take());
    }
    if request.method != "interface.call" || p["interface"] != "honeyamp.playlist-rules" {
        return Err("Open Smart playlist in Playlists.".into());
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
        groups: if input["op"] == "refresh" { vec![] } else { decode(input["groups"].clone())? },
        ..Work::default()
    };
    match state.op.as_str() {
        "load" | "refresh" => state.read(),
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
