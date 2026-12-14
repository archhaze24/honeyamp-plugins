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
        for (_, key) in &current.rows {
            if let Some(id) = key {
                *counts.entry(id.as_str()).or_insert(0) += 1
            }
        }
        // Never guess which of two identical occurrences the listener added.
        let mut kept = Vec::new();
        for (entry, key) in &current.rows {
            if let Some(id) = key {
                if generated.contains(id.as_str()) && counts.get(id.as_str()) == Some(&1) {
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
            let expected = record.generated.iter().filter(|id| counts.get(id.as_str()) == Some(&1));
            edits.ordered |= expected.ne(kept);
        }
        edits.skip.extend(edits.excluded.iter().cloned());
        edits
    }

    pub fn plan(&self, current: &Current, generated: &[String]) -> Plan {
        if current.rows.len() == generated.len()
            && current.rows.iter().zip(generated).all(|((_, key), id)| key.as_ref() == Some(id))
        {
            return Plan::default();
        }
        let existing: HashMap<_, _> =
            current.rows.iter().filter_map(|(entry, id)| Some((id.as_deref()?, *entry))).collect();
        let mut plan = Plan::default();
        let preserve = self.ordered || !self.pins.is_empty();
        if preserve {
            let wanted: HashSet<_> = generated.iter().collect();
            for (entry, id) in &current.rows {
                if self.pins.contains(entry) || id.as_ref().is_some_and(|key| wanted.contains(key)) {
                    plan.order.push(*entry);
                }
            }
        }
        for (index, id) in generated.iter().enumerate() {
            if let Some(entry) = existing.get(id.as_str()) {
                if !preserve {
                    plan.order.push(*entry)
                }
            } else {
                plan.order.push(0);
                plan.add.push(index);
            }
        }
        let prefix = plan.order.len() == current.rows.len() + plan.add.len()
            && plan.order.iter().zip(&current.rows).all(|(item, (entry, _))| item == entry);
        if prefix {
            plan.order.clear()
        } else {
            plan.replace = true
        }
        plan
    }
}

// Positive IDs keep a particular occurrence. Zero marks the next new track.
#[derive(Default, Serialize, Deserialize)]
pub struct Plan {
    pub replace: bool,
    pub order: Vec<u64>,
    pub add: Vec<usize>,
    pub base: usize,
    pub appended: usize,
    pub received: usize,
}

impl Plan {
    pub fn items(&self, ids: &[String]) -> Vec<Value> {
        let mut add = self.add.iter();
        self.order
            .iter()
            .map(|entry| {
                if *entry == 0 {
                    json!({"track":{"source":"local","id":ids[*add.next().expect("planned track")]}})
                } else {
                    json!({"entry_id":entry})
                }
            })
            .collect()
    }
}
