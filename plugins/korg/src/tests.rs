use super::*;
use std::fs;
use tempfile::tempdir;

fn defaults() -> Settings {
    let manifest = honeyamp_plugins::Manifest::parse(include_bytes!("../korg.json")).unwrap();
    assert_eq!(manifest.id, "honeyamp.korg");
    assert_eq!(manifest.name, "korg (experimental)");
    assert_eq!(manifest.version.to_string(), env!("CARGO_PKG_VERSION"));
    let mut defaults = json!({});
    for (key, setting) in manifest.settings {
        defaults[key] = setting.default;
    }
    serde_json::from_value(defaults).unwrap()
}

fn step(method: &str, params: Value) -> Result<Value, String> {
    Session::default().handle(Request { method: method.into(), params })
}

#[test]
fn actions_request_only_the_data_they_use() {
    let context = json!({"data_dir":std::env::temp_dir(),"network_allowed":true});
    for action in ["run", "preview", "doctor", "lyrics"] {
        let v = step("action.run", json!({"action":action,"context":context})).unwrap();
        assert_eq!(v["$call"]["method"], "settings.get");
    }
    for action in ["track", "album"] {
        let v = step("action.run", json!({"action":action,"context":context})).unwrap();
        assert_eq!(v["$call"]["method"], "player.state");
        let v = step("resume", json!({"state":v["$call"]["state"],"result":{"current":{"title":"First"}}})).unwrap();
        assert_eq!(v["$call"]["method"], "settings.get");
        assert_eq!(v["$call"]["state"]["track"]["title"], "First");
    }
    assert!(step("action.run", json!({"action":"other"})).is_err());
}

#[test]
fn external_playback_cannot_fetch_lyrics_for_a_paused_local_track() {
    for action in ["track", "album"] {
        let result = json!({"external":{"playing":true},"current":{"source":"local"}});
        let err = step("resume", json!({"state":{"action":action},"result":result})).unwrap_err();
        assert_eq!(err, "Play a local track first.");
    }
}

#[test]
fn offline_blocks_lyrics_but_keeps_local_import() {
    for action in ["lyrics", "track", "album"] {
        for method in ["action.run", "action.tick"] {
            for context in [json!({}), json!({"network_allowed":false})] {
                let err = step(method, json!({"action":action,"context":context})).unwrap_err();
                assert!(err.contains("network access"));
            }
        }
    }
    assert!(step("action.run", json!({"action":"run","context":{"data_dir":std::env::temp_dir()}})).is_ok());
}

fn configured(home: &Path) -> Settings {
    let mut s = defaults();
    s.home = home.display().to_string();
    s.binary = std::env::current_exe().unwrap().display().to_string();
    s.source = "~/In Box".into();
    s.destination = "~/Out".into();
    fs::create_dir(home.join("In Box")).unwrap();
    fs::create_dir(home.join("Out")).unwrap();
    s
}

#[test]
fn cargo_install_works_with_the_default_path() {
    let dir = tempdir().unwrap();
    let bin = dir.path().join(".cargo/bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join(if cfg!(windows) { "korg.exe" } else { "korg" });
    fs::write(&exe, []).unwrap();
    let config = defaults();
    let command = config.command(dir.path(), dir.path(), "doctor", &Value::Null).unwrap();
    assert_eq!(command.get_program(), exe.as_os_str());
}

#[test]
fn preview_and_import_never_enable_bulk_lyrics() {
    let dir = tempdir().unwrap();
    let mut config = configured(dir.path());
    config.online = true;
    assert!(!config.cd_quality);
    for full in [false, true] {
        config.full = full;
        for action in ["preview", "run"] {
            let cmd = config.command(dir.path(), dir.path(), action, &Value::Null).unwrap();
            let args = cmd.get_args().collect::<Vec<_>>();
            assert_eq!(args.iter().any(|a| *a == "--dry-run"), action == "preview");
            assert!(args.contains(&dir.path().join("In Box").as_os_str()));
            assert!(if full { args.windows(2).any(|p| p == ["--skip", "lyrics"]) } else { args[2] == "encode" });
            assert!(!args.iter().any(|a| *a == "--cd-quality"));
        }
    }
    config.source = "../in".into();
    assert!(config.command(dir.path(), dir.path(), "run", &Value::Null).is_err());
}

#[test]
fn cd_quality_only_applies_to_import_and_preview() {
    let dir = tempdir().unwrap();
    let mut config = configured(dir.path());
    config.cd_quality = true;
    config.online = true;
    let track = json!({"source":"local","title":"T","artist":"A","album":"B","duration_ms":48000,
        "path":dir.path().join("song.flac")});
    for action in ["doctor", "track", "album", "lyrics"] {
        let cmd = config.command(dir.path(), dir.path(), action, &track).unwrap();
        assert!(!cmd.get_args().any(|a| a == "--cd-quality"));
    }
    for (full, skip) in [(true, "lyrics"), (false, "covers,lyrics,gain")] {
        config.full = full;
        for action in ["preview", "run"] {
            let cmd = config.command(dir.path(), dir.path(), action, &Value::Null).unwrap();
            let args = cmd.get_args().collect::<Vec<_>>();
            assert_eq!(args[2..6], ["run", "--cd-quality", "--skip", skip]);
            assert_eq!(args.iter().any(|a| *a == "--dry-run"), action == "preview");
        }
    }
}

#[test]
fn requires_opt_in_and_local_tags_and_keeps_option_like_text_in_one_argument() {
    let dir = tempdir().unwrap();
    let mut config = configured(dir.path());
    let mut track = json!({"source":"local","title":"--help ; $HOME","artist":"A","album":"B","duration_ms":48000});
    let command = |config: &Settings, track: &Value| config.command(dir.path(), dir.path(), "album", track);
    assert!(command(&config, &track).is_err());
    config.online = true;
    let cmd = command(&config, &track).unwrap();
    assert!(cmd.get_args().any(|s| s == "--title=--help ; $HOME"));
    assert!(cmd.get_args().any(|s| s == "--whole-album"));
    track["source"] = json!("provider");
    assert!(command(&config, &track).is_err());
    assert!(command(&config, &Value::Null).is_err());
}

#[test]
fn menu_passes_selection_without_querying_playback() {
    let selection = json!({"kind":"album","tracks":[{"path":"/music/01.flac","id":"one"}]});
    let v = step(
        "action.run",
        json!({"action":"lyrics","context":{"network_allowed":true,"selection":selection,"data_dir":std::env::temp_dir()}}),
    )
    .unwrap();
    assert_eq!(v["$call"]["state"]["selection"], selection);
    assert_eq!(v["$call"]["method"], "settings.get");
    assert!(step("action.tick", json!({})).is_err());
    assert_eq!(step("action.cancel", json!({})).unwrap(), json!({}));
}

#[test]
fn menu_scopes_fetch_to_selected_file_even_with_a_different_lyrics_root() {
    let dir = tempdir().unwrap();
    let mut config = configured(dir.path());
    config.lyrics = "~/Out".into();
    config.online = true;
    let folder = dir.path().join("In Box");
    let track = json!({"source":"local","title":"First","artist":"A","album":"B","duration_ms":48000,"path":folder.join("01.flac")});
    let cmd = config.command(dir.path(), dir.path(), "lyrics", &track).unwrap();
    let args = cmd.get_args().collect::<Vec<_>>();
    assert!(args.windows(2).any(|p| p[0] == "--root" && p[1] == folder));
    assert!(args.windows(2).any(|p| p[0] == "--file" && p[1] == folder.join("01.flac")));
    assert!(!cmd.get_args().any(|a| a == "--whole-album"));
}
