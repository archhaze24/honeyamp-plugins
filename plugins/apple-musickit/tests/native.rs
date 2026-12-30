#[path = "../../apple-music/tests/support/mod.rs"]
mod support;

use honeyamp_plugins::{
    Host, Manifest, Package,
    source::{Reply, Request},
};
use serde_json::{Value, json};

struct Store;

impl Host for Store {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        assert_eq!(method, "http.get");
        assert_eq!(params["host"], "itunes.apple.com");
        assert_eq!(params["path"], "/lookup?id=34&country=jp");
        let body = json!({"results":[{
            "wrapperType":"track","kind":"song","trackId":34,"trackName":"Test",
            "artistId":7,"artistName":"Example","collectionId":12,"collectionName":"Album"
        }]});
        Ok(json!({"text":body.to_string(),"status":200}))
    }
}

#[test]
fn host_offers_play_and_applies_item_permissions_with_the_native_plugin() {
    let exe = std::fs::read(env!("CARGO_BIN_EXE_honeyamp-apple-musickit")).unwrap();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let package = Package::build(&manifest, &exe).unwrap();
    let digest = package.digest();
    let id = manifest.id.as_str();
    let registry = support::upgrade(&package, "queue", "queue", &mut Store);
    let source = |request| registry.invoke_source(id, digest, &request, &mut Store).unwrap();
    let Reply::Descriptor(descriptor) = source(Request::Describe) else { panic!() };
    assert_eq!(descriptor.external_service.as_deref(), Some("session"));
    let link = Request::Search { query: "https://music.apple.com/jp/song/34".into(), cursor: None };
    let Reply::Page(page) = source(link) else { panic!() };
    let song = &page.items[0];
    assert_eq!(song.id, "jp:song:34");
    assert!(song.play && song.allows_action("queue"));
    let artist = &page.items[1];
    let album = &page.items[2];
    for row in [artist, album] {
        assert!(row.open && !row.play && row.allows_action("open") && !row.allows_action("queue"));
        assert!(registry.invoke_item_action(id, digest, "queue", row, &mut Store).is_err());
    }
    let detail = Request::Detail { id: song.id.clone(), cursor: None };
    let Reply::Page(details) = source(detail) else { panic!() };
    assert!(details.items[0].play);
    let action = |name, item| registry.invoke_item_action(id, digest, name, item, &mut Store).unwrap();
    assert_eq!(action("open", album)["open_url"], "https://music.apple.com/jp/album/12");
    assert_eq!(action("queue", song)["refresh_tabs"], json!(["queue"]));
    let queue = Request::Browse { tab: "queue".into(), cursor: None };
    let Reply::Page(saved) = source(queue.clone()) else { panic!() };
    assert!(saved.items[0].play && saved.items[0].open);
    assert_eq!(saved.items[0].id, song.id);
    action("queue", &saved.items[0]);
    let Reply::Page(empty) = source(queue) else { panic!() };
    assert!(empty.items.is_empty());

    let mut session = registry.resident(id, digest, "session").unwrap();
    let error = session.step(json!({"network_allowed":false}), &mut Store).unwrap_err();
    assert!(error.contains("network access"), "{error}");
    #[cfg(not(target_os = "macos"))]
    {
        let mut session = registry.resident(id, digest, "session").unwrap();
        let error = session.step(json!({"network_allowed":true}), &mut Store).unwrap_err();
        assert!(error.contains("macOS"), "{error}");
    }
}
