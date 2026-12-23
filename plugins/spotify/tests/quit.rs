//! Linux with xdotool, a private X display and a private D-Bus session:
//! HONEYAMP_BIN=/path/to/honeyamp CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked -p honeyamp-spotify --test quit -- --ignored
#![cfg(target_os = "linux")]

use honeyamp_plugins::{Manifest, Package, Registry};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    os::unix::fs::PermissionsExt,
    process::{Child, Command},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

struct Player(Child);

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(description: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !ready() {
        assert!(Instant::now() < deadline, "timed out waiting for {description}");
        thread::sleep(Duration::from_millis(100));
    }
}

fn soloist(listener: TcpListener, quitting: mpsc::Receiver<()>) {
    let (stream, _) = listener.accept().unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut ws = tungstenite::accept(stream).unwrap();
    let send = |ws: &mut tungstenite::WebSocket<_>, data: Value| {
        ws.send(tungstenite::Message::text(data.to_string())).unwrap();
    };
    send(&mut ws, json!({"type":"auth_state","logged_in":true,"is_active":true}));
    let snapshot = |playing: bool| {
        json!({"type":"playback_state","is_active":true,
        "status":if playing {"playing"} else {"paused"},
        "item":{"decorations":{"identity":{"name":"Quit fixture"}}},
        "available_actions":{"play":{},"pause":{}}})
    };
    let mut playing = false;
    send(&mut ws, snapshot(playing));
    loop {
        let message = ws.read().expect("Soloist disconnected before pause");
        let request: Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
        if request == json!({"type":"command","command":"get_state"}) {
            send(&mut ws, snapshot(playing));
            continue;
        }
        let expected = if playing { "pause" } else { "play" };
        assert_eq!(request, json!({"type":"command","command":expected}));
        if playing {
            quitting.try_recv().expect("pause arrived before quit");
        }
        send(&mut ws, json!({"type":"command_result","command":expected}));
        if playing {
            return;
        }
        playing = true;
    }
}

#[test]
#[ignore = "requires HONEYAMP_BIN, a Linux display and a plugin binary below 16 MiB"]
fn quit_pauses_installed_soloist() {
    let bin = std::env::var_os("HONEYAMP_BIN").expect("set HONEYAMP_BIN to the honeyamp executable");
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    fs::set_permissions(root, fs::Permissions::from_mode(0o700)).unwrap();
    let data = root.join("data/honeyamp");
    let config = root.join("config/honeyamp");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("config.toml"), "[network]\nenabled = true\n").unwrap();
    fs::create_dir_all(&data).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let mut manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
    manifest["account"]["client_id"] = "0".repeat(32).into();
    let manifest = Manifest::parse(&serde_json::to_vec(&manifest).unwrap()).unwrap();
    let binary = fs::read(env!("CARGO_BIN_EXE_honeyamp-spotify")).unwrap();
    let package = Package::build(&manifest, &binary).unwrap();
    let id = manifest.id.as_str();
    let mut registry = Registry::open(&data.join("plugins.sqlite")).unwrap();
    registry.install(&package, "local").unwrap();
    registry.approve(id, package.digest()).unwrap();
    registry.set_setting(id, "soloist-port", Some(json!(port))).unwrap();
    registry.set_setting(id, "soloist-consent", Some(json!(true))).unwrap();
    drop(registry);

    let host = || {
        let mut cmd = Command::new(&bin);
        cmd.env("HOME", root)
            .env("XDG_RUNTIME_DIR", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_CACHE_HOME", root.join("cache"))
            .env("XDG_STATE_HOME", root.join("state"));
        cmd
    };
    let mut player = Player(host().arg("--null-audio").spawn().unwrap());
    let state = || {
        let output = host().args(["api", "player.state"]).output().unwrap();
        serde_json::from_slice::<Value>(&output.stdout).unwrap_or_default()["result"].clone()
    };
    wait_for("player startup", || {
        assert!(player.0.try_wait().unwrap().is_none(), "player exited during startup");
        state().is_object()
    });
    // Skip first-run setup in this disposable profile. Until then the host
    // withholds network consent even when config.toml enables it.
    let pid = player.0.id().to_string();
    wait_for("welcome window", || {
        Command::new("xdotool").args(["search", "--onlyvisible", "--pid", &pid]).output().unwrap().status.success()
    });
    thread::sleep(Duration::from_millis(650));
    assert!(
        Command::new("xdotool")
            .args(["search", "--onlyvisible", "--pid", &pid, "windowfocus", "key", "--delay", "100", "Left", "Return"])
            .status()
            .unwrap()
            .success()
    );
    thread::sleep(Duration::from_millis(500));
    let (quit, quitting) = mpsc::channel();
    let server = thread::spawn(move || soloist(listener, quitting));
    assert!(host().args(["cmd", "plugin", id, "soloist-session"]).status().unwrap().success());
    wait_for("external session", || state()["external"]["title"] == "Quit fixture");
    assert!(host().args(["cmd", "play"]).status().unwrap().success());
    wait_for("confirmed playback", || state()["external"]["playing"] == true);
    quit.send(()).unwrap();
    assert!(host().arg("quit").status().unwrap().success());
    wait_for("player exit", || player.0.try_wait().unwrap().is_some());
    assert!(player.0.wait().unwrap().success());
    server.join().unwrap();
}
