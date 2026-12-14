use honeyamp_plugins::{Host, Manifest, Package, Registry};
use serde_json::{Value, json};
use std::time::Duration;

// Concurrent broker launches can fail with ETXTBSY on Linux while another
// child inherits a writable executable descriptor. Serialize independent tests,
// keeping both simultaneous residents in the exclusivity test.
static SPAWN: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
    let _guard = SPAWN.lock().unwrap();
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
    let _guard = SPAWN.lock().unwrap();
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
    let _guard = SPAWN.lock().unwrap();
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

#[test]
fn broker_eof_finishes_a_live_session() {
    let _guard = SPAWN.lock().unwrap();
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
