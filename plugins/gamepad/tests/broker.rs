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
#[ignore = "the release executable fits the 16 MiB package limit"]
fn installed_gamepad_requires_approval_and_respects_remapping() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    let mut player = Player::default();
    let frames = json!({"frames":[{"ms":0,"levels":{}},{"ms":40,"levels":{"rb":100}}]});
    assert!(registry.invoke(id, "simulate", frames.clone(), &mut player).is_err());
    registry.approve(id, package.digest()).unwrap();
    assert_eq!(registry.invoke(id, "simulate", frames.clone(), &mut player).unwrap()["sent"], "Next");
    registry.set_setting(id, "rb", Some(json!("Pause"))).unwrap();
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
    assert!(service.step(context.clone(), &mut player).unwrap()["next_ms"].as_u64().unwrap() >= 100);
    let mut other = registry.resident(id, digest, "identify").unwrap();
    assert!(other.step(context.clone(), &mut player).unwrap_err().contains("Stop Gamepad"));
    drop(other);
    drop(service);
    let mut restarted = registry.resident(id, digest, "listen").unwrap();
    assert!(restarted.step(context, &mut player).is_ok());
    assert!(player.0.is_empty());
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
    assert_eq!(player.0, ["play-pause", "right", "volume -5"]);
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
    turn(false, json!({"rb":100}));
    assert_eq!(player.0, ["next"]);
}

#[cfg(feature = "virtual-controller")]
#[test]
#[ignore = "run with --release --features virtual-controller"]
fn blocked_input_cancels_pending_taps_shortcuts_and_repeats() {
    let (mut registry, package) = install();
    let id = &package.manifest().id;
    registry.approve(id, package.digest()).unwrap();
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
    turn(false, 0, json!({"back":100,"rt":100}));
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
    assert_eq!(player.0, [",", "volume -5", "play-pause"]);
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
    let chord = json!({"back":100,"rt":100});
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
    assert_eq!(window.0, [",", ",", ",", ",", "n"]);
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
    let mut service = registry.resident(id, package.digest(), "listen").unwrap();
    for (field, pressed) in [
        (1, false),
        (1, false),
        (1, true),
        (1, false),
        (1, true), // Rejected replacement. Ignore the held control.
        (1, true),
        (1, false),
        (1, true),
        (2, false),
        (2, true),
    ] {
        let frame = if pressed { r#"{"up":100}"# } else { "{}" };
        std::fs::write(profile.path().join("virtual.json"), frame).unwrap();
        let context = json!({"focused":true,"editing":true,"focus_id":field,"data_dir":profile.path()});
        service.step(context, &mut editor).unwrap();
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
