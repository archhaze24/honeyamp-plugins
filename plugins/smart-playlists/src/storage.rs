//! Persist the generated part only. Other occurrences belong to the listener.
use crate::rules::{Filter, Groups, Options};
use crate::scan::MAX;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub groups: Groups,
    pub options: Options,
    pub generated: Vec<String>,
    pub excluded: BTreeSet<String>,
    pub ordered: bool,
}

impl Saved {
    pub fn validate(&self) -> Result<(), String> {
        Filter::compile(&self.groups)?;
        let mut seen = HashSet::new();
        if self.options.limit > MAX
            || !matches!(self.options.plays.as_str(), "Any" | "Played" | "Unplayed")
            || !matches!(
                self.options.order.as_str(),
                "Library"
                    | "Newest year"
                    | "Oldest year"
                    | "Shortest"
                    | "Longest"
                    | "Most plays"
                    | "Fewest plays"
                    | "Last played"
            )
            || self.generated.len() > MAX
            || self.generated.iter().chain(&self.excluded).any(|id| id.is_empty() || id.len() > 48 || !seen.insert(id))
        {
            return Err("Cannot read the saved rule. Keep the original playlist and create a new one.".into());
        }
        Ok(())
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Current {
    pub total: Option<usize>,
    pub revision: Option<u64>,
    // Parallel arrays avoid allocating a JSON array per row on every Wasm call.
    pub entries: Vec<u64>,
    pub keys: Vec<Option<String>>,
}

impl Current {
    pub fn page(&mut self, id: u64, expected: Option<u64>, result: &Value) -> Result<bool, String> {
        let list = &result["playlist"];
        let revision = list["revision"].as_u64().ok_or("Missing playlist revision.")?;
        let total =
            list["entry_count"].as_u64().and_then(|n| usize::try_from(n).ok()).ok_or("Missing playlist size.")?;
        if list["id"] != id
            || result["offset"] != self.entries.len()
            || self.total.is_some_and(|size| size != total)
            || expected.or(self.revision).is_some_and(|r| r != revision)
        {
            return Err("The playlist changed. Reopen the editor.".into());
        }
        self.revision = Some(revision);
        self.total = Some(total);
        let rows = result["entries"].as_array().ok_or("Missing playlist entries.")?;
        if total > 10000 || self.entries.len() + rows.len() > total || (rows.is_empty() && self.entries.len() < total) {
            return Err("Cannot safely read this playlist. Try a smaller list.".into());
        }
        for row in rows {
            let track = &row["track"];
            let local = match track["source"].as_str() {
                Some("local") => {
                    Some(track["id"].as_str().filter(|s| !s.is_empty()).ok_or("Missing track ID.")?.to_owned())
                }
                Some("provider") => None,
                _ => return Err("Cannot read a track in this playlist. Reopen the editor.".into()),
            };
            self.entries.push(row["entry_id"].as_u64().ok_or("Missing entry ID.")?);
            self.keys.push(local);
        }
        if self.entries.len() != total {
            return Ok(false);
        }
        let mut seen = HashSet::new();
        if self.entries.iter().any(|entry| !seen.insert(*entry)) {
            return Err("The playlist changed. Reopen the editor.".into());
        }
        Ok(true)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Edits {
    pub excluded: BTreeSet<String>,
    pub ordered: bool,
    pub manual: usize,
    pub skip: Vec<String>,
    pub previous: Option<Vec<usize>>,
}

impl Edits {
    // Move manual keys to a sorted lookup table. A row without a key now
    // means "keep this occurrence", including tracks from other providers.
    pub fn detect(current: &mut Current, old: Option<&Saved>) -> Self {
        let mut edits = Self::default();
        if let Some(record) = old {
            edits.excluded.clone_from(&record.excluded);
            let generated: HashMap<_, _> =
                record.generated.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
            // Count occurrences by the old rule's index. Only a unique match
            // can still belong to the rule. Keep every duplicate manually.
            let mut positions = vec![None; record.generated.len()];
            let mut duplicates = vec![false; record.generated.len()];
            for (index, key) in current.keys.iter().enumerate() {
                if let Some(slot) = key.as_deref().and_then(|id| generated.get(id)) {
                    duplicates[*slot] |= positions[*slot].replace(index).is_some();
                }
            }
            let mut previous = None;
            let mut keep = vec![false; current.keys.len()];
            edits.ordered = record.ordered;
            for (slot, position) in positions.iter_mut().enumerate() {
                if duplicates[slot] {
                    *position = None;
                } else if let Some(index) = *position {
                    keep[index] = true;
                    edits.ordered |= previous.is_some_and(|last| last > index);
                    previous = Some(index);
                } else {
                    edits.excluded.insert(record.generated[slot].clone());
                }
            }
            if edits.ordered == record.ordered && edits.excluded == record.excluded {
                edits.previous = positions.into_iter().collect();
            }
            for (key, generated) in current.keys.iter_mut().zip(keep) {
                if !generated {
                    edits.manual += 1;
                    edits.skip.extend(key.take());
                }
            }
        } else {
            edits.manual = current.keys.len();
            edits.skip.extend(current.keys.iter_mut().filter_map(Option::take));
        }
        edits.skip.sort_unstable();
        edits.skip.dedup();
        edits
    }

    pub fn plan(&self, current: &Current, generated: &[String]) -> Plan {
        let existing: HashMap<_, _> = current
            .entries
            .iter()
            .zip(&current.keys)
            .filter_map(|(entry, id)| Some((id.as_deref()?, *entry)))
            .collect();
        let mut plan = Plan::default();
        let preserve = self.ordered || self.manual > 0;
        if preserve {
            let wanted: HashSet<_> = generated.iter().collect();
            for (entry, id) in current.entries.iter().zip(&current.keys) {
                if id.as_ref().is_none_or(|key| wanted.contains(key)) {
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
