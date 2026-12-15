use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Groups = Vec<Vec<Condition>>;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    field: String,
    operator: String,
    value: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub order: String,
    pub limit: usize,
    pub plays: String,
}

impl Options {
    pub fn history(&self) -> bool {
        self.plays != "Any" || matches!(self.order.as_str(), "Most plays" | "Fewest plays" | "Last played")
    }

    pub fn rank(&self, row: &Value, position: u64) -> u64 {
        match self.order.as_str() {
            "Newest year" => u64::MAX - row["year"].as_u64().unwrap_or_default(),
            "Oldest year" => row["year"].as_u64().unwrap_or(u64::MAX),
            "Shortest" => row["duration_ms"].as_u64().unwrap_or(u64::MAX),
            "Longest" => u64::MAX - row["duration_ms"].as_u64().unwrap_or_default(),
            _ => position,
        }
    }

    pub fn play_rank(&self, stats: &Value, rank: u64) -> Result<Option<u64>, String> {
        let count = stats["count"].as_u64().ok_or("Missing play count.")?;
        if (self.plays == "Played" && count == 0) || (self.plays == "Unplayed" && count > 0) {
            return Ok(None);
        }
        Ok(Some(match self.order.as_str() {
            "Most plays" => u64::MAX - count,
            "Fewest plays" => count,
            "Last played" => u64::MAX - stats["last_played_ms"].as_u64().unwrap_or_default(),
            _ => rank,
        }))
    }
}

pub struct Filter<'a>(Vec<Vec<Predicate<'a>>>);
struct Predicate<'a> {
    field: &'a str,
    operator: &'a str,
    text: String,
    number: Option<u64>,
}

impl<'a> Filter<'a> {
    pub fn compile(groups: &'a Groups) -> Result<Self, String> {
        if groups.is_empty() || groups.iter().any(Vec::is_empty) {
            return Err("Add a condition to each group.".into());
        }
        let mut compiled = Vec::new();
        for group in groups {
            let mut terms = Vec::new();
            for c in group {
                let field = c.field.as_str();
                let operator = c.operator.as_str();
                let text = c.value.trim().to_lowercase();
                if text.is_empty() {
                    return Err("Enter a value for each condition.".into());
                }
                let number = match field {
                    "year" | "seconds" if matches!(operator, "=" | "!=" | "<" | ">") => {
                        Some(text.parse::<u64>().map_err(|_| format!("Enter a whole number for {field}."))?)
                    }
                    "artist" | "album" | "title" | "genre" if matches!(operator, "contains" | "=" | "!=") => None,
                    _ => return Err("Unsupported field or comparison.".into()),
                };
                terms.push(Predicate { field, operator, text, number });
            }
            compiled.push(terms);
        }
        Ok(Self(compiled))
    }

    pub fn matches(&self, row: &Value) -> bool {
        self.0.iter().any(|g| g.iter().all(|term| term.matches(row)))
    }
}

impl Predicate<'_> {
    fn matches(&self, row: &Value) -> bool {
        if let Some(target) = self.number {
            let value = if self.field == "seconds" {
                row["duration_ms"].as_u64().map(|n| n / 1000)
            } else {
                row["year"].as_u64()
            };
            return value.is_some_and(|n| match self.operator {
                "=" => n == target,
                "!=" => n != target,
                "<" => n < target,
                _ => n > target,
            });
        }
        let matches = |s: &str| {
            if self.operator == "contains" {
                s.to_lowercase().contains(&self.text)
            } else {
                s.to_lowercase() == self.text
            }
        };
        let found = if self.field == "genre" {
            row["genres"].as_array().is_some_and(|genres| genres.iter().filter_map(Value::as_str).any(matches))
        } else {
            row[self.field].as_str().is_some_and(matches)
        };
        found != (self.operator == "!=")
    }
}
