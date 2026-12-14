use super::*;
use honeyamp_plugins::{Host, Manifest, Package, Registry};
use std::path::PathBuf;

const INTERFACE: &str = "honeyamp.playlist-rules";

fn id(n: usize) -> String {
    format!("h:{n:032x}")
}
fn track(n: usize) -> Value {
    json!({"source":"local","id":id(n),"title":format!("Song {n}"),"artist":"Alpha","album":"Fixture",
    "album_id":id(50),"album_artist":"Alpha","genres":["Jazz","Folk"],"year":2024,"disc":1,"number":n,"duration_ms":90000+n})
}

fn condition(field: &str, operator: &str, value: &str) -> Value {
    json!({"field":field,"operator":operator,"value":value})
}
fn request(op: &str, groups: Value) -> Value {
    json!({"op":op,"playlist_id":null,"revision":null,"name":"Mix","groups":groups})
}

#[derive(Default)]
struct Library {
    total: usize,
    matches: usize,
    entries: Vec<(usize, String)>,
    revision: usize,
    pages: usize,
    writes: usize,
    stale: bool,
    next: usize,
}

impl Library {
    fn summary(&self) -> Value {
        json!({"name":"Mix","revision":self.revision,"id":7,"entry_count":self.entries.len()})
    }
}

impl Host for Library {
    fn call(&mut self, method: &str, p: Value) -> Reply {
        let offset = p["offset"].as_u64().unwrap_or_default() as usize;
        let limit = p["limit"].as_u64().unwrap_or_default() as usize;
        Ok(match method {
            "library.tracks" => {
                self.pages += 1;
                let rows = (offset..self.total.min(offset + limit))
                    .map(|n| {
                        let mut row = track(n);
                        if n >= self.matches {
                            row["artist"] = json!("Beta")
                        }
                        row
                    })
                    .collect::<Vec<_>>();
                json!({"offset":offset,"total":self.total,"items":rows})
            }
            "history.counts" => {
                json!({"counts":p["track_ids"].as_array().unwrap().iter().enumerate().map(|(i,id)|json!({"track_id":id,"count":i%2,"last_played_ms":i})).collect::<Vec<_>>() })
            }
            "playlists.create" => {
                assert_eq!(self.revision, 0);
                self.revision = 1;
                self.summary()
            }
            "playlists.get" => {
                assert_eq!(p["id"], 7);
                let entries = self
                    .entries
                    .iter()
                    .skip(offset)
                    .take(limit)
                    .map(|(entry, id)| json!({"entry_id":entry,"track":{"source":"local","id":id}}))
                    .collect::<Vec<_>>();
                json!({"playlist":self.summary(),"offset":offset,"entries":entries})
            }
            "playlists.replace" | "playlists.splice" => {
                assert_eq!(p["id"], 7);
                assert_eq!(p["revision"], self.revision);
                self.revision += 1;
                if std::mem::take(&mut self.stale) {
                    return Err("the playlist has changed since it was opened".into());
                }
                let existing: std::collections::BTreeMap<_, _> = self.entries.iter().cloned().collect();
                let items = p["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|item| {
                        if let Some(entry) = item["entry_id"].as_u64() {
                            let n = entry as usize;
                            (n, existing[&n].clone())
                        } else {
                            self.next += 1;
                            (self.next, item["track"]["id"].as_str().unwrap().to_owned())
                        }
                    })
                    .collect();
                if method == "playlists.splice" {
                    assert_eq!(offset, self.entries.len());
                    self.entries.extend(items);
                } else {
                    self.entries = items
                }
                self.writes += 1;
                self.summary()
            }
            _ => panic!("Unexpected call {method}"),
        })
    }
}

fn installed() -> Registry {
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("../../target"));
    let wasm = std::fs::read(target.join("wasm32-unknown-unknown/release/honeyamp-smart-playlists.wasm")).unwrap();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let pkg = Package::build(&manifest, &wasm).unwrap();
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    registry.install(&pkg, "local").unwrap();
    registry.approve(&manifest.id, pkg.digest()).unwrap();
    registry.select(INTERFACE, Some(&manifest.id)).unwrap();
    registry
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_rules() {
    let registry = installed();
    let mut library = Library { total: 12001, matches: 1111, ..Library::default() };
    let groups = json!([[condition("artist", "contains", "alpha")]]);
    for op in ["preview", "save", "refresh"] {
        let input = if op == "refresh" { json!({}) } else { request(op, groups.clone()) };
        let result = registry
            .invoke_selected(INTERFACE, op, input, &mut library)
            .unwrap_or_else(|e| panic!("{op} after {} pages, revision {}: {e}", library.pages, library.revision))
            .unwrap();
        assert_eq!(library.pages, 25);
        library.pages = 0;
        match op {
            "preview" => assert!(result["message"].as_str().unwrap().contains("1111")),
            "save" => assert_eq!(result["id"], 7),
            _ => assert_eq!(result["updated"], 0),
        }
    }
    assert_eq!(library.entries.len(), 1111);
    assert_eq!(library.writes, 5);
    library.stale = true;
    library.matches += 1;
    library.entries.swap(0, 1);
    library.entries.remove(2);
    let result = registry.invoke_selected(INTERFACE, "refresh", json!({}), &mut library).unwrap().unwrap();
    assert_eq!(result["updated"], 1);
    assert_eq!(library.entries.len(), 1111);
    assert_eq!(library.entries[0], (2, id(1)));
    assert_eq!(library.entries.last().unwrap().1, id(1111));
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_full_list() {
    let registry = installed();
    let mut library = Library { total: 5000, matches: 5000, ..Library::default() };
    let groups = json!([[condition("artist", "contains", "Alpha")]]);
    for op in ["save", "refresh"] {
        let input = if op == "refresh" { json!({}) } else { request(op, groups.clone()) };
        registry
            .invoke_selected(INTERFACE, op, input, &mut library)
            .unwrap_or_else(|e| panic!("{op} after {} pages, revision {}: {e}", library.pages, library.revision))
            .unwrap();
        assert_eq!(library.entries.len(), 5000);
        assert_eq!(library.writes, 20);
    }
    library.matches = 4999;
    let refreshed = registry.invoke_selected(INTERFACE, "refresh", json!({}), &mut library).unwrap().unwrap();
    assert_eq!(refreshed["updated"], 1);
    assert_eq!(library.entries.len(), 4999);
    assert_eq!(library.entries[4998].0, 4999);
}

#[test]
fn filter_groups() {
    let groups: Groups = decode(json!([
        [condition("artist", "=", "ALPHA"), condition("seconds", "<", "91")],
        [condition("genre", "=", "jazz")]
    ]))
    .unwrap();
    let filter = Filter::compile(&groups).unwrap();
    assert!(filter.matches(&track(1500)));
    let mut row = track(1500);
    row["genres"] = json!([]);
    assert!(!filter.matches(&row));
    assert!(filter.matches(&track(0)));
}

fn defaults() -> Options {
    Options { order: "Library".into(), plays: "Any".into(), limit: 0 }
}

#[test]
fn validate_before_scanning_an_empty_library() {
    for rule in [
        condition("year", "=", "unknown"),
        condition("seconds", "contains", "2"),
        condition("title", ">", "q"),
        condition("genre", "contains", "  "),
        condition("file", "=", "name"),
    ] {
        let groups: Groups = decode(json!([[rule]])).unwrap();
        assert!(Filter::compile(&groups).is_err());
    }
    let missing: Groups = decode(json!([[condition("year", "!=", "1990")]])).unwrap();
    assert!(!Filter::compile(&missing).unwrap().matches(&json!({"year":null})));
    let genres: Groups = decode(json!([[condition("genre", "!=", "folk")]])).unwrap();
    assert!(!Filter::compile(&genres).unwrap().matches(&track(1)));
}

#[test]
fn limit_after_ordering_and_deduplication_across_pages() {
    let groups = decode(json!([[condition("artist", "=", "alpha")]])).unwrap();
    let options = Options { order: "Longest".into(), limit: 2, ..defaults() };
    let mut scan = Scan::default();
    for (offset, rows) in [(0, vec![track(3), track(1)]), (2, vec![track(3), track(2)])] {
        scan.page(&groups, &options, &json!({"total":4,"offset":offset,"items":rows}), &Default::default()).unwrap();
        scan.accept(&options, None).unwrap();
    }
    assert_eq!(scan.best, vec![id(3), id(2)]);
    assert!(scan.page(&groups, &options, &json!({"total":5,"offset":4,"items":[]}), &Default::default()).is_err());
}

#[test]
fn history_checks_identity_and_filters_before_limiting() {
    let options = Options { plays: "Played".into(), order: "Most plays".into(), limit: 1 };
    let mut scan = Scan { batch: vec![(id(1), 0), (id(2), 1), (id(3), 2)], ..Default::default() };
    let stats =
        json!({"counts":[{"track_id":id(1),"count":0},{"track_id":id(2),"count":2},{"track_id":id(3),"count":7}]});
    scan.accept(&options, Some(&stats)).unwrap();
    assert_eq!(scan.best, vec![id(3)]);
    scan.batch = vec![(id(3), 0)];
    assert!(scan.accept(&options, Some(&json!({"counts":[{"track_id":id(2),"count":0}]}))).is_err());
}

#[test]
fn keep_duplicates_foreign_entries_and_exclusions() {
    let record = Saved {
        groups: vec![],
        options: defaults(),
        generated: vec![id(1), id(2), id(3)],
        excluded: Default::default(),
        ordered: false,
    };
    let current = Current {
        rows: vec![(91, Some(id(3))), (92, None), (93, Some(id(2))), (94, Some(id(2)))],
        ..Default::default()
    };
    let edits = Edits::detect(&current, Some(&record));
    assert!(edits.excluded.contains(&id(1)));
    assert!(edits.skip.contains(&id(2)));
    assert_eq!(edits.pins.len(), 3);
    assert!(!edits.plan(&current, &[id(3)]).replace);
    let plan = edits.plan(&current, &[id(4), id(3)]);
    assert!(!plan.replace);
    assert_eq!(plan.add, vec![0]);
    let items = edits.plan(&current, &[id(4)]).items(&[id(4)]);
    assert_eq!(
        items,
        json!([{"entry_id":92},{"entry_id":93},{"entry_id":94},{"track":{"source":"local","id":id(4)}}])
            .as_array()
            .unwrap()
            .clone()
    );
    let converted = Edits::detect(&current, None);
    assert_eq!(converted.pins.len(), 4);
}

#[test]
fn reject_torn_playlist_reads() {
    let mut current = Current::default();
    let mut result = json!({"offset":0,"playlist":{"id":7,"revision":3,"name":"Mix","entry_count":2},"entries":[{"entry_id":1,"track":{"source":"local","id":id(9)}}]});
    assert!(!current.page(7, None, &result).unwrap());
    result["offset"] = json!(1);
    result["playlist"]["revision"] = json!(4);
    assert!(current.page(7, None, &result).is_err());
}

#[test]
fn manifest_and_sdk_agree() {
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    assert_eq!(manifest.version.to_string(), env!("CARGO_PKG_VERSION"));
    assert_eq!(manifest.provides[INTERFACE].to_string(), "1.1.0");
    let bytes=honeyamp_plugin_sdk::invoke(br#"{"api":1,"method":"interface.call","params":{"interface":"honeyamp.playlist-rules","method":"refresh","params":{}}}"#,handle);
    let response: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(response["result"]["$call"]["method"], "storage.list");
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_history_limit() {
    let mut registry = installed();
    registry.set_setting("smart.playlists", "plays", Some(json!("Played"))).unwrap();
    registry.set_setting("smart.playlists", "order", Some(json!("Most plays"))).unwrap();
    registry.set_setting("smart.playlists", "limit", Some(json!(5))).unwrap();
    let mut library = Library { total: 1200, matches: 1200, ..Default::default() };
    let groups = json!([[condition("genre", "contains", "folk"), condition("seconds", "<", "100")]]);
    let input = request("save", groups.clone());
    registry.invoke_selected(INTERFACE, "save", input, &mut library).unwrap();
    assert_eq!(
        library.entries.iter().map(|(_, track)| track.clone()).collect::<Vec<_>>(),
        [id(1), id(3), id(5), id(7), id(9)]
    );
    let result = registry
        .invoke_selected(
            INTERFACE,
            "load",
            json!({"op":"load","playlist_id":7,"revision":2,"name":"Mix","groups":[]}),
            &mut library,
        )
        .unwrap()
        .unwrap();
    assert_eq!(result["groups"], groups);
    registry.revoke("smart.playlists").unwrap();
    assert!(registry.invoke_selected(INTERFACE, "refresh", json!({}), &mut library).unwrap().is_none());
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_edit_replaces_a_large_result() {
    let registry = installed();
    let mut library = Library { total: 5000, matches: 4990, ..Default::default() };
    let input = request("save", json!([[condition("artist", "=", "Beta")]]));
    registry.invoke_selected(INTERFACE, "save", input, &mut library).unwrap();
    let mut edit = request("save", json!([[condition("genre", "=", "Jazz")]]));
    edit["playlist_id"] = json!(7);
    edit["revision"] = json!(library.revision);
    registry.invoke_selected(INTERFACE, "save", edit, &mut library).unwrap();
    assert_eq!(library.entries.len(), 5000);
    assert_eq!(library.entries[4990], (1, id(4990)));
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_empty_and_limited() {
    let mut registry = installed();
    registry.set_setting("smart.playlists", "limit", Some(json!(3))).unwrap();
    let mut library = Library { total: 12001, matches: 12001, ..Library::default() };
    let input = request("save", json!([[condition("artist", "=", "Alpha")]]));
    registry.invoke_selected(INTERFACE, "save", input, &mut library).unwrap();
    assert_eq!((library.pages, library.entries.len()), (1, 3));
    registry.set_setting("smart.playlists", "limit", Some(json!(1))).unwrap();
    let mut edit = request("save", json!([[condition("artist", "=", "Alpha")]]));
    edit["playlist_id"] = json!(7);
    edit["revision"] = json!(library.revision);
    registry.invoke_selected(INTERFACE, "save", edit.clone(), &mut library).unwrap();
    assert_eq!(library.writes, 1);
    registry.set_setting("smart.playlists", "apply-to-edits", Some(json!(true))).unwrap();
    registry.invoke_selected(INTERFACE, "save", edit, &mut library).unwrap();
    assert_eq!(library.entries.len(), 1);
    library.total = 0;
    registry.invoke_selected(INTERFACE, "refresh", json!({}), &mut library).unwrap();
    assert_eq!(library.entries.len(), 1);
    library.total = 10;
    library.matches = 0;
    registry.invoke_selected(INTERFACE, "refresh", json!({}), &mut library).unwrap();
    assert!(library.entries.is_empty());
    assert_eq!(library.writes, 3);
}
