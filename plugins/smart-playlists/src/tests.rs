use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Profile(PathBuf);
impl Profile {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "smart-playlists-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn settings(&self) -> Value {
        let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
        let mut settings = json!({});
        for (key, value) in manifest["settings"].as_object().unwrap() {
            settings[key] = value["default"].clone();
        }
        settings["data"] = json!(self.0);
        settings
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}

fn invoke(method: &str, params: Value) -> Value {
    let request = json!({"api":1,"method":method,"params":params});
    let response = honeyamp_plugin_sdk::invoke(&serde_json::to_vec(&request).unwrap(), handle);
    let response: Value = serde_json::from_slice(&response).unwrap();
    response.get("result").cloned().unwrap_or(response)
}
fn resume(call: &Value, result: Value) -> Value {
    assert!(call["$call"].is_object(), "{call}");
    invoke("resume", json!({"state":call["$call"]["state"],"result":result}))
}
fn start(name: &str, settings: &Value) -> Value {
    let call = invoke("action.run", json!({"action":name}));
    assert_eq!(call["$call"]["method"], "settings.get");
    resume(&call, settings.clone())
}
fn track(i: usize) -> Value {
    json!({"source":"local","id":format!("id{i:05}"),"title":format!("Song {i:05}"),"album":"Mix","album_id":"album","artist":"Бэнд","number":i,"disc":1,"duration_ms":90000})
}
fn page(offset: usize, total: usize) -> Value {
    json!({"offset":offset,"total":total,"items":(offset..(offset+500).min(total)).map(track).collect::<Vec<_>>()})
}
fn entry(i: usize) -> Value {
    json!({"entry_id":i+10,"track":{"source":"local","id":track(i)["id"]}})
}
fn playlist(ids: &[usize]) -> Value {
    json!({"playlist":{"id":7,"revision":35,"name":"Renamed","entry_count":ids.len()},"offset":0,"entries":ids.iter().copied().map(entry).collect::<Vec<_>>()})
}
fn create(settings: &Value) {
    let create = resume(&start("refresh-1", settings), page(0, 3));
    assert_eq!(create["$call"]["method"], "playlists.create");
    assert!(start("refresh-1", settings)["error"].is_string());
    let replace = resume(&create, json!({"id":7,"revision":1,"entry_count":0}));
    assert_eq!(replace["$call"]["method"], "playlists.replace");
    assert_eq!(replace["$call"]["params"]["id"], 7);
    let done = resume(&replace, json!({"id":7,"revision":2,"entry_count":3}));
    assert!(done["message"].is_string());
}

#[test]
fn refresh_preserves_manual_names_reuses_entries_and_retries_with_a_fresh_revision() {
    let profile = Profile::new();
    let mut settings = profile.settings();
    create(&settings);
    let get = resume(&start("refresh-1", &settings), page(0, 3));
    assert_eq!(get["$call"]["params"]["id"], 7);
    let done = resume(&get, playlist(&[0, 1, 2]));
    assert!(done["message"].as_str().unwrap().contains("Renamed"));
    settings["mix1-rule"] = json!("number>=1");
    for revision in [36, 37] {
        let get = resume(&start("refresh-1", &settings), page(0, 4));
        let mut list = playlist(&[0, 1, 2]);
        list["playlist"]["revision"] = json!(revision);
        let edit = resume(&get, list);
        assert_eq!(edit["$call"]["method"], "playlists.replace");
        assert_eq!(
            edit["$call"]["params"],
            json!({"id":7,"revision":revision,"items":[{"entry_id":11},{"entry_id":12},{"track":{"source":"local","id":"id00003"}}]})
        );
        // A broker rejection ends the chain without a resume.
    }
}

#[test]
fn manual_changes_conflict_and_unlink_never_deletes() {
    let profile = Profile::new();
    let settings = profile.settings();
    create(&settings);
    for ids in [&[0, 1][..], &[0, 1, 1, 2], &[2, 1, 0]] {
        let get = resume(&start("refresh-1", &settings), page(0, 3));
        assert!(resume(&get, playlist(ids))["error"].is_string());
    }
    assert!(start("unlink-1", &settings)["message"].is_string());
    assert_eq!(resume(&start("refresh-1", &settings), page(0, 3))["$call"]["method"], "playlists.create");
}

#[test]
fn preview_combines_album_and_track_fields_without_writes() {
    let profile = Profile::new();
    let mut settings = profile.settings();
    settings["mix1-rule"] = json!("year>=2020 & artist~БЭНД & number=1 | title=Song 00003");
    let albums = start("preview-1", &settings);
    assert_eq!(albums["$call"]["method"], "library.albums");
    let tracks = resume(
        &albums,
        json!({"offset":0,"total":1,"items":[{"source":"local","id":"album","year":2024,"artist":"Group"}]}),
    );
    let preview = resume(&tracks, page(0, 5));
    assert!(preview["message"].as_str().unwrap().starts_with("2 tracks"));
}

#[test]
fn invalid_rules_empty_pages_and_changed_totals_never_replace() {
    let profile = Profile::new();
    let mut settings = profile.settings();
    create(&settings);
    assert!(resume(&start("refresh-1", &settings), page(0, 0))["message"].is_string());
    let first = resume(&start("refresh-1", &settings), page(0, 501));
    assert!(resume(&first, page(500, 502))["error"].is_string());
    for bad in ["", "|", "genre=Jazz", "seconds~2", "year>=bad", "title~", "starts=1", "title=x &"] {
        settings["mix1-rule"] = json!(bad);
        assert!(start("refresh-1", &settings)["error"].is_string(), "{bad}");
    }
}

#[test]
fn large_library_resumes_at_page_boundaries_and_limits_after_deduplication() {
    let profile = Profile::new();
    let mut settings = profile.settings();
    settings["mix1-limit"] = json!(1000);
    settings["mix1-sort"] = json!("Title");
    let mut offset = 0;
    for run in 0..3 {
        let mut call = start("refresh-1", &settings);
        let mut used = 2;
        while call["$call"]["method"] == "library.tracks" {
            assert_eq!(call["$call"]["params"]["offset"], offset);
            let mut rows = page(offset, 12001);
            if offset == 500 {
                rows["items"][0] = track(0)
            }
            offset += rows["items"].as_array().unwrap().len();
            call = resume(&call, rows);
            used += 1;
        }
        assert!(used <= 13);
        if run < 2 {
            assert!(call["message"].is_string());
            continue;
        }
        assert_eq!(offset, 12001);
        let edit = resume(&call, json!({"id":7,"revision":1,"entry_count":0}));
        let items = edit["$call"]["params"]["items"].as_array().unwrap();
        assert_eq!(items.len(), 1000);
        assert_eq!(items[999]["track"]["id"], "id01000");
        resume(&edit, json!({"id":7,"revision":2,"entry_count":1000}));
    }
    let mut get = start("refresh-1", &settings);
    for offset in [0, 500, 1000] {
        get = resume(&get, page(offset, 1001))
    }
    let mut first = playlist(&(0..500).collect::<Vec<_>>());
    first["playlist"]["entry_count"] = json!(1000);
    let next = resume(&get, first);
    assert_eq!(next["$call"]["params"]["offset"], 500);
    let mut second = playlist(&(500..1000).collect::<Vec<_>>());
    second["offset"] = json!(500);
    second["playlist"]["entry_count"] = json!(1000);
    second["playlist"]["revision"] = json!(36);
    assert!(resume(&next, second)["error"].is_string());
}

#[test]
fn observed_zero_entry_is_counted_once_per_session_and_notifications_never_write_playlists() {
    let profile = Profile::new();
    let mut settings = profile.settings();
    let event = invoke("player.changed", json!({"seq":7,"entry_id":0,"playback":"playing"}));
    assert_eq!(resume(&event, settings.clone()), Value::Null);
    settings["history"] = json!(true);
    for session in ["first", "first", "second"] {
        let read = resume(&event, settings.clone());
        assert_eq!(read["$call"]["method"], "events.read");
        let state = resume(&read, json!({"session":session}));
        assert_eq!(state["$call"]["method"], "player.state");
        assert_eq!(
            resume(&state, json!({"playback":"playing","current":{"source":"local","id":"id00000","entry_id":0}})),
            Value::Null
        );
    }
    settings["mix1-rule"] = json!("starts=2");
    let preview = resume(&start("preview-1", &settings), page(0, 3));
    assert!(preview["message"].as_str().unwrap().starts_with("1 track"));
}

#[test]
fn stale_continuations_cannot_advance_a_new_scan() {
    let profile = Profile::new();
    let settings = profile.settings();
    let old = start("refresh-1", &settings);
    let new = start("refresh-1", &settings);
    assert!(resume(&old, page(0, 3))["error"].is_string());
    assert_eq!(resume(&new, page(0, 3))["$call"]["method"], "playlists.create");
}
