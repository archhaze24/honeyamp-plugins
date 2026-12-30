#![cfg(not(target_arch = "wasm32"))]

use honeyamp_plugins::{
    Host, Manifest, Package, Registry,
    source::{Page, Reply, Request, SOURCE},
};
use serde_json::{Value, json};
use std::path::PathBuf;

const ID: &str = "honeyamp.youtube-music";

struct Offline;

impl Host for Offline {
    fn call(&mut self, method: &str, _: Value) -> Result<Value, String> {
        panic!("unexpected host request: {method}")
    }
}

fn install() -> (Registry, [u8; 32]) {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()));
    let wasm = std::fs::read(target.join("wasm32-unknown-unknown/release/youtube-music.wasm")).unwrap();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    assert_eq!(manifest.permissions.len(), 1);
    assert!(manifest.allows_link("https://music.youtube.com/playlist?list=PL_sample"));
    assert!(!manifest.allows_link("https://music.youtube.com.example.org/test"));
    let package = Package::build(&manifest, &wasm).unwrap();
    let digest = package.digest();
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    registry.install(&package, "local").unwrap();
    assert!(registry.invoke_source(ID, digest, &Request::Describe, &mut Offline).is_err());
    registry.approve(ID, digest).unwrap();
    registry.select(SOURCE, Some(ID)).unwrap();
    (registry, digest)
}

fn page(r: &Registry, d: [u8; 32], q: Request) -> Page {
    let Reply::Page(page) = r.invoke_source(ID, d, &q, &mut Offline).unwrap() else { panic!("expected a page") };
    *page
}

fn browse(tab: &str) -> Request {
    Request::Browse { tab: tab.into(), cursor: None }
}

fn search(query: &str) -> Request {
    Request::Search { query: query.into(), cursor: None }
}

#[test]
#[ignore = "build youtube-music.wasm for wasm32-unknown-unknown in release mode first"]
fn link_actions_require_approval_and_never_resolve_audio() {
    let (mut r, d) = install();
    let Reply::Descriptor(descriptor) = r.invoke_source(ID, d, &Request::Describe, &mut Offline).unwrap() else {
        panic!()
    };
    assert!(descriptor.search && descriptor.external_service.is_none());
    assert_eq!(descriptor.search_actions.0.len(), 5);
    assert!(page(&r, d, browse("bookmarks")).items.is_empty());
    assert_eq!(page(&r, d, browse("link")).form.unwrap().fields.len(), 2);
    let query = page(&r, d, search("A&B + voices"));
    let open = |item| r.invoke_item_action(ID, d, "open", item, &mut Offline).unwrap();
    let toggle = |item| r.invoke_item_action(ID, d, "bookmark", item, &mut Offline).unwrap();
    assert_eq!(open(&query.items[0])["open_url"], "https://music.youtube.com/search?q=A%26B%20%2B%20voices");
    let fields =
        [("title".into(), "Storm".into()), ("url".into(), "https://youtu.be/demo_id0001?si=discard".into())].into();
    let result = page(&r, d, Request::Submit { id: "name".into(), fields, cursor: None });
    let song = &result.items[0];
    assert_eq!(song.title, "Storm");
    assert!(!song.play);
    assert_eq!(open(song)["open_url"], "https://music.youtube.com/watch?v=demo_id0001");
    assert_eq!(toggle(song)["refresh_tabs"], json!(["bookmarks"]));
    assert_eq!(page(&r, d, browse("bookmarks")).items, std::slice::from_ref(song));
    assert_eq!(
        page(&r, d, search("https://music.youtube.com/watch?v=demo_id0001&list=PL123")).items,
        std::slice::from_ref(song)
    );
    assert_eq!(page(&r, d, search("STORM")).items[1], *song);
    assert!(r.invoke_source(ID, d, &search("https://evil.example/playlist?list=PL123"), &mut Offline).is_err());
    toggle(song);
    assert!(page(&r, d, browse("bookmarks")).items.is_empty());
    r.revoke(ID).unwrap();
    assert!(r.invoke_item_action(ID, d, "open", song, &mut Offline).is_err());
}

#[test]
#[ignore = "build youtube-music.wasm for wasm32-unknown-unknown in release mode first"]
fn imports_page_search_and_resume_without_duplicates() {
    let (r, d) = install();
    let import = |songs: Vec<Value>| r.invoke(ID, "import", json!({"songs":songs}), &mut Offline);
    let row = |index: usize| {
        json!({"video":format!("demo{index:07}"),"title":format!("Morning {index}"),
            "artist":"June & River","album":"A storm on the shore"})
    };
    for start in (0..1000).step_by(100) {
        assert_eq!(import((start..start + 100).map(row).collect()).unwrap()["count"], start + 100);
    }
    assert!(import(vec![row(1000)]).is_err());
    let mut renamed = row(0);
    renamed["title"] = json!("Quiet");
    assert!(import(vec![renamed.clone(), json!({"video":"bad"})]).is_err());
    assert_eq!(page(&r, d, browse("songs")).items[0].title, "Morning 0");
    assert_eq!(import(vec![renamed.clone(), renamed]).unwrap()["count"], 1000);
    let mut cursor = None;
    for start in (0..1000).step_by(100) {
        let next = page(&r, d, Request::Browse { tab: "songs".into(), cursor });
        assert_eq!(next.items.len(), 100);
        assert_eq!(next.items[0].id, format!("v:demo{start:07}"));
        cursor = next.next_cursor;
    }
    assert!(cursor.is_none());
    let result = page(&r, d, search("quiet"));
    assert_eq!(result.items[1].title, "Quiet");
    r.invoke_item_action(ID, d, "bookmark", &result.items[1], &mut Offline).unwrap();
    assert_eq!(page(&r, d, search("Quiet")).items.len(), 2);
    let by_album = page(&r, d, search("shore"));
    assert_eq!(by_album.items.len(), 100);
    assert_eq!(by_album.next_cursor.as_deref(), Some("100"));
    assert!(r.invoke(ID, "clear-imported", json!({}), &mut Offline).is_err());
    assert_eq!(page(&r, d, browse("songs")).items.len(), 100);
    assert_eq!(r.invoke(ID, "clear-imported", json!({"confirm":true}), &mut Offline).unwrap()["count"], 0);
    assert!(page(&r, d, browse("songs")).items.is_empty());
    assert_eq!(page(&r, d, browse("bookmarks")).items[0].title, "Quiet");
    assert!(
        r.invoke_source(ID, d, &Request::Search { query: "quiet".into(), cursor: Some("200".into()) }, &mut Offline)
            .is_err()
    );
}
