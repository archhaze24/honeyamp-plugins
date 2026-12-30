use crate::{Link, Reply, Value, empty, json, link::text};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const BAD_DATA: &str = "Could not read the YouTube Music list. No changes were saved.";
const FULL: &str = "The imported list can hold up to 1,000 songs and 240 KiB of text.";
const PAGE: usize = 100;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    id: String,
    title: String,
    subtitle: String,
}

impl Entry {
    pub fn new(link: Link<'_>, title: &str, subtitle: &str) -> Result<Self, &'static str> {
        if !text(title, 512) {
            return Err("Enter a name on one line, up to 512 bytes.");
        }
        if !text(subtitle, 512) {
            return Err("Shorten the artist and album to 512 bytes in total.");
        }
        Ok(Self { id: link.id(), title: title.trim().into(), subtitle: subtitle.trim().into() })
    }

    pub fn item(&self) -> Reply {
        let link = Link::from_id(&self.id)?;
        Ok(json!({"id":self.id,"kind":link.kind(),"title":self.title,"subtitle":self.subtitle}))
    }

    fn matches(&self, query: &str) -> bool {
        self.title.to_lowercase().contains(query) || self.subtitle.to_lowercase().contains(query)
    }
}

pub fn read(key: &str, state: Value) -> Value {
    json!({"$call":{"method":"storage.get","params":{"area":"data","key":key},"state":state,"on_error":true}})
}

fn write(key: &str, entries: &[Entry], revision: &Value, response: Value) -> Reply {
    let revision = revision.as_u64().ok_or(BAD_DATA)?;
    Ok(json!({"$call":{"method":"storage.set","on_error":true,
        "params":{"area":"data","key":key,"value":entries,"if_revision":revision},
        "state":{"op":"write","response":response}}}))
}

fn entries(value: Value) -> Result<Vec<Entry>, &'static str> {
    if value.is_null() {
        return Ok(Vec::new());
    }
    serde_json::from_value(value).map_err(|_| BAD_DATA)
}

pub fn import(songs: &Value) -> Reply {
    let songs = songs.as_array().filter(|s| (1..=PAGE).contains(&s.len())).ok_or("Send 1 to 100 songs per request.")?;
    let mut batch = Vec::with_capacity(songs.len());
    for (index, row) in songs.iter().enumerate() {
        let link = Link::song(row["video"].as_str().unwrap_or_default())
            .map_err(|_| format!("Song {} in this batch needs an 11-character Video ID.", index + 1))?;
        let title = row["title"].as_str().unwrap_or_default();
        let artist = row["artist"].as_str().unwrap_or_default().trim();
        let album = row["album"].as_str().unwrap_or_default().trim();
        let subtitle = match (artist, album) {
            ("", "") => "YouTube Music".into(),
            ("", s) | (s, "") => s.into(),
            (a, b) => format!("{a} · {b}"),
        };
        batch.push(Entry::new(link, title, &subtitle)?);
    }
    Ok(read("songs", json!({"op":"import","batch":batch})))
}

fn merge(mut songs: Vec<Entry>, batch: Vec<Entry>, revision: &Value) -> Reply {
    let mut by_id: HashMap<_, _> = songs.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
    for entry in batch {
        if let Some(&i) = by_id.get(&entry.id) {
            songs[i] = entry;
        } else {
            by_id.insert(entry.id.clone(), songs.len());
            songs.push(entry);
        }
    }
    if songs.len() > 1000 || serde_json::to_vec(&songs).map_err(|_| BAD_DATA)?.len() > 240 * 1024 {
        return Err(FULL.into());
    }
    write("songs", &songs, revision, json!({"count":songs.len()}))
}

fn toggle(mut saved: Vec<Entry>, entry: Entry, revision: &Value) -> Reply {
    let message = if let Some(i) = saved.iter().position(|s| s.id == entry.id) {
        saved.remove(i);
        "Bookmark removed."
    } else {
        if saved.len() >= PAGE {
            return Err("Remove a bookmark before saving more than 100.".into());
        }
        saved.insert(0, entry);
        "Bookmark saved."
    };
    write("bookmarks", &saved, revision, json!({"message":message,"refresh_tabs":["bookmarks"]}))
}

fn search(p: &Value, saved: Vec<Entry>, songs: Vec<Entry>) -> Reply {
    let target = Link::search(p["query"].as_str().unwrap_or_default())?;
    let id = target.id();
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let query = if let Link::Search(q) = target { Some(q.to_lowercase()) } else { None };
    for entry in saved.into_iter().chain(songs) {
        if (entry.id == id || query.as_ref().is_some_and(|q| entry.matches(q))) && seen.insert(entry.id.clone()) {
            items.push(entry);
        }
    }
    if !seen.contains(&id) {
        items.insert(0, Entry::new(target, &target.title(), "Opens in your browser")?);
    }
    page(p, items)
}

fn page(p: &Value, entries: Vec<Entry>) -> Reply {
    let start = match p.get("cursor") {
        None => 0,
        Some(c) => c
            .as_str()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&n| n > 0 && n <= entries.len() && n.is_multiple_of(PAGE))
            .ok_or("This list changed. Reopen it to continue.")?,
    };
    let items = entries.iter().skip(start).take(PAGE).map(Entry::item).collect::<Result<Vec<_>, _>>()?;
    let mut page = json!({"items":items});
    if start + PAGE < entries.len() {
        page["next_cursor"] = json!((start + PAGE).to_string());
    }
    Ok(page)
}

pub fn resume(v: &Value) -> Reply {
    let s = &v["state"];
    let result = &v["result"];
    if v["error"].is_object() {
        return Err(match v["error"]["code"].as_str() {
            Some("stale_revision") => "The list changed. Try again.",
            _ if s["op"] == "write" => "Could not save your YouTube Music list.",
            _ => BAD_DATA,
        }
        .into());
    }
    let p = &s["params"];
    let revision = &result["revision"];
    let rows = || entries(result["value"].clone());
    match s["op"].as_str() {
        Some("browse") => {
            let entries = rows()?;
            if entries.is_empty() && p.get("cursor").is_none() {
                return empty(p, p["tab"].as_str().ok_or(BAD_DATA)?);
            }
            page(p, entries)
        }
        Some("bookmark") => {
            toggle(rows()?, serde_json::from_value(s["entry"].clone()).map_err(|_| BAD_DATA)?, revision)
        }
        Some("import") => merge(rows()?, entries(s["batch"].clone())?, revision),
        Some("clear") => write("songs", &[], revision, json!({"count":0})),
        Some("search") => Ok(read("songs", json!({"op":"matches","params":p,"saved":result["value"]}))),
        Some("matches") => search(p, entries(s["saved"].clone())?, rows()?),
        Some("write") => Ok(s["response"].clone()),
        _ => Err("Unknown YouTube Music response.".into()),
    }
}
