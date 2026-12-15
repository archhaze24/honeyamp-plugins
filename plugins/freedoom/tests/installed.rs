#![cfg(prboom)]

use std::{env, fs, io::Write, path::Path};

use honeyamp_plugins::{Host, Manifest, Package, Registry};
use serde_json::{Value, json};

struct TestHost;
impl Host for TestHost {
    fn call(&mut self, method: &str, _: Value) -> Result<Value, String> {
        panic!("Unexpected host call {method}");
    }
}

#[test]
#[ignore = "requires FREEDOOM_WAD"]
fn installed_job() {
    let wad = env::var("FREEDOOM_WAD").unwrap();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let exe = fs::read(env!("CARGO_BIN_EXE_honeyamp-freedoom")).unwrap();
    let package = Package::build(&manifest, &exe).unwrap();
    let mut registry = Registry::open(Path::new(":memory:")).unwrap();
    let id = &manifest.id;
    registry.install(&package, "local").unwrap();
    assert!(registry.resident(id, package.digest(), "check").is_err());
    registry.approve(id, package.digest()).unwrap();
    registry.set_setting(id, "wad", Some(json!(wad))).unwrap();
    let mut job = registry.resident(id, package.digest(), "check").unwrap();
    let mut step = || job.step(json!({"focused":true}), &mut TestHost).unwrap();
    assert_eq!(step()["next_ms"], 16);
    for done in 1..140 {
        assert_eq!(step()["progress"]["done"], done);
    }
    let result = step();
    println!("{result}");
    assert!(result["message"].as_str().unwrap().contains("140 frames at 320x200"));
    if let Some(output) = env::var_os("FREEDOOM_PACKAGE") {
        fs::File::create_new(output).unwrap().write_all(package.bytes()).unwrap();
    }
}
