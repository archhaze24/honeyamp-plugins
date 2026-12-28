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
    cover: Option<Value>,
    og_image: Option<String>,
    id: Option<Value>,
    title: Option<String>,
    name: Option<String>,
    version: Option<String>,
    artists: Option<Vec<Artist>>,
    duration_ms: Option<u64>,
    year: Option<u64>,
    available: Option<bool>,
    content_warning: Option<String>,
    explicit: Option<bool>,
    uid: Option<Value>,
    kind: Option<Value>,
    track_count: Option<u64>,
    genres: Option<Vec<String>>,
}

#[derive(Deserialize, Serialize)]
struct Album {
    year: Option<u64>,
    #[serde(rename = "coverUri")]
    cover_uri: Option<String>,
    #[serde(rename = "ogImage")]
    image: Option<String>,
    id: Option<Value>,
    #[serde(rename = "trackPosition")]
    position: Option<Value>,
}

#[derive(Deserialize, Serialize)]
struct Artist {
    id: Option<Value>,
    name: Option<String>,
    cover: Option<Value>,
    #[serde(rename = "coverUri")]
    cover_uri: Option<String>,
    #[serde(rename = "ogImage")]
    image: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Entry {
    #[serde(rename = "albumId")]
    album_id: Option<Value>,
    track: Option<Item>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Playlist {
    uid: Option<Value>,
    owner: Option<Value>,
    kind: Option<Value>,
    revision: Option<Value>,
    title: Option<String>,
    track_count: Option<Value>,
    available: Option<Value>,
    is_generated: Option<Value>,
    generated_playlist_type: Option<Value>,
    made_for: Option<Value>,
    made_for_user: Option<Value>,
    artist_playlist_type: Option<Value>,
    pager: Option<Value>,
    tracks: Option<Vec<Option<Entry>>>,
}

#[derive(Deserialize, Serialize)]
struct Page<T> {
    artists: Option<Vec<Artist>>,
    #[serde(rename = "coverUri")]
    cover_uri: Option<String>,
    year: Option<u64>,
    title: Option<String>,
    version: Option<String>,
    pager: Option<Value>,
    tracks: Option<Vec<Option<T>>>,
    albums: Option<Vec<Item>>,
    volumes: Option<Vec<Vec<Item>>>,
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
    content_warning: Option<String>,
    explicit: Option<bool>,
}

fn select<T: serde::de::DeserializeOwned + Serialize>(text: &str) -> serde_json::Result<Value> {
    let body: Envelope<T> = serde_json::from_str(text)?;
    Ok(json!({"result":body.result}))
}

pub fn parse(op: &str, text: &str) -> serde_json::Result<Value> {
    match op {
        "list" => select::<Playlist>(text),
        "record" | "songs" | "records" => select::<Page<Item>>(text),
        "artists" | "related" => {
            let body: Envelope<Related> = serde_json::from_str(text)?;
            Ok(
                json!({"result":{"similarArtists":body.result.similar_artists,"similarTracks":body.result.similar_tracks}}),
            )
        }
        // Search responses can repeat the albums field on a track. A JSON map
        // keeps the last value, whereas a derived struct rejects the whole page.
        _ => serde_json::from_str(text),
    }
}
