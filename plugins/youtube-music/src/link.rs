use honeyamp_plugin_sdk::page::Kind;
use provider_support::encode;

const INVALID: &str = "Paste a YouTube Music song, playlist, album or artist link.";
const BASE: &str = "https://music.youtube.com";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Link<'a> {
    Song(&'a str),
    Playlist(&'a str),
    Album(&'a str),
    Artist(&'a str),
    Search(&'a str),
}

pub fn text(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max && !s.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

fn token(s: &str) -> bool {
    (2..=180).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn field<'a>(query: &'a str, key: &str) -> Result<&'a str, &'static str> {
    let mut values = query.split('&').filter_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (k == key).then_some(v)
    });
    let first = values.next().ok_or(INVALID)?;
    if values.next().is_some() {
        return Err(INVALID);
    }
    Ok(first)
}

impl<'a> Link<'a> {
    pub fn song(id: &'a str) -> Result<Self, &'static str> {
        (id.len() == 11 && token(id)).then_some(Self::Song(id)).ok_or(INVALID)
    }

    fn from_parts(prefix: &str, value: &'a str) -> Result<Self, &'static str> {
        match prefix {
            "v" => Self::song(value),
            "list" if token(value) => Ok(Self::Playlist(value)),
            "album" if value.starts_with("MPRE") && token(value) => Ok(Self::Album(value)),
            "artist" if value.starts_with("UC") && token(value) => Ok(Self::Artist(value)),
            "q" if text(value, 240) && !value.contains("://") => Ok(Self::Search(value)),
            _ => Err(INVALID),
        }
    }

    pub fn from_id(id: &'a str) -> Result<Self, &'static str> {
        let (prefix, value) = id.split_once(':').ok_or(INVALID)?;
        Self::from_parts(prefix, value)
    }

    pub fn search(input: &'a str) -> Result<Self, &'static str> {
        let s = input.trim();
        if s.contains("://") || s.starts_with("//") {
            return Self::parse(s);
        }
        Self::from_parts("q", s).map_err(|_| "Use a shorter, single-line search.")
    }

    // Store only the destination. Discard tracking parameters, timestamps and fragments.
    pub fn parse(input: &'a str) -> Result<Self, &'static str> {
        let s = input.trim();
        if !s.is_ascii() || s.contains(['\\', ' ']) || s.chars().any(char::is_control) {
            return Err(INVALID);
        }
        let (host, path) = s.strip_prefix("https://").and_then(|s| s.split_once('/')).ok_or(INVALID)?;
        let path = path.split('#').next().unwrap_or("");
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        match host {
            "youtu.be" => return Self::song(path),
            "music.youtube.com" | "www.youtube.com" | "youtube.com" | "m.youtube.com" => {}
            _ => return Err(INVALID),
        }
        match path {
            "watch" => Self::song(field(query, "v")?),
            "playlist" => Self::from_parts("list", field(query, "list")?),
            _ => {
                let (route, value) = path.split_once('/').ok_or(INVALID)?;
                match route {
                    "browse" if value.starts_with("MPRE") => Self::from_parts("album", value),
                    "browse" | "channel" => Self::from_parts("artist", value),
                    _ => Err(INVALID),
                }
            }
        }
    }

    pub fn id(self) -> String {
        match self {
            Self::Song(s) => format!("v:{s}"),
            Self::Playlist(s) => format!("list:{s}"),
            Self::Album(s) => format!("album:{s}"),
            Self::Artist(s) => format!("artist:{s}"),
            Self::Search(s) => format!("q:{s}"),
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            Self::Song(_) => Kind::Track,
            Self::Playlist(_) => Kind::Playlist,
            Self::Album(_) => Kind::Album,
            Self::Artist(_) => Kind::Artist,
            Self::Search(_) => Kind::Collection,
        }
    }

    pub fn title(self) -> String {
        match self {
            Self::Song(s) => format!("Song {s}"),
            Self::Playlist(s) => format!("Playlist {s}"),
            Self::Album(s) => format!("Album {s}"),
            Self::Artist(s) => format!("Artist {s}"),
            Self::Search(s) => format!("Search YouTube Music for \"{s}\""),
        }
    }

    pub fn url(self) -> String {
        match self {
            Self::Song(s) => format!("{BASE}/watch?v={s}"),
            Self::Playlist(s) => format!("{BASE}/playlist?list={s}"),
            Self::Album(s) | Self::Artist(s) => format!("{BASE}/browse/{s}"),
            Self::Search(s) => format!("{BASE}/search?q={}", encode(s)),
        }
    }
}
