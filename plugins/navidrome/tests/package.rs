use honeyamp_plugins::{Host, Manifest, Package, Registry, source};
use serde_json::Value;
use std::{fs, path::Path};

struct Offline;

impl Host for Offline {
    fn call(&mut self, _: &str, _: Value) -> Result<Value, String> {
        panic!("Unexpected host operation")
    }
}

#[test]
fn native_package_requires_approval_and_describes_itself_offline() {
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let executable = fs::read(env!("CARGO_BIN_EXE_honeyamp-navidrome")).unwrap();
    let package = Package::build(&manifest, &executable).unwrap();
    let mut registry = Registry::open(Path::new(":memory:")).unwrap();
    let id = &manifest.id;
    let digest = package.digest();
    registry.install(&package, "file").unwrap();
    let describe = |registry: &Registry| registry.invoke_source(id, digest, &source::Request::Describe, &mut Offline);
    assert!(describe(&registry).is_err());
    registry.approve(id, digest).unwrap();
    registry.select(source::SOURCE, Some(id)).unwrap();
    assert_eq!(describe(&registry).unwrap().into_value()["tabs"][0]["id"], "tracks");
    assert!(!registry.stream_allowed(id, digest, "localhost"));
    registry.revoke(id).unwrap();
    assert!(describe(&registry).is_err());
}
