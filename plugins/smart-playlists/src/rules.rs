use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    pub name: String,
    pub filter: String,
    pub sort: String,
    pub limit: usize,
}

#[derive(Debug)]
pub struct Condition<'a> {
    field: &'a str,
    op: &'a str,
    value: String,
}

pub type Filter<'a> = Vec<Vec<Condition<'a>>>;

impl Rule {
    pub fn read(settings: &Value, slot: u8) -> Result<Self, String> {
        let get = |key: &str| &settings[format!("mix{slot}-{key}")];
        let text = |key: &str| get(key).as_str().unwrap_or_default().trim().to_owned();
        let rule = Self {
            name: text("name"),
            filter: text("rule"),
            sort: text("sort"),
            limit: get("limit").as_u64().unwrap_or_default() as usize,
        };
        if rule.name.is_empty() || !(1..=1000).contains(&rule.limit) {
            return Err("Set a name and a limit from 1 to 1000.".into());
        }
        rule.parse()?;
        if settings["history"] != true && rule.uses_history() {
            return Err("Turn on Remember track starts to use playback counts.".into());
        }
        Ok(rule)
    }

    pub fn parse(&self) -> Result<Filter<'_>, String> {
        if self.filter == "*" {
            return Ok(vec![vec![]]);
        }
        self.filter
            .split('|')
            .map(|group| {
                group
                    .split('&')
                    .map(|expr| {
                        let expr = expr.trim();
                        let index = expr.find(['=', '~', '!', '<', '>']).ok_or_else(|| {
                            format!("Expected a condition like artist~Miles or seconds<240. Check '{expr}'.")
                        })?;
                        let (field, rest) = expr.split_at(index);
                        let field = field.trim();
                        let op = ["!=", "!~", "<=", ">=", "=", "~", "<", ">"]
                            .into_iter()
                            .find(|op| rest.starts_with(op))
                            .ok_or("Unknown operator.")?;
                        let value = rest[op.len()..].trim().to_lowercase();
                        let valid = match field {
                            "artist" | "album" | "title" | "albumartist" => {
                                matches!(op, "=" | "!=" | "~" | "!~") && !value.is_empty()
                            }
                            "seconds" | "disc" | "number" | "year" | "starts" => {
                                !op.contains('~') && value.parse::<u64>().is_ok()
                            }
                            _ => false,
                        };
                        if !valid {
                            return Err(format!("Invalid condition '{expr}'. Try title~Blue or year>=2000."));
                        }
                        Ok(Condition { field, op, value })
                    })
                    .collect()
            })
            .collect()
    }

    pub fn uses_history(&self) -> bool {
        self.sort.contains("start") || self.parse().is_ok_and(|f| f.iter().flatten().any(|c| c.field == "starts"))
    }

    pub fn albums(&self) -> bool {
        matches!(self.sort.as_str(), "Newest" | "Oldest")
            || self.parse().is_ok_and(|f| f.iter().flatten().any(|c| matches!(c.field, "year" | "albumartist")))
    }

    pub fn compare(&self, a: &Track, b: &Track) -> Ordering {
        let order = match self.sort.as_str() {
            "Library" => a.index.cmp(&b.index),
            "Artist" => a.artist.cmp(&b.artist),
            "Title" => a.title.cmp(&b.title),
            "Newest" => b.year.cmp(&a.year),
            "Oldest" => a.year.is_none().cmp(&b.year.is_none()).then(a.year.cmp(&b.year)),
            "Shortest" => a.duration_ms.cmp(&b.duration_ms),
            "Longest" => b.duration_ms.cmp(&a.duration_ms),
            "Most starts" => b.stats.count.cmp(&a.stats.count),
            "Fewest starts" => a.stats.count.cmp(&b.stats.count),
            "Last started" => b.stats.last.cmp(&a.stats.last),
            _ => Ordering::Equal,
        };
        order.then_with(|| {
            (&a.album, &a.album_id, a.disc, a.number, &a.title, &a.id).cmp(&(
                &b.album,
                &b.album_id,
                b.disc,
                b.number,
                &b.title,
                &b.id,
            ))
        })
    }
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Stats {
    pub count: u64,
    pub last: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub album_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub number: Option<u64>,
    pub disc: Option<u64>,
    pub duration_ms: u64,
    #[serde(default)]
    pub year: Option<u64>,
    #[serde(default)]
    pub albumartist: String,
    #[serde(default)]
    pub stats: Stats,
    #[serde(default)]
    pub index: usize,
}

impl Track {
    pub fn matches(&self, filter: &Filter<'_>) -> bool {
        filter.iter().any(|group| {
            group.iter().all(|c| {
                let text = match c.field {
                    "artist" => Some(&self.artist),
                    "title" => Some(&self.title),
                    "album" => Some(&self.album),
                    "albumartist" => Some(&self.albumartist),
                    _ => None,
                };
                if let Some(text) = text {
                    return match c.op {
                        "=" => text == &c.value,
                        "!=" => text != &c.value,
                        "~" => text.contains(&c.value),
                        _ => !text.contains(&c.value),
                    };
                }
                let number = match c.field {
                    "disc" => self.disc,
                    "number" => self.number,
                    "year" => self.year,
                    "starts" => Some(self.stats.count),
                    _ => Some(self.duration_ms / 1000),
                };
                let target = c.value.parse::<u64>().expect("validated number");
                number.is_some_and(|n| match c.op {
                    "=" => n == target,
                    "!=" => n != target,
                    "<" => n < target,
                    "<=" => n <= target,
                    ">" => n > target,
                    _ => n >= target,
                })
            })
        })
    }
}
