use super::*;
use std::fs::{self, File};
use tempfile::tempdir;

fn defaults() -> Settings {
    let manifest = honeyamp_plugins::Manifest::parse(include_bytes!("../korg.json")).unwrap();
    assert_eq!(manifest.version.to_string(), env!("CARGO_PKG_VERSION"));
    let mut defaults = json!({});
    for (key, setting) in manifest.settings {
        defaults[key] = setting.default;
    }
    serde_json::from_value(defaults).unwrap()
}

fn step(method: &str, params: Value) -> Result<Value, String> {
    handle(Request { method: method.into(), params })
}

#[test]
fn actions_request_only_the_data_they_use() {
    for action in ["run", "preview", "doctor", "status", "cancel"] {
        let v = step("action.run", json!({"action":action})).unwrap();
        assert_eq!(v["$call"]["method"], "settings.get");
    }
    for action in ["track", "album"] {
        let v = step("action.run", json!({"action":action})).unwrap();
        assert_eq!(v["$call"]["method"], "player.state");
        let v = step("resume", json!({"state":v["$call"]["state"],"result":{"current":{"title":"First"}}})).unwrap();
        assert_eq!(v["$call"]["method"], "settings.get");
        assert_eq!(v["$call"]["state"]["track"]["title"], "First");
    }
    assert!(step("action.run", json!({"action":"other"})).is_err());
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
fn preview_and_import_never_enable_bulk_lyrics() {
    let dir = tempdir().unwrap();
    let mut config = configured(dir.path());
    config.online = true;
    for full in [false, true] {
        config.full = full;
        for action in ["preview", "run"] {
            let cmd = config.command(dir.path(), dir.path(), action, &Value::Null).unwrap();
            let args = cmd.get_args().collect::<Vec<_>>();
            assert_eq!(args.iter().any(|a| *a == "--dry-run"), action == "preview");
            assert!(args.contains(&dir.path().join("In Box").as_os_str()));
            assert!(if full { args.windows(2).any(|p| p == ["--skip", "lyrics"]) } else { args[2] == "encode" });
        }
    }
    config.source = "../in".into();
    assert!(config.command(dir.path(), dir.path(), "run", &Value::Null).is_err());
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
fn cancellation_targets_only_the_locked_run_and_detects_a_crash() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let lock = File::create(root.join("job.lock")).unwrap();
    lock.try_lock().unwrap();
    let status = root.join("status.json");
    let mut s = json!({"id":"first","version":1,"pid":123,"status":"running","message":"Encoding 1/2","plan":"","warning":"","error":""});
    fs::write(&status, s.to_string()).unwrap();
    assert!(job::start(root, Command::new("unused")).unwrap_err().contains("busy"));
    assert!(job::inspect(root, true).unwrap().contains("requested"));
    assert_eq!(fs::read_to_string(root.join("cancel")).unwrap(), "first");
    s["id"] = json!("second");
    fs::write(&status, s.to_string()).unwrap();
    assert!(job::inspect(root, false).unwrap().contains("Encoding"));
    drop(lock);
    assert!(job::inspect(root, true).is_err());
    s["version"] = json!(2);
    fs::write(&status, s.to_string()).unwrap();
    assert!(job::inspect(root, false).unwrap_err().contains("Unsupported"));
}
