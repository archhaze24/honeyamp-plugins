//! An offline catalog. No Spotify metadata crosses the source interface.
use serde_json::{Value, json};

pub fn describe() -> Value {
    json!({"name":"Spotify · Offline demo","icon":"cloud","search":true,"tabs":[
        {"id":"liked","title":"Demo likes"},{"id":"albums","title":"Demo albums"},
        {"id":"artists","title":"Demo artists"},{"id":"playlists","title":"Demo playlists"}
    ]})
}

fn artist(n: usize) -> Value {
    json!({"kind":"artist","id":format!("artist-{n}"),"title":format!("Demo Artist {n}"),"open":true})
}

fn album(n: usize) -> Value {
    json!({"kind":"album","id":format!("album-{n}"),"title":format!("Demo Album {n}"),"subtitle":format!("Demo Artist {}",n/2),"open":true})
}

fn track(n: usize) -> Value {
    json!({"kind":"track","id":format!("track-{n}"),"title":format!("Demo Track {n:03}"),"subtitle":format!("Demo Artist {} · Album {} · No audio",n/20,n/10),"duration_ms":180000+n*1000,"open":true})
}

fn playlist() -> Value {
    json!({"kind":"playlist","id":"mix","title":"Demo playlist","subtitle":"122 entries · includes a duplicate and an unavailable track","open":true})
}

fn detail(id: &str) -> Result<Vec<Value>, String> {
    if id == "mix" {
        let mut rows: Vec<_> = (0..120).map(track).collect();
        rows.push(json!({"kind":"track","id":"missing","title":"Unavailable demo track"}));
        rows.push(track(0));
        return Ok(rows);
    }
    let (kind, num) = id.split_once('-').ok_or("Unknown demo item.")?;
    let n = num.parse::<usize>().map_err(|_| "Invalid demo ID.")?;
    match kind {
        "artist" if n < 6 => Ok(vec![album(n * 2), album(n * 2 + 1)]),
        "album" if n < 12 => Ok((n * 10..n * 10 + 10).map(track).collect()),
        "track" if n < 120 => Ok(vec![artist(n / 20), album(n / 10)]),
        _ => Err("Unknown demo item.".into()),
    }
}

pub fn page(call: &Value, size: usize) -> Result<Value, String> {
    let p = &call["params"];
    let rows: Vec<_> = match call["method"].as_str() {
        Some("browse") => match p["tab"].as_str() {
            Some("liked") => (0..120).step_by(3).map(track).collect(),
            Some("artists") => (0..6).map(artist).collect(),
            Some("albums") => (0..12).map(album).collect(),
            Some("playlists") => vec![playlist()],
            _ => return Err("Unknown demo tab.".into()),
        },
        Some("detail") => detail(p["id"].as_str().ok_or("Missing item.")?)?,
        Some("search") => {
            let query = p["query"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.len() <= 2048)
                .ok_or("Enter a demo search term.")?
                .to_lowercase();
            (0..6)
                .map(artist)
                .chain((0..12).map(album))
                .chain([playlist()])
                .chain((0..120).map(track))
                .filter(|item| item["title"].as_str().unwrap_or_default().to_lowercase().contains(&query))
                .collect()
        }
        _ => return Err("Unsupported source request.".into()),
    };
    let start = match &p["cursor"] {
        Value::Null => 0,
        Value::String(s) => s.parse::<usize>().ok().filter(|n| *n < rows.len()).ok_or("Invalid demo cursor.")?,
        _ => return Err("Invalid demo cursor.".into()),
    };
    let end = (start + size.clamp(5, 50)).min(rows.len());
    Ok(json!({"items":&rows[start..end],"next_cursor":(end<rows.len()).then(||end.to_string())}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playlist_preserves_occurrences() {
        let mut req = json!({"method":"detail","params":{"id":"mix"}});
        let mut rows = Vec::new();
        loop {
            let result = page(&req, 20).unwrap();
            rows.extend(result["items"].as_array().unwrap().iter().cloned());
            if result["next_cursor"].is_null() {
                break;
            }
            req["params"]["cursor"] = result["next_cursor"].clone();
        }
        assert_eq!(rows.len(), 122);
        assert_eq!(rows[0], rows[121]);
        assert_eq!(rows[120]["id"], "missing");
        assert!(rows.iter().all(|r| r["play"] != true));
        req["params"]["cursor"] = "18446744073709551615".into();
        assert!(page(&req, 20).is_err());
    }
    #[test]
    fn drill_down() {
        assert_eq!(detail("artist-5").unwrap()[1]["id"], "album-11");
        assert_eq!(detail("album-11").unwrap()[9]["id"], "track-119");
        assert_eq!(detail("track-119").unwrap()[0]["id"], "artist-5");
        assert!(detail("artist-6").is_err());
        let search = json!({"method":"search","params":{"query":"tRaCk 119"}});
        assert_eq!(page(&search, 5).unwrap()["items"][0]["id"], "track-119");
    }
}
