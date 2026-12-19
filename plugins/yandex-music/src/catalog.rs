//! Keep just the catalog fields needed by the player.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Envelope<T> {
    result: T,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    albums: Option<Vec<Album>>,
    cover_uri: Option<String>,
    og_image: Option<String>,
    id: Option<Value>,
    title: Option<String>,
    name: Option<String>,
    version: Option<String>,
    artists: Option<Vec<Artist>>,
    duration_ms: Option<u64>,
    year: Option<u64>,
    available: Option<bool>,
    uid: Option<Value>,
    kind: Option<Value>,
    track_count: Option<u64>,
    genres: Option<Vec<String>>,
}

#[derive(Deserialize, Serialize)]
struct Album {
    id: Option<Value>,
    #[serde(rename = "trackPosition")]
    position: Option<Value>,
}

#[derive(Deserialize, Serialize)]
struct Artist {
    id: Option<Value>,
    name: Option<String>,
    #[serde(rename = "ogImage")]
    image: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Entry {
    track: Option<Item>,
}

#[derive(Deserialize, Serialize)]
struct Page<T> {
    title: Option<String>,
    pager: Option<Value>,
    tracks: Option<Vec<Option<T>>>,
    albums: Option<Vec<Item>>,
    volumes: Option<Vec<Vec<Item>>>,
}

#[derive(Deserialize, Serialize)]
struct Search {
    total: u64,
    results: Vec<Item>,
}

#[derive(Deserialize, Serialize)]
struct Results {
    r#type: Option<String>,
    albums: Option<Search>,
    artists: Option<Search>,
    tracks: Option<Search>,
    playlists: Option<Search>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Related {
    similar_tracks: Option<Vec<Song>>,
    similar_artists: Option<Vec<Artist>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Song {
    id: Value,
    title: Option<String>,
    artists: Option<Vec<Artist>>,
    duration_ms: Option<u64>,
    cover_uri: Option<String>,
    available: Option<bool>,
}

fn select<T: serde::de::DeserializeOwned + Serialize>(text: &str) -> serde_json::Result<Value> {
    let body: Envelope<T> = serde_json::from_str(text)?;
    Ok(json!({"result":body.result}))
}

pub fn parse(op: &str, text: &str) -> serde_json::Result<Value> {
    match op {
        "list" => select::<Page<Entry>>(text),
        "record" | "songs" | "records" => select::<Page<Item>>(text),
        "artists" | "related" => {
            let body: Envelope<Related> = serde_json::from_str(text)?;
            Ok(
                json!({"result":{"similarArtists":body.result.similar_artists,"similarTracks":body.result.similar_tracks}}),
            )
        }
        "access" | "info" | "chart-albums" | "chart-artists" | "public" | "profile" => serde_json::from_str(text),
        _ => select::<Results>(text),
    }
}
