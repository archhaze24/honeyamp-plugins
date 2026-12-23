//! Synthetic API responses. The sample manifest grants no account or image access.
use serde_json::{Value, json};

fn item(kind: &str, n: usize) -> Value {
    let mut value = json!({"type":kind,"id":format!("{n:022}"),"name":format!("Demo {kind} {n:03}")});
    if kind == "track" || kind == "album" {
        let album = if kind == "track" { n / 10 } else { n };
        value["artists"] = json!([item("artist", album / 2)]);
        if kind == "track" {
            value["album"] = item("album", album);
            value["disc_number"] = 1.into();
            value["track_number"] = (n % 10 + 1).into();
            value["duration_ms"] = (180000 + n * 1000).into();
        }
    }
    value
}

pub fn response(state: &Value, p: &Value) -> Value {
    let start = state["offset"].as_u64().unwrap_or_default() as usize;
    let limit = state["limit"].as_u64().unwrap_or(10) as usize;
    let id = p["id"]
        .as_str()
        .and_then(|s| s.rsplit_once(':'))
        .and_then(|(_, key)| key.parse::<usize>().ok())
        .filter(|n| *n < 120)
        .unwrap_or_default();
    let page = |items: Vec<Value>| {
        let next = (start + limit < items.len()).then_some("sample");
        let items: Vec<_> = items.into_iter().skip(start).take(limit).collect();
        json!({"items":items,"next":next})
    };
    let list = |kind: &str, count: usize| (0..count).map(|n| item(kind, n)).collect::<Vec<_>>();
    match state["view"].as_str().unwrap_or_default() {
        "albums" => page(list("album", 12).into_iter().map(|album| json!({"album":album})).collect()),
        "liked" => page((0..120).step_by(3).map(|n| json!({"track":item("track",n)})).collect()),
        "playlists" => page(list("playlist", 1)),
        "playlist" => page(
            (0..122)
                .map(|n| match n {
                    120 => json!({"item":null}),
                    121 => json!({"item":item("track",0)}),
                    _ => json!({"item":item("track",n)}),
                })
                .collect(),
        ),
        "artists" => {
            let after = state["cursor"].as_str().and_then(|v| v.parse::<usize>().ok()).unwrap_or_default();
            let end = after.saturating_add(limit).min(6);
            let artists: Vec<_> = (after..end).map(|n| item("artist", n)).collect();
            json!({"artists":{"items":artists,"next":(end<6).then_some("sample"),"cursors":{"after":format!("{end:022}")}}})
        }
        "artist" => page(vec![item("album", id * 2), item("album", id * 2 + 1)]),
        "album" => page((id * 10..id * 10 + 10).map(|n| item("track", n)).collect()),
        "track" => item("track", id),
        "queue" => json!({"currently_playing":item("track",2),"queue":list("track",4)}),
        "search" => {
            let query = p["query"]
                .as_str()
                .or_else(|| p["id"].as_str()?.splitn(3, ':').nth(2))
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            let mut result = json!({});
            for (kind, count) in [("track", 120), ("album", 12), ("artist", 6), ("playlist", 1)] {
                result[format!("{kind}s")] = page(
                    list(kind, count)
                        .into_iter()
                        .filter(|v| v["name"].as_str().unwrap_or_default().to_lowercase().contains(&query))
                        .collect(),
                );
            }
            result
        }
        _ => page(list("track", 20)),
    }
}
