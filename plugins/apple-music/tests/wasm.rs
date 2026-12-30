#![cfg(not(target_arch = "wasm32"))]

mod support;

use honeyamp_plugins::{
    Host, Manifest, Package,
    source::{Reply, Request},
};
use serde_json::{Value, json};
use std::path::PathBuf;

struct Store(Vec<(&'static str, Value)>);

impl Host for Store {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let (path, body) = self.0.remove(0);
        assert_eq!(method, "http.get");
        assert_eq!(params["host"], "itunes.apple.com");
        assert_eq!(params["path"], path);
        assert_eq!(params["include_status"], true);
        Ok(json!({"text":body.to_string(),"status":200}))
    }
}

#[test]
#[ignore = "build apple-music.wasm for wasm32-unknown-unknown in release mode first"]
fn catalog_and_offline_bookmarks_in_the_player() {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()));
    let wasm = std::fs::read(target.join("wasm32-unknown-unknown/release/apple-music.wasm")).unwrap();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let package = Package::build(&manifest, &wasm).unwrap();
    let digest = package.digest();
    let id = manifest.id.as_str();
    let registry = support::upgrade(&package, "bookmark", "bookmarks", &mut Store(Vec::new()));
    let song = json!({"wrapperType":"track","kind":"song","trackId":34,
        "trackName":"Test","artistName":"Example","collectionId":12,"collectionName":"Album",
        "previewUrl":"https://example.org/preview"});
    let mut store = Store(vec![
        (
            "/us/rss/topsongs/limit=25/json",
            json!({"feed":{"entry":[
            {"id":{"attributes":{"im:id":"34"}},"im:name":{"label":"Test"}}]}}),
        ),
        ("/search?term=A%26B&country=us&media=music&entity=song&limit=50", json!({"results":[song]})),
        ("/lookup?id=34&country=jp", json!({"results":[song]})),
        (
            "/lookup?id=12&country=jp&entity=song&limit=200",
            json!({"results":[
            {"wrapperType":"collection","collectionType":"Album","collectionId":12,"collectionName":"Album"},song]}),
        ),
    ]);
    let source = |request, host: &mut Store| registry.invoke_source(id, digest, &request, host).unwrap();
    let Reply::Descriptor(descriptor) = source(Request::Describe, &mut store) else { panic!() };
    assert!(descriptor.search && descriptor.external_service.is_none());
    let page = |request, host: &mut Store| match source(request, host) {
        Reply::Page(page) => page.items,
        _ => panic!("expected catalog items"),
    };
    let chart = page(Request::Browse { tab: "topsongs".into(), cursor: None }, &mut store);
    assert_eq!(chart[0].rank, Some(1));
    let search = |q: &str| Request::Search { query: q.into(), cursor: None };
    let results = page(search("A&B"), &mut store);
    assert_eq!(results[0].id, "us:song:34");
    let link = page(search("https://music.apple.com/jp/album/a/12?i=34&tracking=test"), &mut store);
    assert_eq!(link[0].id, "jp:song:34");
    assert!(!link[0].play);
    let album = page(Request::Detail { id: link[1].id.clone(), cursor: None }, &mut store);
    assert_eq!(album[1].id, link[0].id);
    assert!(store.0.is_empty());

    // With no more HTTP fixtures, only local operations can succeed.
    let toggle = |store: &mut Store| registry.invoke_item_action(id, digest, "bookmark", &link[0], store).unwrap();
    assert_eq!(toggle(&mut store)["refresh_tabs"], json!(["bookmarks"]));
    let bookmarks = Request::Browse { tab: "bookmarks".into(), cursor: None };
    let saved = page(bookmarks.clone(), &mut store);
    assert!(saved[0].open && !saved[0].play);
    let opened = registry.invoke_item_action(id, digest, "open", &saved[0], &mut store).unwrap();
    assert_eq!(opened["open_url"], "https://music.apple.com/jp/song/34");
    assert!(manifest.allows_link(opened["open_url"].as_str().unwrap()));
    assert!(!manifest.allows_link("https://music.apple.com.example.org/jp/song/34"));
    toggle(&mut store);
    assert!(page(bookmarks, &mut store).is_empty());
}
