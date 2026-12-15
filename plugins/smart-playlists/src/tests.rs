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
    interrupt: bool,
    draft: Vec<Value>,
    rule: Value,
    next: usize,
    fail: Option<(&'static str, usize)>,
    change_at: Option<usize>,
}

impl Library {
    fn summary(&self) -> Value {
        json!({"name":"Mix","revision":self.revision,"id":7,"entry_count":self.entries.len()})
    }
}

impl Host for Library {
    fn cancelled(&self) -> bool {
        self.interrupt && !self.draft.is_empty()
    }

    fn call(&mut self, method: &str, p: Value) -> Reply {
        let offset = p["offset"].as_u64().unwrap_or_default() as usize;
        let limit = p["limit"].as_u64().unwrap_or_default() as usize;
        if self.fail == Some((method, offset)) {
            return Err("Injected read or write failure".into());
        }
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
            "playlists.rule" => {
                json!({"revision":if self.rule.is_null() { 0 } else { self.revision },"value":self.rule})
            }
            "playlists.get" => {
                assert_eq!(p["id"], 7);
                if self.change_at == Some(offset) {
                    self.revision += 1;
                    self.entries.swap(0, 1);
                }
                let entries = self
                    .entries
                    .iter()
                    .skip(offset)
                    .take(limit)
                    .map(|(entry, id)| json!({"entry_id":entry,"track":{"source":"local","id":id}}))
                    .collect::<Vec<_>>();
                json!({"playlist":self.summary(),"offset":offset,"entries":entries})
            }
            "playlists.stage" => {
                assert_eq!(offset, self.draft.len());
                self.draft.extend_from_slice(p["items"].as_array().unwrap());
                json!({"count":self.draft.len()})
            }
            // Only the 0.2.3 fixture writes directly to the playlist.
            "playlists.splice" if self.rule.is_null() && self.revision > 0 => {
                assert_eq!(offset, self.entries.len());
                assert_eq!(p["revision"], self.revision);
                assert_eq!(p["remove"], 0);
                for item in p["items"].as_array().unwrap() {
                    self.next += 1;
                    self.entries.push((self.next, item["track"]["id"].as_str().unwrap().to_owned()));
                }
                self.revision += 1;
                self.summary()
            }
            _ => panic!("Unexpected call {method}"),
        })
    }
}

impl Library {
    fn invoke(&mut self, registry: &Registry, op: &str, mut input: Value) -> Reply {
        self.draft.clear();
        if op == "refresh" {
            input = json!({"op":"refresh","playlist_id":7,"revision":self.revision});
        }
        let result = registry.invoke_selected(INTERFACE, op, input, self)?.unwrap();
        if let Some(commit) = result.get("commit") {
            assert_eq!(commit["count"], self.draft.len());
            self.rule = commit["value"].clone();
            self.revision += 1;
            let existing: std::collections::BTreeMap<_, _> = self.entries.iter().cloned().collect();
            self.entries = self
                .draft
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
            self.writes += 1;
        } else {
            assert!(self.draft.is_empty());
        }
        Ok(result)
    }
}

fn installed() -> Registry {
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    upgrade(&mut registry);
    registry
}

fn upgrade(registry: &mut Registry) {
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("../../target"));
    let wasm = std::fs::read(target.join("wasm32-unknown-unknown/release/honeyamp-smart-playlists.wasm")).unwrap();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let pkg = Package::build(&manifest, &wasm).unwrap();
    registry.install(&pkg, "local").unwrap();
    registry.approve(&manifest.id, pkg.digest()).unwrap();
    registry.select(INTERFACE, Some(&manifest.id)).unwrap();
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_rules() {
    let registry = installed();
    let mut library = Library { total: 12001, matches: 1111, ..Library::default() };
    let groups = json!([[condition("artist", "contains", "alpha")]]);
    for op in ["preview", "save", "refresh"] {
        let input = if op == "refresh" { json!({}) } else { request(op, groups.clone()) };
        let result = library
            .invoke(&registry, op, input)
            .unwrap_or_else(|e| panic!("{op} after {} pages, revision {}: {e}", library.pages, library.revision));
        assert_eq!(library.pages, 25);
        library.pages = 0;
        match op {
            "preview" => assert!(result["message"].as_str().unwrap().contains("1111")),
            "save" => assert_eq!(result["commit"]["count"], 1111),
            _ => assert_eq!(result, json!({})),
        }
    }
    assert_eq!(library.entries.len(), 1111);
    assert_eq!(library.writes, 1);
    library.matches += 1;
    library.entries.swap(0, 1);
    library.entries.remove(2);
    let result = library.invoke(&registry, "refresh", json!({})).unwrap();
    assert_eq!(result["commit"]["count"], 1111);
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
        library
            .invoke(&registry, op, input)
            .unwrap_or_else(|e| panic!("{op} after {} pages, revision {}: {e}", library.pages, library.revision));
        assert_eq!(library.entries.len(), 5000);
        assert_eq!(library.writes, 1);
    }
    library.matches = 4999;
    library.interrupt = true;
    let before = (library.entries.clone(), library.rule.clone(), library.revision);
    assert_eq!(library.invoke(&registry, "refresh", json!({})).unwrap_err(), "plugin action cancelled");
    assert_eq!(library.draft.len(), 250);
    assert_eq!(before, (library.entries.clone(), library.rule.clone(), library.revision));
    library.interrupt = false;
    let refreshed = library.invoke(&registry, "refresh", json!({})).unwrap();
    assert_eq!(refreshed["commit"]["count"], 4999);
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
    let mut current = Current {
        entries: vec![91, 92, 93, 94],
        keys: vec![Some(id(3)), None, Some(id(2)), Some(id(2))],
        ..Default::default()
    };
    let edits = Edits::detect(&mut current, Some(&record));
    assert!(edits.excluded.contains(&id(1)));
    assert!(edits.skip.contains(&id(2)));
    assert_eq!(edits.manual, 3);
    assert_eq!(edits.plan(&current, &[id(3)]).order.len(), 4);
    let plan = edits.plan(&current, &[id(4), id(3)]);
    assert_eq!(plan.order.last(), Some(&None));
    assert_eq!(plan.add, vec![0]);
    let items = edits.plan(&current, &[id(4)]).batch(&[id(4)])["items"].clone();
    assert_eq!(items, json!([{"entry_id":92},{"entry_id":93},{"entry_id":94},{"track":{"source":"local","id":id(4)}}]));
    let converted = Edits::detect(&mut current, None);
    assert_eq!(converted.manual, 4);
}

#[test]
fn reject_torn_playlist_reads() {
    let mut current = Current::default();
    let mut result = json!({"offset":0,"playlist":{"id":7,"revision":3,"name":"Mix","entry_count":2},"entries":[{"entry_id":1,"track":{"source":"local","id":id(9)}}]});
    assert!(!current.page(7, None, &result).unwrap());
    result["offset"] = json!(1);
    result["playlist"]["revision"] = json!(4);
    assert!(current.page(7, None, &result).is_err());
    result["playlist"]["revision"] = json!(3);
    result["playlist"]["entry_count"] = json!(3);
    assert!(current.page(7, None, &result).is_err());
    result["playlist"]["entry_count"] = json!(2);
    assert!(current.page(7, None, &result).is_err());
}

#[test]
fn manifest_and_sdk_agree() {
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    assert_eq!(manifest.version.to_string(), env!("CARGO_PKG_VERSION"));
    assert_eq!(manifest.provides[INTERFACE].to_string(), "1.2.0");
    let bytes=honeyamp_plugin_sdk::invoke(br#"{"api":1,"method":"interface.call","params":{"interface":"honeyamp.playlist-rules","method":"refresh","params":{"op":"refresh","playlist_id":7,"revision":1}}}"#,handle);
    let response: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(response["result"]["$call"]["method"], "playlists.rule");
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
    library.invoke(&registry, "save", input).unwrap();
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
    library.invoke(&registry, "save", input).unwrap();
    let mut edit = request("save", json!([[condition("genre", "=", "Jazz")]]));
    edit["playlist_id"] = json!(7);
    edit["revision"] = json!(library.revision);
    library.invoke(&registry, "save", edit).unwrap();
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
    library.invoke(&registry, "save", input).unwrap();
    assert_eq!((library.pages, library.entries.len()), (1, 3));
    registry.set_setting("smart.playlists", "limit", Some(json!(1))).unwrap();
    let mut edit = request("save", json!([[condition("artist", "=", "Alpha")]]));
    edit["playlist_id"] = json!(7);
    edit["revision"] = json!(library.revision);
    library.invoke(&registry, "save", edit.clone()).unwrap();
    assert_eq!(library.writes, 2);
    edit["revision"] = json!(library.revision);
    registry.set_setting("smart.playlists", "apply-to-edits", Some(json!(true))).unwrap();
    library.invoke(&registry, "save", edit).unwrap();
    assert_eq!(library.entries.len(), 1);
    library.total = 0;
    library.invoke(&registry, "refresh", json!({})).unwrap();
    assert_eq!(library.entries.len(), 1);
    library.total = 10;
    library.matches = 0;
    library.invoke(&registry, "refresh", json!({})).unwrap();
    assert!(library.entries.is_empty());
    assert_eq!(library.writes, 4);
}

#[test]
fn legacy_rule_is_read_only_until_save_and_new_rule_takes_priority() {
    let groups = json!([[condition("artist", "=", "Alpha")]]);
    let record = json!({"groups":groups,"options":defaults(),"generated":[id(1)],"excluded":[id(2)],"ordered":true});
    let read = |op: &str| Work {
        op: op.into(),
        playlist_id: Some(7),
        revision: Some(8),
        step: "read".into(),
        ..Work::default()
    };
    let legacy = read("load").resume(json!({"revision":0,"value":null})).unwrap();
    assert_eq!(legacy["$call"]["method"], "storage.get");
    assert_eq!(legacy["$call"]["params"], json!({"area":"data","key":"list-7"}));
    let state: Work = decode(legacy["$call"]["state"].clone()).unwrap();
    assert_eq!(state.resume(json!({"revision":3,"value":record})).unwrap()["groups"], groups);
    assert_eq!(read("refresh").resume(json!({"revision":0,"value":null})).unwrap(), json!({}));
    assert_eq!(read("load").resume(json!({"revision":7,"value":record})).unwrap()["groups"], groups);
    assert!(read("load").resume(json!({"revision":7,"value":null})).is_err());
    assert!(read("save").resume(json!({"revision":0,"value":record})).is_err());
    for (field, invalid) in
        [("order", json!("Unknown")), ("plays", json!("Sometimes")), ("limit", json!(5001)), ("future", json!(true))]
    {
        let mut bad = record.clone();
        bad["options"][field] = invalid;
        let mut legacy = read("save");
        legacy.step = "legacy".into();
        assert!(legacy.resume(json!({"revision":1,"value":bad})).is_err());
    }
    let mut bad = record;
    bad["generated"] = json!([id(2)]);
    assert!(read("refresh").resume(json!({"revision":7,"value":bad})).is_err());
}

#[test]
fn refuse_destructive_empty_scans_and_oversized_rules_before_staging() {
    for op in ["preview", "save"] {
        let mut work = Work { op: op.into(), options: Some(defaults()), ..Default::default() };
        work.scan.total = Some(0);
        work.current.entries.push(1);
        work.current.total = Some(1);
        work.current.keys.push(Some(id(1)));
        assert!(work.accept(None).unwrap_err().contains("empty"));
    }
    let mut work = Work { op: "save".into(), options: Some(defaults()), ..Default::default() };
    work.edits.excluded.extend((0..15000).map(id));
    work.scan.best.push(id(15000));
    assert!(work.apply().unwrap_err().contains("too large"));
}

#[test]
fn reject_wrong_batch_count_and_oversized_draft() {
    let mut work = Work { step: "staged".into(), ..Work::default() };
    work.plan.offset = 250;
    assert!(work.resume(json!({"count":249})).is_err());
    let mut work = Work { op: "save".into(), options: Some(defaults()), ..Work::default() };
    work.scan.total = Some(0);
    work.edits.manual = 10_001;
    assert!(work.accept(None).is_err());
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_manual_duplicates_survive_reordering_and_repeat_refresh() {
    let registry = installed();
    let mut library = Library { total: 5000, matches: 4999, ..Default::default() };
    let groups = json!([[condition("artist", "=", "Alpha")]]);
    library.invoke(&registry, "save", request("save", groups)).unwrap();
    library.entries.swap(0, 4998);
    library.entries.remove(2);
    library.entries.insert(1, (0, id(1)));
    library.matches = 5000;
    library
        .invoke(&registry, "refresh", json!({}))
        .unwrap_or_else(|e| panic!("{e}, pages {}, draft {}", library.pages, library.draft.len()));
    assert_eq!(&library.entries[..3], &[(4999, id(4998)), (0, id(1)), (2, id(1))]);
    assert_eq!(library.entries.last().unwrap().1, id(4999));
    assert_eq!(library.rule["excluded"], json!([id(2)]));
    assert_eq!(library.invoke(&registry, "refresh", json!({})).unwrap(), json!({}));
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_large_manual_playlist() {
    let registry = installed();
    let mut library = Library {
        entries: (0..10000).map(|i| (i, id(i))).collect(),
        revision: 1,
        total: 12001,
        matches: 10000,
        ..Default::default()
    };
    let mut input = request("save", json!([[condition("artist", "=", "Alpha")]]));
    input["playlist_id"] = json!(7);
    input["revision"] = json!(1);
    let before = library.entries.clone();
    library
        .invoke(&registry, "save", input)
        .unwrap_or_else(|e| panic!("{e}, pages {}, draft {}", library.pages, library.draft.len()));
    assert_eq!(library.entries, before);
    assert_eq!(library.invoke(&registry, "refresh", json!({})).unwrap(), json!({}));
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_mixed_playlist_at_capacity() {
    let registry = installed();
    let mut library = Library {
        entries: (5000..10000).map(|i| (i + 1, id(i))).collect(),
        next: 10000,
        revision: 1,
        total: 12001,
        matches: 10000,
        ..Default::default()
    };
    let mut input = request("save", json!([[condition("artist", "=", "Alpha")]]));
    input["playlist_id"] = json!(7);
    input["revision"] = json!(1);
    let before = library.entries.clone();
    library
        .invoke(&registry, "save", input)
        .unwrap_or_else(|e| panic!("{e}, pages {}, draft {}", library.pages, library.draft.len()));
    assert_eq!(&library.entries[..5000], before);
    assert_eq!(library.entries.len(), 10000);
    assert_eq!(
        library.invoke(&registry, "refresh", json!({})).unwrap_or_else(|e| panic!(
            "{e}, pages {}, draft {}",
            library.pages,
            library.draft.len()
        )),
        json!({})
    );
    library.matches = 4999;
    library.invoke(&registry, "refresh", json!({})).unwrap();
    assert_eq!(&library.entries[..5000], before);
    assert_eq!(library.entries.len(), 9999);
}

#[test]
#[ignore = "Build the release Wasm module and set SMART_PLAYLISTS_023 to the old package"]
fn installed_upgrade_from_023() {
    let path = std::env::var_os("SMART_PLAYLISTS_023").expect("Set SMART_PLAYLISTS_023 to the 0.2.3 package path");
    let old = Package::parse(std::fs::read(path).unwrap()).unwrap();
    assert_eq!(old.manifest().version.to_string(), "0.2.3");
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    registry.install(&old, "local").unwrap();
    registry.approve("smart.playlists", old.digest()).unwrap();
    registry.select(INTERFACE, Some("smart.playlists")).unwrap();
    registry.set_setting("smart.playlists", "limit", Some(json!(1113))).unwrap();
    let mut library = Library { total: 12019, matches: 12019, revision: 1, ..Default::default() };
    let groups = json!([[condition("artist", "=", "Alpha")]]);
    let mut input = request("save", groups.clone());
    input["playlist_id"] = json!(7);
    input["revision"] = json!(1);
    library.invoke(&registry, "save", input.clone()).unwrap();
    assert_eq!(library.entries.len(), 1113);
    upgrade(&mut registry);
    registry.set_setting("smart.playlists", "limit", Some(json!(1))).unwrap();
    library.entries.swap(1, 2);
    library.entries.remove(3);
    library.revision += 1;
    input["revision"] = json!(library.revision);
    let before = library.entries.clone();
    let mut load = input.clone();
    load["op"] = json!("load");
    load["groups"] = json!([]);
    assert_eq!(library.invoke(&registry, "load", load.clone()).unwrap()["groups"], groups);
    library.interrupt = true;
    assert!(library.invoke(&registry, "save", input.clone()).unwrap_err().contains("cancelled"));
    assert!(library.rule.is_null());
    assert_eq!(library.entries, before);
    library.interrupt = false;
    assert_eq!(library.invoke(&registry, "load", load).unwrap()["groups"], groups);
    library.invoke(&registry, "save", input).unwrap();
    assert_eq!(library.rule["options"]["limit"], 1113);
    assert_eq!(library.rule["excluded"], json!([id(3)]));
    assert_eq!(library.rule["ordered"], true);
    assert_eq!(&library.entries[..1112], before);
    assert_eq!(library.entries.last().unwrap().1, id(1113));
    assert_eq!(library.invoke(&registry, "refresh", json!({})).unwrap(), json!({}));
}

#[test]
#[ignore = "Build the release Wasm module first"]
fn installed_conflict_and_failures_leave_committed_rows_intact() {
    let registry = installed();
    let mut library = Library { total: 1100, matches: 1050, ..Default::default() };
    let input = request("save", json!([[condition("artist", "=", "Alpha")]]));
    library.invoke(&registry, "save", input).unwrap();
    library.matches = 1100;
    let rule = library.rule.clone();
    let mut expected = library.entries.clone();
    library.change_at = Some(500);
    assert!(library.invoke(&registry, "refresh", json!({})).unwrap_err().contains("changed"));
    expected.swap(0, 1);
    library.change_at = None;
    for failure in [
        ("playlists.rule", 0),
        ("playlists.get", 500),
        ("library.tracks", 500),
        ("playlists.stage", 0),
        ("playlists.stage", 500),
        ("playlists.stage", 1000),
    ] {
        library.fail = Some(failure);
        assert!(library.invoke(&registry, "refresh", json!({})).unwrap_err().contains("Injected"));
        assert_eq!(library.rule, rule);
        assert_eq!(library.entries, expected);
        assert_eq!((library.writes, library.revision), (1, 2));
    }
    library.fail = None;
    library.invoke(&registry, "refresh", json!({})).unwrap();
    assert_eq!(&library.entries[..1050], expected);
    assert_eq!(library.entries.len(), 1100);
    assert_eq!(library.writes, 2);
}
