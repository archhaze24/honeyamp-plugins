use honeyamp_plugins::{Host, Manifest, Package, Permission, Registry, source};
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
    assert_eq!(id, "honeyamp.navidrome");
    let digest = package.digest();
    registry.install(&package, "file").unwrap();
    let describe = |registry: &Registry| registry.invoke_source(id, digest, &source::Request::Describe, &mut Offline);
    assert!(describe(&registry).is_err());
    registry.approve(id, digest).unwrap();
    registry.select(source::SOURCE, Some(id)).unwrap();
    assert_eq!(describe(&registry).unwrap().into_value()["tabs"][0]["id"], "tracks");
    let mut hosts = manifest.permissions.iter().filter_map(|permission| match permission {
        Permission::Network(host) => Some(host.as_str()),
        _ => None,
    });
    let server = hosts.next().unwrap();
    assert!(hosts.next().is_none());
    assert!(registry.stream_allowed(id, digest, server));
    assert!(!registry.stream_allowed(id, digest, &format!("other.{server}")));
    assert!(!registry.stream_allowed(id, [0; 32], server));
    for host in ["localhost", "127.0.0.1", "::1", "192.168.1.1", "fd00::1"] {
        assert!(!registry.stream_allowed(id, digest, host));
    }
    if server == "music.example.org" {
        let track = "music.example.org:track:7";
        assert!(registry.resolve_queued(id, digest, track, &mut Offline).unwrap_err().starts_with("Rebuild"));
    }
    registry.revoke(id).unwrap();
    assert!(!registry.stream_allowed(id, digest, server));
    assert!(describe(&registry).is_err());
}
