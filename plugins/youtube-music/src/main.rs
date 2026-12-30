use honeyamp_plugin_sdk::{
    Request, Value, export,
    page::{Component, Composition, State},
    search_actions::{Action, Kind, Overrides, Rule},
    source,
};
use serde_json::json;

mod library;
mod link;

use library::Entry;
use link::Link;
type Reply = Result<Value, String>;

fn describe(p: &Value) -> Reply {
    let mut descriptor = json!({"name":"YouTube Music","icon":"music","search":true,"tabs":[
        {"id":"bookmarks","title":"Bookmarks"},
        {"id":"songs","title":"Imported songs"},
        {"id":"link","title":"Name a link"}]});
    let kinds = [Kind::Track, Kind::Playlist, Kind::Artist, Kind::Album, Kind::Collection];
    Overrides(
        kinds
            .into_iter()
            .map(|kind| Rule {
                kind,
                primary: Some(Action::Item("open".into())),
                secondary: Some(Action::Item("bookmark".into())),
            })
            .collect(),
    )
    .apply(p, &mut descriptor)?;
    Ok(descriptor)
}

fn source_request(method: &Value, p: &Value) -> Reply {
    match method.as_str() {
        Some("describe") => describe(p),
        Some("browse") if p["tab"] == "link" => Ok(source::form(
            "name",
            "Name a link, then use its menu",
            &[("title", "Name"), ("url", "YouTube Music link")],
            "Show link",
        )),
        Some("submit") if p["id"] == "name" => {
            let fields = &p["fields"];
            let link = Link::parse(fields["url"].as_str().unwrap_or_default())?;
            let entry = Entry::new(link, fields["title"].as_str().unwrap_or_default(), "YouTube Music")?;
            Ok(json!({"items":[entry.item()?]}))
        }
        Some("browse") => match p["tab"].as_str() {
            Some(tab @ ("bookmarks" | "songs")) => Ok(library::read(tab, json!({"op":"browse","params":p}))),
            _ => Err("Unknown YouTube Music tab.".into()),
        },
        Some("search") => {
            Link::search(p["query"].as_str().unwrap_or_default())?;
            Ok(library::read("bookmarks", json!({"op":"search","params":p})))
        }
        _ => Err("Unknown YouTube Music request.".into()),
    }
}

fn handle(request: Request) -> Reply {
    let v = request.params;
    match request.method.as_str() {
        "interface.call" if v["interface"] == "honeyamp.music-source" => source_request(&v["method"], &v["params"]),
        "action.run" => {
            let item = &v["context"]["selection"];
            let link = Link::from_id(item["id"].as_str().unwrap_or_default())?;
            if item["kind"] != json!(link.kind()) {
                return Err("Select the YouTube Music item again.".into());
            }
            match v["action"].as_str() {
                Some("open") => Ok(json!({"open_url":link.url()})),
                Some("bookmark") => {
                    let entry = Entry::new(
                        link,
                        item["title"].as_str().unwrap_or_default(),
                        item["subtitle"].as_str().unwrap_or_default(),
                    )?;
                    Ok(library::read("bookmarks", json!({"op":"bookmark","entry":entry})))
                }
                _ => Err("Unknown action.".into()),
            }
        }
        "import" => library::import(&v["songs"]),
        "clear-imported" if v["confirm"] == true => Ok(library::read("songs", json!({"op":"clear"}))),
        "resume" => library::resume(&v),
        _ => Err("Expected a YouTube Music request.".into()),
    }
}

fn empty(p: &Value, tab: &str) -> Reply {
    let mut page = json!({"items":[]});
    let text = if tab == "songs" {
        "Import your YouTube Music library CSV with import_songs.py to see songs here."
    } else {
        "Search for a song or paste a YouTube Music link. Use its menu to save a bookmark."
    };
    Composition(vec![Component::Notice { id: "empty".into(), state: State::Empty, text: text.into() }])
        .apply(p, &mut page)?;
    Ok(page)
}

export!(handle);

#[cfg(test)]
mod tests;
