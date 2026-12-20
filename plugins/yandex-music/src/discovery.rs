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

pub fn track_page(mut track: Value, data: &Value, state: &Value) -> Reply {
    let mut groups = Sections::default();
    let inline = state["release_metadata"] == true;
    for (field, kind, title) in [("artists", "artist", "Artists"), ("albums", "album", "Albums")] {
        if inline && (kind == "album" || array(&data[field]).len() <= 1) {
            continue;
        }
        groups.push(title, "grid", "", array(&data[field]).iter().filter_map(|v| row(kind, v)).take(15));
    }
    let mut page = groups.page();
    let mut heading = json!({"title":track["title"]});
    for key in ["subtitle", "artwork"] {
        if track[key].is_string() {
            heading[key] = track[key].clone();
        }
    }
    if state["item_actions"] == true {
        track["actions"] = library::actions(&track);
    }
    page["heading"] = heading;
    page["subject"] = track;
    if inline && let Some(n) = number(&data["albums"][0]["id"]) {
        let id = format!("album:{n}");
        let mut req = inline_album(&id, 0)?;
        let pending = &mut req["$call"]["state"];
        pending["track_page"] = page;
        pending["album_title"] = json!(item_title("album", &data["albums"][0]));
        return Ok(req);
    }
    request_similar(page)
}

// The host accepts 100 rows. Reserve 15 artists and 10 similar tracks.
pub const INLINE_SIZE: u64 = 75;

fn inline_album(id: &str, page: u32) -> Reply {
    let n = id.strip_prefix("album:").filter(|n| digits(n)).ok_or("Invalid album")?;
    get(format!("/albums/{n}/with-tracks?page={page}&page-size={INLINE_SIZE}"), "record", page, id)
}

pub fn track_album(state: &Value, result: &Value) -> Reply {
    let mut page = state["track_page"].clone();
    let title = state["album_title"].as_str().unwrap_or("Tracks").chars().take(64).collect::<String>();
    page["links"] = json!([{"id":state["arg"],"title":title}]);
    if let Ok(mut album) = resume(state, result)
        && !array(&album["items"]).is_empty()
    {
        let more = album["next_cursor"].is_string();
        let rows = album["items"].as_array_mut().ok_or("Missing album tracks")?;
        let id = &page["subject"]["id"];
        let n = playback::track_id(id)?;
        if let Some(selected) = rows.iter_mut().find(|row| playback::track_id(&row["id"]) == Ok(n)) {
            selected["id"] = id.clone();
            for key in ["artwork", "queue_metadata", "disc", "number"] {
                if let Some(value) = selected.get(key) {
                    page["subject"][key] = value.clone();
                }
            }
            if selected["artwork"].is_string() {
                page["heading"]["artwork"] = selected["artwork"].clone();
            }
        } else if let Some(next) = state["page"].as_u64().filter(|n| *n < 7)
            && rows.len() == INLINE_SIZE as usize
            && more
        {
            // Leave room for similar tracks and membership checks in the 16-call budget.
            let mut req = inline_album(state["arg"].as_str().ok_or("Invalid album")?, next as u32 + 1)?;
            let pending = &mut req["$call"]["state"];
            pending["track_page"] = state["track_page"].clone();
            pending["album_title"] = state["album_title"].clone();
            return Ok(req);
        }
        let start = array(&page["items"]).len();
        page["sections"]
            .as_array_mut()
            .ok_or("Missing sections")?
            .push(json!({"title":title,"layout":"rows","start":start}));
        page["items"].as_array_mut().ok_or("Missing rows")?.append(rows);
    }
    request_similar(page)
}

fn request_similar(page: Value) -> Reply {
    let n = playback::track_id(&page["subject"]["id"])?;
    let mut request = detail(&format!("related:{n}"), 0)?;
    request["$call"]["state"]["track_page"] = page;
    Ok(request)
}

// Similar tracks are optional. A failed lookup must leave the track playable.
pub fn similar(state: &Value, result: &Value) -> Reply {
    let mut page = state["track_page"].clone();
    if let Ok(related) = resume(state, result) {
        let rows = array(&related["items"]);
        if !rows.is_empty() {
            let start = array(&page["items"]).len();
            page["sections"]
                .as_array_mut()
                .ok_or("Missing sections")?
                .push(json!({"title":"Similar tracks","start":start,"layout":"rows"}));
            page["items"].as_array_mut().ok_or("Missing items")?.extend(rows.iter().take(10).cloned());
            if rows.len() > 10 {
                page["links"]
                    .as_array_mut()
                    .ok_or("Missing links")?
                    .push(json!({"id":state["arg"],"title":"Similar tracks"}));
            }
        }
    }
    Ok(page)
}
