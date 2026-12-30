use super::{Reply, Value, json};
use provider_support::encode;

const INVALID: &str = "Expected an Apple Music song, album or artist.";
const PAGE: usize = 25;

fn country(code: &str) -> Result<String, String> {
    if code.len() != 2 || !code.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err("Use a two-letter storefront code in Apple Music settings.".into());
    }
    Ok(code.to_ascii_lowercase())
}

pub fn number(s: &str) -> Result<u64, String> {
    s.parse::<u64>().ok().filter(|n| *n > 0 && n.to_string() == s).ok_or_else(|| INVALID.into())
}

#[derive(Debug, PartialEq)]
pub struct Item {
    store: String,
    pub kind: &'static str,
    pub id: u64,
}

impl Item {
    fn new(store: &str, kind: &str, id: &str) -> Result<Self, String> {
        let kind = match kind {
            "album" => "album",
            "artist" => "artist",
            "song" => "song",
            _ => return Err(INVALID.into()),
        };
        Ok(Self { store: country(store)?, kind, id: number(id)? })
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        let mut parts = s.split(':');
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(store), Some(kind), Some(id), None) => Self::new(store, kind, id),
            _ => Err(INVALID.into()),
        }
    }

    fn link(s: &str) -> Result<Self, String> {
        let path = s.strip_prefix("https://music.apple.com/").ok_or(INVALID)?;
        let path = path.split('#').next().unwrap_or_default();
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let parts = path.trim_end_matches('/').split('/').collect::<Vec<_>>();
        let (store, kind, id) = match parts.as_slice() {
            [store, kind, id] | [store, kind, _, id] => (*store, *kind, *id),
            _ => return Err(INVALID.into()),
        };
        let item = Self::new(store, kind, id)?;
        if kind == "album"
            && let Some(song) = query.split('&').find_map(|p| p.strip_prefix("i="))
        {
            return Self::new(store, "song", song);
        }
        Ok(item)
    }

    pub fn url(&self) -> String {
        format!("https://music.apple.com/{}/{}/{}", self.store, self.kind, self.id)
    }

    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.store, self.kind, self.id)
    }

    fn lookup(&self, offset: usize) -> Reply {
        let extra = match self.kind {
            "artist" => "&entity=album&limit=100",
            "album" => "&entity=song&limit=200",
            _ => "",
        };
        get(
            format!("/lookup?id={}&country={}{}", self.id, self.store, extra),
            &self.store,
            self.kind,
            Some(self.key()),
            offset,
        )
    }
}

fn get(path: String, store: &str, kind: &str, id: Option<String>, offset: usize) -> Reply {
    let state = json!({"op":"catalog","store":store,"kind":kind,"id":id,"offset":offset});
    let mut call = provider_support::get("itunes.apple.com", path, state);
    call["$call"]["on_error"] = json!(true);
    call["$call"]["params"]["include_status"] = json!(true);
    Ok(call)
}

fn offset(p: &Value) -> Result<usize, String> {
    match &p["cursor"] {
        Value::Null => Ok(0),
        Value::String(s) => s
            .parse::<usize>()
            .ok()
            .filter(|n| (PAGE..=200).contains(n) && n % PAGE == 0)
            .ok_or_else(|| "Invalid page.".into()),
        _ => Err("Invalid page.".into()),
    }
}

pub fn detail(p: &Value) -> Reply {
    Item::parse(p["id"].as_str().ok_or(INVALID)?)?.lookup(offset(p)?)
}

pub fn start(method: &Value, p: &Value, code: &str) -> Reply {
    let offset = offset(p)?;
    if method == "browse" {
        let store = country(code)?;
        let chart = match p["tab"].as_str() {
            Some(tab @ ("topsongs" | "topalbums")) => tab,
            _ => return Err("Unknown chart.".into()),
        };
        let mut call = get(format!("/{store}/rss/{chart}/limit=25/json"), &store, chart, None, offset)?;
        call["$call"]["state"]["rank"] = json!(p["rank"] == true);
        return Ok(call);
    }
    let query = p["query"].as_str().unwrap_or_default().trim();
    if query.contains("://") {
        return Item::link(query)?.lookup(offset);
    }
    let store = country(code)?;
    let (kind, term) =
        query.split_once(':').filter(|(k, _)| matches!(*k, "song" | "album" | "artist")).unwrap_or(("song", query));
    let term = term.trim();
    if term.is_empty() || term.chars().count() > 200 {
        return Err("Enter a search term of 1 to 200 characters.".into());
    }
    let entity = if kind == "artist" { "musicArtist" } else { kind };
    get(
        format!("/search?term={}&country={store}&media=music&entity={entity}&limit=50", encode(term)),
        &store,
        kind,
        None,
        offset,
    )
}

fn clean(v: &Value) -> String {
    v.as_str()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(240)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn row(store: &str, kind: &str, id: u64, title: String, subtitle: String) -> Option<Value> {
    if title.is_empty() || id == 0 {
        return None;
    }
    let kind_name = if kind == "song" { "track" } else { kind };
    let mut item = json!({"kind":kind_name,"id":format!("{store}:{kind}:{id}"),"title":title,"open":true});
    if !subtitle.is_empty() {
        item["subtitle"] = json!(subtitle);
    }
    Some(item)
}

fn record(store: &str, kind: &str, v: &Value) -> Option<Value> {
    let artist = clean(&v["artistName"]);
    let album = clean(&v["collectionName"]);
    match (kind, v["wrapperType"].as_str()?) {
        ("song", "track") if v["kind"] == "song" => {
            let subtitle = [artist, album].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            let mut item = row(store, kind, v["trackId"].as_u64()?, clean(&v["trackName"]), subtitle)?;
            if let Some(ms) = v["trackTimeMillis"].as_u64().filter(|n| *n > 0) {
                item["duration_ms"] = json!(ms);
            }
            Some(item)
        }
        ("album", "collection") if v["collectionType"] == "Album" => {
            row(store, kind, v["collectionId"].as_u64()?, album, artist)
        }
        ("artist", "artist") => row(store, kind, v["artistId"].as_u64()?, artist, clean(&v["primaryGenreName"])),
        _ => None,
    }
}

fn related(store: &str, kind: &str, v: &Value, rows: &mut Vec<Value>) {
    if kind != "artist"
        && let Some(id) = v["artistId"].as_u64()
        && let Some(artist) = row(store, "artist", id, clean(&v["artistName"]), String::new())
    {
        rows.push(artist);
    }
    if kind == "song"
        && let Some(id) = v["collectionId"].as_u64()
        && let Some(album) = row(store, "album", id, clean(&v["collectionName"]), clean(&v["artistName"]))
    {
        rows.push(album);
    }
}

pub fn rows(s: &Value, result: &Value) -> Result<Vec<Value>, String> {
    match result["status"].as_u64() {
        Some(429) => return Err("Apple has limited requests. Try again later.".into()),
        Some(200) | None => (),
        _ => return Err("The iTunes Store could not load this page. Try searching by name.".into()),
    }
    let body: Value = serde_json::from_str(result["text"].as_str().ok_or("Missing catalog response.")?)
        .map_err(|_| "Invalid catalog response.")?;
    let store = s["store"].as_str().ok_or(INVALID)?;
    let kind = s["kind"].as_str().ok_or(INVALID)?;
    let mut rows = Vec::new();
    if matches!(kind, "topsongs" | "topalbums") {
        let ty = if kind == "topsongs" { "song" } else { "album" };
        let entries = body["feed"]["entry"].as_array().ok_or("Chart unavailable in this storefront.")?;
        for (index, v) in entries.iter().enumerate() {
            let Some(id) = v["id"]["attributes"]["im:id"].as_str().and_then(|x| number(x).ok()) else { continue };
            if let Some(mut item) = row(store, ty, id, clean(&v["im:name"]["label"]), clean(&v["im:artist"]["label"])) {
                if s["rank"] == true {
                    item["rank"] = json!(index + 1);
                }
                rows.push(item);
            }
        }
    } else {
        let results = body["results"].as_array().ok_or("Invalid catalog results.")?;
        if let Some(key) = s["id"].as_str() {
            let (head, rest) = results.split_first().ok_or("Item unavailable in this storefront.")?;
            let mut item = record(store, kind, head)
                .filter(|r| r["id"] == key)
                .ok_or("Apple returned a different item. Try searching by name.")?;
            item["open"] = json!(false);
            rows.push(item);
            related(store, kind, head, &mut rows);
            match kind {
                "artist" => rows.extend(rest.iter().filter_map(|v| record(store, "album", v))),
                "album" => rows.extend(
                    rest.iter()
                        .filter(|v| v["collectionId"] == head["collectionId"])
                        .filter_map(|v| record(store, "song", v)),
                ),
                _ => (),
            }
        } else {
            rows.extend(results.iter().filter_map(|v| record(store, kind, v)));
        }
    }
    Ok(rows)
}

pub fn finish(s: &Value, result: &Value) -> Reply {
    let rows = rows(s, result)?;
    let start = s["offset"].as_u64().unwrap_or_default() as usize;
    let more = rows.len() > start + PAGE;
    let items = rows.into_iter().skip(start).take(PAGE).collect::<Vec<_>>();
    let mut page = json!({"items":items});
    if more {
        page["next_cursor"] = json!((start + PAGE).to_string());
    }
    Ok(page)
}
