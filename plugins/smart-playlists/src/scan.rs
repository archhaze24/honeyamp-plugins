use crate::rules::{Filter, Groups, Options};
use crate::storage::Edits;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MAX: usize = 5000;
type Hit = (String, u64);

#[derive(Default, Serialize, Deserialize)]
pub struct Scan {
    pub offset: usize,
    pub total: Option<usize>,
    pub best: Vec<String>,
    pub ranks: Vec<u64>,
    pub batch: Vec<Hit>,
}

impl Scan {
    pub fn page(&mut self, groups: &Groups, options: &Options, result: &Value, edits: &Edits) -> Result<(), String> {
        let filter = Filter::compile(groups)?;
        let rows = result["items"].as_array().ok_or("Missing library page.")?;
        let total = result["total"].as_u64().and_then(|n| usize::try_from(n).ok()).ok_or("Missing library size.")?;
        if self.total.is_some_and(|old| old != total)
            || result["offset"] != self.offset
            || self.offset + rows.len() > total
            || (rows.is_empty() && self.offset < total)
        {
            return Err("The library changed. Try again after the scan.".into());
        }
        self.total = Some(total);
        for row in rows {
            let rank = options.rank(row, self.offset as u64);
            self.offset += 1;
            if row["source"] != "local" {
                return Err("Expected local tracks.".into());
            }
            if !filter.matches(row) {
                continue;
            }
            let id = row["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 48).ok_or("Invalid track ID.")?;
            if edits.skip.binary_search_by(|key| key.as_str().cmp(id)).is_err() && !edits.excluded.contains(id) {
                self.batch.push((id.into(), rank));
            }
        }
        Ok(())
    }

    pub fn accept(&mut self, options: &Options, stats: Option<&Value>) -> Result<(), String> {
        if let Some(result) = stats {
            let rows = result["counts"].as_array().ok_or("Missing play counts.")?;
            if rows.len() != self.batch.len() {
                return Err("Incomplete play counts.".into());
            }
            let mut hits = Vec::new();
            for ((id, rank), row) in self.batch.drain(..).zip(rows) {
                if row["track_id"] != id {
                    return Err("Unexpected play count order.".into());
                }
                if let Some(key) = options.play_rank(row, rank)? {
                    hits.push((id, key))
                }
            }
            self.batch = hits;
        }
        if self.batch.is_empty() {
            return Ok(());
        }
        let mut seen: std::collections::HashSet<&str> = self.best.iter().map(String::as_str).collect();
        let fresh: Vec<bool> = self.batch.iter().map(|(id, _)| seen.insert(id)).collect();
        drop(seen);
        for ((id, rank), unique) in self.batch.drain(..).zip(fresh) {
            if unique {
                self.best.push(id);
                if options.order != "Library" {
                    self.ranks.push(rank)
                }
            }
        }
        // Stable ties retain the library order, including across page boundaries.
        if options.order != "Library" {
            let mut rows: Vec<_> = self.best.drain(..).zip(self.ranks.drain(..)).collect();
            rows.sort_by_key(|h| h.1);
            (self.best, self.ranks) = rows.into_iter().unzip();
        }
        if options.limit > 0 {
            self.best.truncate(options.limit);
            self.ranks.truncate(options.limit)
        }
        if self.best.len() > MAX {
            return Err("More than 5000 matches. Narrow the filter or set a match limit.".into());
        }
        Ok(())
    }
}
