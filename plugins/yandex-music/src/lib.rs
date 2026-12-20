//! Parse Music account responses without handling credentials.
use serde_json::{Value, json};

pub mod rotor;

#[derive(Debug, PartialEq)]
pub enum Error {
    Guest,
    SignIn,
    Denied,
    Expired,
    RateLimited,
    Invalid,
    Unsupported,
}

type Result<T> = std::result::Result<T, Error>;

/// Interpret only the broker status and the result envelope. Never echo an error body.
pub fn response(reply: &Value) -> Result<Value> {
    match reply["status"].as_u64() {
        Some(401) => return Err(Error::SignIn),
        Some(403) => return Err(Error::Denied),
        Some(404 | 410) => return Err(Error::Expired),
        Some(429) => return Err(Error::RateLimited),
        Some(200) => (),
        _ => return Err(Error::Invalid),
    }
    let mut body: Value =
        serde_json::from_str(reply["text"].as_str().ok_or(Error::Invalid)?).map_err(|_| Error::Invalid)?;
    if !body["error"].is_null() {
        return Err(Error::Invalid);
    }
    body.get_mut("result").filter(|v| !v.is_null()).map(Value::take).ok_or(Error::Invalid)
}

fn id(value: &Value) -> Result<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().filter(|s| s.bytes().all(|b| b.is_ascii_digit()))?.parse().ok())
        .filter(|n| *n != 0)
        .ok_or(Error::Invalid)
}

pub fn account_status() -> Value {
    json!({"method":"account.request","params":{"path":"/account/status"}})
}

pub struct Account {
    uid: u64,
    pub service_available: Option<bool>,
    pub plus: Option<bool>,
}

impl Account {
    pub fn uid(&self) -> u64 {
        self.uid
    }

    /// Only a Music UID identifies the account. Neither flag grants playback.
    pub fn parse(status: &Value) -> Result<Self> {
        let account = status["account"].as_object().ok_or(Error::Invalid)?;
        let service_available = account.get("serviceAvailable").and_then(Value::as_bool);
        let uid = match account.get("uid") {
            Some(value) if !value.is_null() => id(value)?,
            _ if service_available.is_some() => return Err(Error::Guest),
            _ => return Err(Error::Invalid),
        };
        Ok(Self { uid, service_available, plus: status["plus"]["hasPlus"].as_bool() })
    }

    pub fn request(&self, shelf: Shelf) -> Value {
        let suffix = match shelf {
            Shelf::Tracks => "likes/tracks",
            Shelf::Albums => "likes/albums",
            Shelf::Artists => "likes/artists?with-timestamps=true",
            Shelf::Playlists => "likes/playlists",
            Shelf::Owned => "playlists/list",
        };
        json!({"method":"account.request","params":{"path":format!("/users/{}/{suffix}",self.uid)}})
    }

    /// Keep unavailable positions and duplicates. Resolve only the requested page of IDs.
    pub fn page(&self, shelf: Shelf, result: &Value, offset: usize) -> Result<Page> {
        self.page_with_size(shelf, result, offset, 20)
    }

    pub fn page_with_size(&self, shelf: Shelf, result: &Value, offset: usize, size: usize) -> Result<Page> {
        if !(1..=100).contains(&size) {
            return Err(Error::Invalid);
        }
        let rows = match shelf {
            Shelf::Tracks => {
                let library = &result["library"];
                if id(&library["uid"])? != self.uid {
                    return Err(Error::Denied);
                }
                &library["tracks"]
            }
            _ => result,
        }
        .as_array()
        .ok_or(Error::Invalid)?;
        let rows = rows.get(offset..).ok_or(Error::Invalid)?;
        let items = rows.iter().take(size).map(|row| self.item(shelf, row).ok()).collect();
        Ok(Page { items, next: (rows.len() > size).then(|| offset + size) })
    }

    /// Read only IDs from the full likes response. Decoding every timestamp and
    /// album field into a JSON tree can exhaust the Wasm budget on large lists.
    pub fn track_ids(&self, text: &str) -> Result<Vec<Option<u64>>> {
        #[derive(serde::Deserialize)]
        struct Body {
            result: List,
            error: Option<serde::de::IgnoredAny>,
        }
        #[derive(serde::Deserialize)]
        struct List {
            library: Library,
        }
        #[derive(serde::Deserialize)]
        struct Library {
            uid: Value,
            tracks: Vec<Option<Row>>,
        }
        #[derive(serde::Deserialize)]
        struct Row {
            #[serde(default)]
            id: Value,
        }
        let body: Body = serde_json::from_str(text).map_err(|_| Error::Invalid)?;
        let Library { uid, tracks } = body.result.library;
        if body.error.is_some() || id(&uid)? != self.uid {
            return Err(Error::Denied);
        }
        Ok(tracks.into_iter().map(|r| id(&r?.id).ok()).collect())
    }

    pub fn liked_tracks(&self, text: &str, offset: usize, size: usize, index: bool) -> Result<(Page, Value)> {
        let tracks = self.track_ids(text)?;
        let rows = tracks.get(offset..).ok_or(Error::Invalid)?;
        let key = |r: &Option<u64>| r.map(|n| format!("track:{n}"));
        let page =
            Page { items: rows.iter().take(size).map(key).collect(), next: (rows.len() > size).then(|| offset + size) };
        if !index || tracks.len() > 10000 {
            return Ok((page, Value::Null));
        }
        let mut bytes = 2;
        let mut ids = Vec::with_capacity(tracks.len());
        for key in tracks.iter().filter_map(key) {
            bytes += key.len() + 3;
            if bytes > 96 * 1024 {
                return Ok((page, Value::Null));
            }
            ids.push(Value::String(key));
        }
        Ok((page, Value::Array(ids)))
    }

    fn item(&self, shelf: Shelf, row: &Value) -> Result<String> {
        Ok(match shelf {
            Shelf::Tracks => format!("track:{}", id(&row["id"])?),
            Shelf::Albums => format!("album:{}", id(&row.get("album").unwrap_or(row)["id"])?),
            Shelf::Artists => format!("artist:{}", id(&row.get("artist").unwrap_or(row)["id"])?),
            Shelf::Owned | Shelf::Playlists => {
                let list = if shelf == Shelf::Owned { row } else { row.get("playlist").unwrap_or(row) };
                let uid = id(&list["uid"])?;
                if shelf == Shelf::Owned && uid != self.uid {
                    return Err(Error::Denied);
                }
                format!("playlist:{uid}:{}", id(&list["kind"])?)
            }
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Shelf {
    Tracks,
    Albums,
    Artists,
    Playlists,
    Owned,
}

pub struct Page {
    pub items: Vec<Option<String>>,
    pub next: Option<usize>,
}

/// A candidate still needs the host's network checks and full duration verification.
/// Never infer permission from a subscription, a catalog flag or a preview URL.
pub struct Candidate<'a> {
    pub url: &'a str,
    pub extension: &'static str,
}

pub fn raw_candidate<'a>(result: &'a Value, approved_host: &str) -> Result<Candidate<'a>> {
    let info = &result["downloadInfo"];
    if info["transport"] != "raw" || !info["key"].is_null() || info["preview"] != false {
        return Err(Error::Unsupported);
    }
    let extension = match info["codec"].as_str() {
        Some("flac") => "flac",
        Some("flac-mp4" | "aac-mp4") => "m4a",
        Some("mp3") => "mp3",
        _ => return Err(Error::Unsupported),
    };
    let url = info["url"].as_str().ok_or(Error::Invalid)?;
    if approved_host.is_empty()
        || !approved_host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        || !url.starts_with(&format!("https://{approved_host}/"))
        || url.contains(['#', '\\'])
        || url.contains(char::is_whitespace)
        || url.contains(char::is_control)
    {
        return Err(Error::Denied);
    }
    Ok(Candidate { url, extension })
}
