use crate::rules::{Rule, Stats, Track};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize, Deserialize)]
pub struct History {
    pub current: Option<(String, u64)>,
    pub sequence: u64,
    pub tracks: BTreeMap<String, Stats>,
}

impl History {
    pub fn observe(&mut self, session: String, entry: u64, state: &Value) -> bool {
        let current = &state["current"];
        if state["playback"] != "playing" || current["entry_id"] != entry || current["source"] != "local" {
            return false;
        }
        let Some(id) = current["id"].as_str() else { return false };
        let identity = Some((session, entry));
        if self.current == identity {
            return false;
        }
        self.current = identity;
        self.sequence += 1;
        let stats = self.tracks.entry(id.to_owned()).or_default();
        stats.count += 1;
        stats.last = self.sequence;
        true
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Scan {
    pub albums: bool,
    pub offset: usize,
    total: Option<usize>,
    metadata: BTreeMap<String, (Option<u64>, String)>,
    pub best: Vec<Track>,
    pub complete: bool,
}

impl Scan {
    pub fn new(albums: bool) -> Self {
        Self { albums, ..Self::default() }
    }
    pub fn request(&self) -> (&'static str, Value) {
        (if self.albums { "library.albums" } else { "library.tracks" }, json!({"offset":self.offset,"limit":500}))
    }
    pub fn page(&mut self, rule: &Rule, history: &History, result: &Value) -> Result<(), String> {
        let total = result["total"].as_u64().ok_or("Missing library size.")? as usize;
        let rows = result["items"].as_array().ok_or("Missing library page.")?;
        if self.total.is_some_and(|n| n != total)
            || result["offset"] != self.offset
            || self.offset + rows.len() > total
            || (rows.is_empty() && self.offset < total)
        {
            return Err("Library changed during the scan. Refresh again.".into());
        }
        self.total = Some(total);
        let filter = rule.parse()?;
        let need_albums = rule.albums();
        for row in rows {
            if row["source"] != "local" {
                return Err("Expected a local library item.".into());
            }
            if self.albums {
                let id = row["id"].as_str().ok_or("Missing album ID.")?;
                self.metadata.insert(
                    id.to_owned(),
                    (row["year"].as_u64(), row["artist"].as_str().unwrap_or_default().to_lowercase()),
                );
            } else {
                let mut track: Track =
                    serde_json::from_value(row.clone()).map_err(|e| format!("Invalid track: {e}"))?;
                track.index = self.offset;
                track.title = track.title.to_lowercase();
                track.artist = track.artist.to_lowercase();
                track.album = track.album.to_lowercase();
                track.stats = history.tracks.get(&track.id).copied().unwrap_or_default();
                if need_albums {
                    let meta = self.metadata.get(&track.album_id).ok_or("Album changed. Refresh again.")?;
                    track.year = meta.0;
                    track.albumartist.clone_from(&meta.1);
                }
                if track.matches(&filter) {
                    self.best.push(track)
                }
            }
            self.offset += 1;
        }
        self.best.sort_by(|a, b| rule.compare(a, b));
        let mut ids = BTreeSet::new();
        self.best.retain(|t| ids.insert(t.id.clone()));
        self.best.truncate(rule.limit);
        if self.offset == total {
            if self.albums {
                self.albums = false;
                self.offset = 0;
                self.total = None
            } else {
                self.complete = true;
                self.metadata.clear()
            }
        }
        Ok(())
    }
}
