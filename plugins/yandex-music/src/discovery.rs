use super::*;

#[derive(Default)]
struct Sections {
    items: Vec<Value>,
    sections: Vec<Value>,
    links: Vec<Value>,
}

impl Sections {
    fn push(&mut self, title: &str, layout: &str, id: &str, rows: impl IntoIterator<Item = Value>) {
        let start = self.items.len();
        self.items.extend(rows);
        if self.items.len() > start {
            self.sections.push(json!({"title":title,"layout":layout,"start":start}));
            if !id.is_empty() && id.chars().count() <= 256 {
                self.links.push(json!({"id":id,"title":title}));
            }
        }
    }

    fn page(self) -> Value {
        json!({"items":self.items,"sections":self.sections,"links":self.links})
    }
}

pub fn mixed(v: &Value, term: &str) -> Reply {
    let mut groups = Sections::default();
    let query = term.to_lowercase();
    let exact = array(&v["artists"]["results"])
        .iter()
        .find(|a| label(&a["name"]).to_lowercase() == query)
        .and_then(|a| row("artist", a));
    let featured = exact.as_ref().map(|a| a["id"].clone());
    groups.push("Artist", "rows", "", exact);
    let mut types = [("track", "Tracks"), ("album", "Albums"), ("artist", "Artists"), ("playlist", "Playlists")];
    types.sort_by_key(|(kind, _)| featured.is_some() || v["best"]["type"] != *kind);
    for (kind, title) in types {
        let rows = array(&v[format!("{kind}s")]["results"])
            .iter()
            .filter_map(|r| row(kind, r))
            .filter(|item| Some(&item["id"]) != featured.as_ref())
            .take(if kind == "track" { 6 } else { 5 });
        let layout = if kind == "track" { "rows" } else { "grid" };
        groups.push(title, layout, &format!("find:{kind}:{term}"), rows);
    }
    Ok(groups.page())
}

const PROFILE: [(&str, &str, &str, &str, &str); 4] = [
    ("popularTracks", "track", "Popular tracks", "songs", "rows"),
    ("albums", "album", "Albums", "records", "grid"),
    ("alsoAlbums", "album", "Also appears on", "appearances", "grid"),
    ("similarArtists", "artist", "Similar artists", "artists", "grid"),
];

pub fn overview(v: &Value, arg: &str, state: &Value) -> Reply {
    let (id, album) = arg.split_once(":album:").map_or((arg, None), |(a, b)| (a, Some(b)));
    let mut artist = row("artist", &v["artist"]).filter(|a| a["id"] == id).ok_or("Artist unavailable")?;
    let mut profile = json!({"artist":id,"heading":{"title":artist["title"]}});
    for key in ["subtitle", "artwork"] {
        if artist[key].is_string() {
            profile["heading"][key] = artist[key].clone();
        }
    }
    if state["subject"] == true {
        artist["open"] = json!(false);
        if state["item_actions"] == true {
            artist["actions"] = library::actions(&artist);
        }
        artist["id"] = json!(arg);
        profile["subject"] = artist;
    }
    for (field, kind, ..) in PROFILE {
        profile[field] = array(&v[field]).iter().filter_map(|v| row(kind, v)).take(10).collect();
    }
    if let Some(n) = album {
        let target = format!("album:{n}");
        if !array(&profile["albums"]).iter().chain(array(&profile["alsoAlbums"])).any(|r| r["id"] == target) {
            let mut req = get(format!("/albums/{n}"), "release", 0, arg)?;
            req["$call"]["state"]["profile"] = profile;
            return Ok(req);
        }
    }
    profile_page(&profile, None)
}

pub fn release(state: &Value, v: &Value) -> Reply {
    let (_, n) = state["arg"].as_str().and_then(|arg| arg.split_once(":album:")).ok_or("Invalid release")?;
    let album = row("album", v).filter(|r| r["id"] == format!("album:{n}"));
    let direct = array(&v["artists"])
        .iter()
        .any(|a| number(&a["id"]).is_some_and(|id| state["profile"]["artist"] == format!("artist:{id}")));
    let field = if direct { "albums" } else { "alsoAlbums" };
    profile_page(&state["profile"], album.map(|a| (field, a)))
}

fn profile_page(profile: &Value, extra: Option<(&str, Value)>) -> Reply {
    let id = profile["artist"].as_str().and_then(|s| s.strip_prefix("artist:")).ok_or("Invalid artist")?;
    let mut groups = Sections::default();
    for (field, _, title, target, layout) in PROFILE {
        let release = extra.iter().filter(|(key, _)| *key == field).map(|(_, item)| item);
        let rows = release.chain(array(&profile[field])).cloned();
        groups.push(title, layout, &format!("{target}:{id}"), rows);
    }
    let mut page = groups.page();
    page["heading"] = profile["heading"].clone();
    if let Some(subject) = profile.get("subject") {
        page["subject"] = subject.clone();
    }
    Ok(page)
}
