use honeyamp_plugins::{Host, Manifest, Package, Registry};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Default)]
struct Player(Vec<String>);

impl Host for Player {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match method {
            "playback.command" => self.0.push(params["command"].as_str().unwrap().into()),
            "input.key" => self.0.push(params["key"].as_str().unwrap().into()),
            _ => panic!("Unexpected call {method}"),
        }
        Ok(json!({"accepted":true}))
    }
}

fn install() -> (Registry, Package) {
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let payload = std::fs::read(env!("CARGO_BIN_EXE_honeyamp-gamepad")).unwrap();
    let package = Package::build(&manifest, &payload).unwrap();
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    registry.install(&package, "local").unwrap();
    (registry, package)
}

#[test]
fn manifest_exposes_commands_and_lets_users_disable_startup() {
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let settings = &manifest.settings;
    assert_eq!(manifest.actions["listen"].command.as_deref(), Some("toggle-gamepad"));
    assert_eq!(manifest.actions["identify"].command.as_deref(), Some("identify-gamepad"));
    assert_eq!(manifest.actions["listen"].start_when.as_deref(), Some("startup"));
    assert!(manifest.actions["identify"].start_when.is_none());
    assert_eq!(settings["startup"].default, true);
    assert!(settings["startup"].accepts(&json!(false)));
}

#[test]
#[ignore = "the release executable fits the 16 MiB package limit"]
fn local_update_keeps_manual_start_and_bindings_but_requires_fresh_approval() {
    let mut manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let payload = std::fs::read(env!("CARGO_BIN_EXE_honeyamp-gamepad")).unwrap();
    let current = Package::build(&manifest, &payload).unwrap();
    manifest.version = "0.4.1".parse().unwrap();
    manifest.settings.get_mut("rb").unwrap().default = json!("Next");
    let old = Package::build(&manifest, &payload).unwrap();
    let id = &manifest.id;
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    registry.install(&old, "local").unwrap();
    registry.approve(id, old.digest()).unwrap();
    registry.set_setting(id, "startup", Some(json!(false))).unwrap();
    registry.set_setting(id, "with-lb", Some(json!("Artists"))).unwrap();
    registry.install(&current, "local").unwrap();
    assert!(!registry.get(id).unwrap().enabled);
    assert!(registry.approve(id, old.digest()).is_err());
    registry.approve(id, current.digest()).unwrap();
    let updated = registry.get(id).unwrap();
    assert!(updated.enabled);
    assert_eq!(updated.settings["startup"], false);
    assert_eq!(updated.settings["rb"], "Next view");
    assert_eq!(updated.settings["with-lb"], "Artists");
}

#[test]
#[ignore = "the release executable fits the 16 MiB package limit"]
fn installed_gamepad_requires_approval_and_respects_remapping() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    let mut player = Player::default();
    let frames = json!({"frames":[{"ms":0,"levels":{}},{"ms":40,"levels":{"rt":100}}]});
    assert!(registry.invoke(id, "simulate", frames.clone(), &mut player).is_err());
    registry.approve(id, package.digest()).unwrap();
    assert_eq!(registry.invoke(id, "simulate", frames.clone(), &mut player).unwrap()["sent"], "Next");
    registry.set_setting(id, "rt", Some(json!("Pause"))).unwrap();
    assert_eq!(registry.invoke(id, "simulate", frames.clone(), &mut player).unwrap()["sent"], "Pause");
    registry.revoke(id).unwrap();
    assert!(registry.invoke(id, "simulate", frames, &mut player).is_err());
    assert_eq!(player.0, ["next", "pause"]);
}

#[test]
#[ignore = "the release executable fits the 16 MiB package limit"]
fn resident_is_exclusive_and_releases_the_profile() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    let digest = package.digest();
    let profile = tempfile::tempdir().unwrap();
    let context = json!({"focused":false,"data_dir":profile.path()});
    let mut player = Player::default();
    registry.approve(id, digest).unwrap();
    let mut service = registry.resident(id, digest, "listen").unwrap();
    let idle = service.step(context.clone(), &mut player).unwrap();
    assert!(idle["next_ms"].as_u64().unwrap() >= 100);
    assert!(idle.get("progress").is_none());
    let mut other = registry.resident(id, digest, "identify").unwrap();
    assert!(other.step(context.clone(), &mut player).unwrap_err().contains("Stop Gamepad"));
    drop(other);
    drop(service);
    let mut check = registry.resident(id, digest, "identify").unwrap();
    assert!(check.step(context.clone(), &mut player).unwrap()["progress"]["message"].is_string());
    drop(check);
    let mut restarted = registry.resident(id, digest, "listen").unwrap();
    assert!(restarted.step(context, &mut player).unwrap().get("progress").is_none());
    assert!(player.0.is_empty());
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn installed_service_sends_hints_only_when_the_host_supports_them() {
    #[derive(Default)]
    struct Hints(Vec<Value>);
    impl Host for Hints {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert!(matches!(method, "input.key" | "playback.command"));
            self.0.push(params["controller"].clone());
            Ok(json!({"accepted":true}))
        }
    }

    let (mut registry, package) = install();
    let id = &package.manifest().id;
    let profile = tempfile::tempdir().unwrap();
    let mut hints = Hints::default();
    registry.approve(id, package.digest()).unwrap();
    let mut service = registry.resident(id, package.digest(), "listen").unwrap();
    let mut context = json!({"focused":true,"data_dir":profile.path()});
    let frames = ["", "", "a", "", "x", "", "a", "", "a", "", "a", "", "start", "", "x"];
    for (index, key) in frames.iter().enumerate() {
        if index == 4 {
            context["controller_hints"] = json!(true);
        }
        if index == 7 {
            context["editing"] = json!(true);
            context["focus_id"] = json!(42);
        }
        if index == 9 {
            context["controller_field_hints"] = json!(true);
        }
        let frame = if key.is_empty() { json!({}) } else { json!({(*key):100}) };
        std::fs::write(profile.path().join("virtual.json"), frame.to_string()).unwrap();
        service.step(context.clone(), &mut hints).unwrap();
        if index == 0 {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    assert_eq!(hints.0.len(), 6);
    assert!(hints.0[0].is_null());
    assert_eq!(hints.0[1]["play-pause"], "x");
    assert_eq!(hints.0[1]["enter"], "a");
    assert_eq!(hints.0[1], hints.0[2]);
    assert!(hints.0[1].get("editing").is_none());
    assert_eq!(hints.0[1]["shift+enter"], "start");
    assert_eq!(hints.0[3]["enter"], "a");
    assert!(hints.0[3].get("shift+enter").is_none());
    // input.key and playback.command carry the same map for players with field hints.
    assert_eq!(hints.0[4], hints.0[5]);
    assert_eq!(hints.0[4]["shift+enter"], "start");
    assert_eq!(hints.0[4]["editing"]["enter"], "a");
    assert!(hints.0[4]["editing"].get("shift+enter").is_none());
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn virtual_hotplug_and_focus_use_the_installed_service() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    let profile = tempfile::tempdir().unwrap();
    let mut player = Player::default();
    registry.approve(id, package.digest()).unwrap();
    let mut service = registry.resident(id, package.digest(), "listen").unwrap();
    let mut turn = |focused: bool, frame: Value| {
        std::fs::write(profile.path().join("virtual.json"), frame.to_string()).unwrap();
        let reply = service.step(json!({"focused":focused,"data_dir":profile.path()}), &mut player).unwrap();
        assert!(reply["next_ms"].is_number());
        assert!(reply.get("progress").is_none());
        std::thread::sleep(Duration::from_millis(45));
    };
    turn(true, json!({}));
    turn(true, json!({}));
    turn(true, json!({"x":100}));
    turn(true, json!({"x":100}));
    turn(false, json!({}));
    turn(false, json!({"right":100}));
    turn(true, json!({"right":100}));
    turn(true, json!({}));
    turn(true, json!({"right":100}));
    turn(true, Value::Null);
    turn(true, json!({"x":100}));
    turn(true, json!({"x":100}));
    turn(true, json!({}));
    turn(true, json!({"r-down":100}));
    assert_eq!(player.0, ["play-pause", "right", "pagedown"]);
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn identify_waits_for_neutral_after_open_focus_change_and_reconnect() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    registry.approve(id, package.digest()).unwrap();
    let profile = tempfile::tempdir().unwrap();
    let mut service = registry.resident(id, package.digest(), "identify").unwrap();
    let mut player = Player::default();
    let mut turn = |focused, frame: Value| {
        std::fs::write(profile.path().join("virtual.json"), frame.to_string()).unwrap();
        service.step(json!({"focused":focused,"data_dir":profile.path()}), &mut player).unwrap()
    };
    let release = "Release all controls and center both sticks";
    let held = json!({"x":100});
    assert_eq!(turn(true, held.clone())["progress"]["message"], release);
    std::thread::sleep(Duration::from_millis(50));
    assert!(turn(true, held.clone()).get("message").is_none());
    assert!(turn(true, json!({"lt":50})).get("progress").is_none());
    assert_eq!(turn(true, json!({}))["progress"]["message"], "Press a control");
    assert_eq!(turn(false, held.clone())["progress"]["message"], "Waiting for focus");
    assert_eq!(turn(true, held.clone())["progress"]["message"], release);
    assert_eq!(turn(true, Value::Null)["progress"]["message"], "Waiting for a controller");
    assert_eq!(turn(true, held.clone())["progress"]["message"], release);
    std::thread::sleep(Duration::from_millis(50));
    assert!(turn(true, held.clone()).get("message").is_none());
    assert_eq!(turn(true, json!({}))["progress"]["message"], "Press a control");
    assert_eq!(turn(true, held)["message"], "X → Toggle");
    assert!(player.0.is_empty());
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn identify_reports_the_same_remapping_that_listen_sends() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    let digest = package.digest();
    registry.approve(id, digest).unwrap();
    registry.set_setting(id, "x", Some(json!("Go to queue"))).unwrap();
    let profile = tempfile::tempdir().unwrap();
    let frame = profile.path().join("virtual.json");
    let context = json!({"focused":true,"data_dir":profile.path()});
    let mut player = Player::default();
    for action in ["identify", "listen"] {
        let mut service = registry.resident(id, digest, action).unwrap();
        std::fs::write(&frame, "{}").unwrap();
        let first = service.step(context.clone(), &mut player).unwrap();
        assert_eq!(first.get("progress").is_some(), action == "identify");
        std::thread::sleep(Duration::from_millis(50));
        service.step(context.clone(), &mut player).unwrap();
        std::fs::write(&frame, r#"{"x":100}"#).unwrap();
        let reply = service.step(context.clone(), &mut player).unwrap();
        if action == "identify" {
            assert_eq!(reply["message"], "X → Go to queue");
            assert!(player.0.is_empty());
        } else {
            assert_eq!(player.0, ["g"]);
            assert!(reply.get("progress").is_none());
            service.step(context.clone(), &mut player).unwrap();
            assert_eq!(player.0, ["g", "q"]);
        }
    }
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn settings_refresh_waits_for_a_fresh_input_context() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    registry.approve(id, package.digest()).unwrap();
    let profile = tempfile::tempdir().unwrap();
    let mut service = registry.resident(id, package.digest(), "listen").unwrap();
    let mut player = Player::default();
    let mut turn = |blocked, frame: Value| {
        std::fs::write(profile.path().join("virtual.json"), frame.to_string()).unwrap();
        let context = json!({"focused":true,"input_blocked":blocked,"data_dir":profile.path()});
        service.step(context, &mut player).unwrap();
    };
    turn(false, json!({}));
    std::thread::sleep(Duration::from_millis(50));
    turn(false, json!({}));
    // The next step fetches settings. The window becomes protected before the next tick.
    std::thread::sleep(Duration::from_secs(1));
    turn(false, json!({"x":100}));
    turn(true, json!({"x":100}));
    turn(false, json!({"x":100}));
    turn(false, json!({}));
    turn(false, json!({"rt":100}));
    assert_eq!(player.0, ["next"]);
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn blocked_input_cancels_pending_taps_shortcuts_and_repeats() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    registry.approve(id, package.digest()).unwrap();
    registry.set_setting(id, "hold-a", Some(json!("Play selection"))).unwrap();
    let profile = tempfile::tempdir().unwrap();
    let mut service = registry.resident(id, package.digest(), "listen").unwrap();
    let mut player = Player::default();
    let mut turn = |blocked, field, levels: Value| {
        std::fs::write(profile.path().join("virtual.json"), levels.to_string()).unwrap();
        let context = json!({
            "focused":true, "input_blocked":blocked, "editing":field != 0,
            "focus_id":field, "data_dir":profile.path()
        });
        service.step(context, &mut player).unwrap();
    };
    turn(false, 0, json!({}));
    std::thread::sleep(Duration::from_millis(50));
    turn(false, 0, json!({}));
    turn(false, 0, json!({"a":100}));
    turn(true, 0, json!({}));
    turn(true, 0, json!({"x":100}));
    turn(false, 0, json!({"x":100}));
    turn(false, 0, json!({}));
    turn(false, 0, json!({"rb":100}));
    turn(true, 0, json!({}));
    turn(false, 0, json!({}));
    turn(false, 0, json!({"r-down":100}));
    turn(true, 0, json!({"r-down":100}));
    turn(false, 0, json!({"r-down":50}));
    turn(false, 0, json!({"r-down":100}));
    turn(true, 9, json!({}));
    turn(true, 9, json!({"up":100}));
    turn(false, 9, json!({"up":100}));
    turn(false, 0, json!({}));
    turn(false, 0, json!({"x":100}));
    assert_eq!(player.0, ["g", "pagedown", "play-pause"]);
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn shortcut_stops_on_rejection_focus_change_or_unplug() {
    #[derive(Default)]
    struct Window(Vec<String>);
    impl Host for Window {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "input.key");
            self.0.push(params["key"].as_str().unwrap().into());
            Ok(json!({"accepted":self.0.len() != 1}))
        }
    }

    let (mut registry, package) = install();
    let id = &package.manifest().id;
    registry.approve(id, package.digest()).unwrap();
    let profile = tempfile::tempdir().unwrap();
    let mut service = registry.resident(id, package.digest(), "listen").unwrap();
    let mut window = Window::default();
    let mut turn = |editing, field, levels: Value| {
        std::fs::write(profile.path().join("virtual.json"), levels.to_string()).unwrap();
        let context = json!({"focused":true,"editing":editing,"focus_id":field,"data_dir":profile.path()});
        service.step(context, &mut window).unwrap();
    };
    let chord = json!({"rb":100});
    turn(false, 0, json!({}));
    std::thread::sleep(Duration::from_millis(50));
    turn(false, 0, json!({}));
    turn(false, 0, chord.clone()); // The host rejects the prefix.
    turn(false, 0, json!({}));
    turn(false, 0, chord.clone());
    turn(true, 7, json!({})); // The second key must not reach a new field.
    turn(true, 0, json!({}));
    turn(true, 0, json!({"x":100})); // Incomplete editing context is not navigation.
    turn(false, 0, json!({}));
    turn(false, 0, chord.clone());
    turn(false, 0, Value::Null);
    turn(false, 0, chord.clone());
    std::thread::sleep(Duration::from_millis(50));
    turn(false, 0, chord.clone());
    turn(false, 0, json!({}));
    turn(false, 0, chord);
    turn(false, 0, json!({}));
    assert_eq!(window.0, ["g", "g", "g", "g", "t"]);
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn installed_service_scopes_replacements_to_the_active_field() {
    #[derive(Default)]
    struct Editor(Vec<Value>);
    impl Host for Editor {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "input.text");
            self.0.push(params);
            if self.0.len() == 2 {
                return Ok(json!({"accepted":false}));
            }
            Ok(json!({"accepted":true,"replace_id":self.0.len()}))
        }
    }

    let (mut registry, package) = install();
    let id = &package.manifest().id;
    let profile = tempfile::tempdir().unwrap();
    let mut editor = Editor::default();
    registry.approve(id, package.digest()).unwrap();
    registry.set_setting(id, "ls", Some(json!("Type"))).unwrap();
    let mut service = registry.resident(id, package.digest(), "listen").unwrap();
    for (field, key) in [
        (1, ""),
        (1, ""),
        (1, "ls"),
        (1, ""),
        (1, "up"),
        (1, ""),
        (1, "up"), // Rejected replacement. Ignore the held control.
        (1, "up"),
        (1, ""),
        (1, "ls"),
        (1, ""),
        (1, "up"),
        (2, ""),
        (2, "ls"),
        (2, ""),
        (2, "up"),
    ] {
        let frame = if key.is_empty() { json!({}) } else { json!({key:100}) }.to_string();
        std::fs::write(profile.path().join("virtual.json"), frame).unwrap();
        let context = json!({"focused":true,"editing":true,"focus_id":field,"data_dir":profile.path()});
        let reply = service.step(context, &mut editor).unwrap();
        assert!(reply.get("progress").is_none());
        std::thread::sleep(Duration::from_millis(45));
    }
    assert_eq!(
        editor.0,
        [
            json!({"focus_id":1,"text":"a"}),
            json!({"focus_id":1,"text":"b","replace_id":1}),
            json!({"focus_id":1,"text":"a"}),
            json!({"focus_id":2,"text":"a"}),
        ]
    );
}

#[test]
fn broker_eof_finishes_a_live_session() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    let profile = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_honeyamp-gamepad"))
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    let req = json!({"api":1,"method":"action.run","params":{"action":"listen","context":{"focused":false,"data_dir":profile.path()}}});
    writeln!(input, "{req}").unwrap();
    output.read_line(&mut line).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["result"]["$call"]["method"], "settings.get");
    drop(input);
    for _ in 0..100 {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    panic!("listener survived EOF");
}
