//! Persist the generated part only. Other occurrences belong to the listener.
use crate::rules::{Groups, Options};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Serialize, Deserialize, PartialEq)]
pub struct Saved {
    pub groups: Groups,
    pub options: Options,
    pub generated: Vec<String>,
    pub excluded: BTreeSet<String>,
    pub ordered: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Current {
    pub name: String,
    pub revision: Option<u64>,
    pub rows: Vec<(u64, Option<String>)>,
}

impl Current {
    pub fn page(&mut self, id: u64, expected: Option<u64>, result: &Value) -> Result<bool, String> {
        let list = &result["playlist"];
        let revision = list["revision"].as_u64().ok_or("Missing playlist revision.")?;
        let total = list["entry_count"].as_u64().ok_or("Missing playlist size.")? as usize;
        if list["id"] != id
            || result["offset"] != self.rows.len()
            || expected.or(self.revision).is_some_and(|r| r != revision)
        {
            return Err("The playlist changed. Reopen the editor.".into());
        }
        self.revision = Some(revision);
        self.name = list["name"].as_str().ok_or("Missing playlist name.")?.into();
        let rows = result["entries"].as_array().ok_or("Missing playlist entries.")?;
        if total > 10000 || self.rows.len() + rows.len() > total || (rows.is_empty() && self.rows.len() < total) {
            return Err("Cannot safely read this playlist. Try a smaller list.".into());
        }
        for row in rows {
            let track = &row["track"];
            let local = if track["source"] == "local" {
                Some(track["id"].as_str().ok_or("Missing track ID.")?.to_owned())
            } else {
                None
            };
            self.rows.push((row["entry_id"].as_u64().ok_or("Missing entry ID.")?, local));
        }
        Ok(self.rows.len() == total)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Edits {
    pub excluded: BTreeSet<String>,
    pub ordered: bool,
    pub pins: BTreeSet<u64>,
    pub skip: BTreeSet<String>,
    pub previous: Option<Vec<usize>>,
}

impl Edits {
    pub fn detect(current: &Current, old: Option<&Saved>) -> Self {
        let mut edits = Self::default();
        let mut generated = HashSet::new();
        if let Some(record) = old {
            generated.extend(record.generated.iter().map(String::as_str));
            edits.excluded.clone_from(&record.excluded);
            edits.ordered = record.ordered;
        }
        let mut counts = HashMap::new();
        for (index, (_, key)) in current.rows.iter().enumerate() {
            if let Some(id) = key {
                counts.entry(id.as_str()).and_modify(|slot| *slot = None).or_insert(Some(index));
            }
        }
        // Never guess which of two identical occurrences the listener added.
        let mut kept = Vec::new();
        for (entry, key) in &current.rows {
            if let Some(id) = key {
                if generated.contains(id.as_str()) && counts.get(id.as_str()).is_some_and(Option::is_some) {
                    kept.push(id);
                    continue;
                }
                edits.skip.insert(id.clone());
            }
            edits.pins.insert(*entry);
        }
        if let Some(record) = old {
            for id in &record.generated {
                if !counts.contains_key(id.as_str()) {
                    edits.excluded.insert(id.clone());
                }
            }
            let expected = record.generated.iter().filter(|id| counts.get(id.as_str()).is_some_and(Option::is_some));
            edits.ordered |= expected.ne(kept);
            if edits.ordered == record.ordered && edits.excluded == record.excluded {
                // Keep positions instead of another copy of all IDs in Wasm continuations.
                edits.previous = record.generated.iter().map(|id| counts.get(id.as_str()).copied().flatten()).collect();
            }
        }
        edits.skip.extend(edits.excluded.iter().cloned());
        edits
    }

    pub fn plan(&self, current: &Current, generated: &[String]) -> Plan {
        let existing: HashMap<_, _> =
            current.rows.iter().filter_map(|(entry, id)| Some((id.as_deref()?, *entry))).collect();
        let mut plan = Plan::default();
        let preserve = self.ordered || !self.pins.is_empty();
        if preserve {
            let wanted: HashSet<_> = generated.iter().collect();
            for (entry, id) in &current.rows {
                if self.pins.contains(entry) || id.as_ref().is_some_and(|key| wanted.contains(key)) {
                    plan.order.push(Some(*entry));
                }
            }
        }
        for (index, id) in generated.iter().enumerate() {
            if let Some(entry) = existing.get(id.as_str()) {
                if !preserve {
                    plan.order.push(Some(*entry))
                }
            } else {
                plan.order.push(None);
                plan.add.push(index);
            }
        }
        plan
    }
}

// None consumes the next index in add. Entry ID zero is a valid occurrence.
#[derive(Default, Serialize, Deserialize)]
pub struct Plan {
    pub order: Vec<Option<u64>>,
    pub add: Vec<usize>,
    pub offset: usize,
}

impl Plan {
    pub fn batch(&mut self, ids: &[String]) -> Value {
        let offset = self.offset;
        let mut added = 0;
        let items: Vec<_> = self
            .order
            .drain(..self.order.len().min(250))
            .map(|entry| {
                if let Some(entry) = entry {
                    json!({"entry_id":entry})
                } else {
                    let index = self.add[added];
                    added += 1;
                    json!({"track":{"source":"local","id":ids[index]}})
                }
            })
            .collect();
        self.add.drain(..added);
        self.offset += items.len();
        json!({"offset":offset,"items":items})
    }
}
