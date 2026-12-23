#![cfg(unix)]
use honeyamp_plugins::{Host, Manifest, Package, Registry};
use serde_json::{Value, json};

struct Player(Value);

impl Host for Player {
    fn call(&mut self, method: &str, _: Value) -> Result<Value, String> {
        assert_eq!(method, "player.state");
        Ok(self.0.clone())
    }
}

#[test]
fn installed_offline_service_reads_only_the_player() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Registry::open(&dir.path().join("profile.db")).unwrap();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let id = "honeyamp.lastfm";
    let bin = env!("CARGO_BIN_EXE_honeyamp-lastfm");
    // Debug symbols can exceed the host's 16 MiB package limit.
    let bytes = if cfg!(debug_assertions) {
        format!("#!/bin/sh\nexec '{}'\n", bin.replace('\'', "'\"'\"'")).into_bytes()
    } else {
        std::fs::read(bin).unwrap()
    };
    let package = Package::build(&manifest, &bytes).unwrap();
    db.install(&package, "local").unwrap();
    db.approve(id, package.digest()).unwrap();
    let mut action = db.resident(id, package.digest(), "preview").unwrap();
    let mut player = Player(json!({"playback":"playing","position_ms":0,"play_id":1,"played_ms":0,"current":{
        "entry_id":1,"id":"x","title":"Sample","artist":"Example","duration_ms":40000
    }}));
    let first = action.step(json!({"data_dir":dir.path()}), &mut player).unwrap();
    assert_eq!(first["progress"]["done"], 0);
    std::thread::sleep(std::time::Duration::from_millis(100));
    player.0["position_ms"] = json!(100);
    player.0["played_ms"] = json!(100);
    let next = action.step(json!({}), &mut player).unwrap();
    assert!(next["progress"]["message"].as_str().unwrap().contains("Starts: 1"));
    player.0["position_ms"] = json!(39000);
    assert_eq!(action.step(json!({}), &mut player).unwrap()["progress"]["done"], 0);
    player.0["play_id"] = json!(2);
    player.0["played_ms"] = json!(0);
    action.step(json!({"network_allowed":false}), &mut player).unwrap();
    player.0["played_ms"] = json!(20000);
    assert_eq!(action.step(json!({}), &mut player).unwrap()["progress"]["done"], 1);
    assert!(!dir.path().join("pending.json").exists());
}
