use honeyamp_plugins::{Host, Manifest, Package, Registry};
use serde_json::{Value, json};

#[derive(Default)]
struct Player(Vec<String>);

#[cfg(unix)]
#[test]
fn losing_the_broker_ends_the_listener_early() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let mut child = Command::new(env!("CARGO_BIN_EXE_honeyamp-gamepad"))
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let request = json!({"api":1,"method":"resume","params":{"state":{"action":"identify"},"result":{}}});
    child.stdin.take().unwrap().write_all(request.to_string().as_bytes()).unwrap();
    std::thread::sleep(Duration::from_millis(150));
    let start = Instant::now();
    drop(child.stdout.take());
    child.wait().unwrap();
    assert!(start.elapsed() < Duration::from_secs(2));
}

impl Host for Player {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        assert_eq!(params, json!({}));
        self.0.push(method.to_owned());
        Ok(json!({"accepted":true}))
    }
}

#[test]
#[ignore = "run with --release so the executable fits the 16 MiB package limit"]
fn installed_gamepad_requires_approval_and_respects_remapping() {
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let payload = std::fs::read(env!("CARGO_BIN_EXE_honeyamp-gamepad")).unwrap();
    let package = Package::build(&manifest, &payload).unwrap();
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    registry.install(&package, "local").unwrap();
    let id = &manifest.id;
    let mut player = Player::default();
    let frames = json!({"frames":[{"ms":0,"levels":{}},{"ms":40,"levels":{"rb":100}}]});
    assert!(registry.invoke(id, "simulate", frames.clone(), &mut player).is_err());
    registry.approve(id, package.digest()).unwrap();
    assert_eq!(registry.invoke(id, "simulate", frames.clone(), &mut player).unwrap()["sent"], "Next");
    registry.set_setting(id, "rb", Some(json!("Pause"))).unwrap();
    assert_eq!(registry.invoke(id, "simulate", frames.clone(), &mut player).unwrap()["sent"], "Pause");
    registry.revoke(id).unwrap();
    assert!(registry.invoke(id, "simulate", frames, &mut player).is_err());
    assert_eq!(player.0, ["playback.next", "playback.pause"]);
}
