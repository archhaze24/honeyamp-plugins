//! Run with the release executable or a debug build with debuginfo disabled.
use honeyamp_plugins::{
    Host, Manifest, Package, Registry,
    manifest::Account,
    source::{Reply, Request, SOURCE},
};
use serde_json::{Value, json};

#[derive(Default)]
struct AccountFixture {
    calls: Vec<Value>,
    signed_in: bool,
}

impl Host for AccountFixture {
    fn call(&mut self, _: &str, _: Value) -> Result<Value, String> {
        panic!("unexpected host call")
    }
    fn account_request(
        &mut self,
        account: &Account,
        _: &str,
        params: Value,
        current: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        assert!(current());
        assert_eq!(account.api_host, "api.spotify.com");
        self.calls.push(params.clone());
        if !self.signed_in {
            return Err("Sign in to this music service.".into());
        }
        match params["path"].as_str().unwrap() {
            "/v1/me/tracks?limit=10&offset=0" => {
                let body = json!({"items":[{"track":{"type":"track","name":"Example","id":"0123456789012345678901","duration_ms":90000}}]});
                Ok(json!({"status":200,"text":body.to_string()}))
            }
            "/v1/me/player/play" | "/v1/me/player/queue?uri=spotify%3Atrack%3A0123456789012345678901" => {
                Ok(json!({"status":204}))
            }
            _ => panic!("unexpected route"),
        }
    }
}

#[test]
#[ignore = "requires a native executable below the 16 MiB package limit"]
fn installed_catalog_and_connect() {
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    let mut api = AccountFixture::default();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let binary = std::fs::read(env!("CARGO_BIN_EXE_honeyamp-spotify")).unwrap();
    let package = Package::build(&manifest, &binary).unwrap();
    let id = manifest.id.as_str();
    let digest = package.digest();
    registry.install(&package, "local").unwrap();
    registry.approve(id, digest).unwrap();
    registry.select(SOURCE, Some(id)).unwrap();
    let browse = |tab: &str, host: &mut AccountFixture| {
        registry.invoke_source(id, digest, &Request::Browse { tab: tab.into(), cursor: None }, host).unwrap()
    };
    let Reply::Page(page) = browse("albums", &mut api) else { panic!() };
    assert_eq!(page.items[0].id, "retry-albums");
    api.signed_in = true;
    let Reply::Page(page) = browse("liked", &mut api) else { panic!() };
    let track = &page.items[0];
    assert_eq!(track.title, "Example");
    assert!(!track.play);
    for action in ["play-item", "queue-item"] {
        registry.invoke_item_action(id, digest, action, track, &mut api).unwrap();
    }
    assert_eq!(api.calls[2]["body"]["uris"][0], "spotify:track:0123456789012345678901");
    assert_eq!(api.calls[3]["method"], "POST");
    registry.revoke(id).unwrap();
    assert!(registry.invoke_item_action(id, digest, "play-item", track, &mut api).is_err());
    assert_eq!(api.calls.len(), 4);
}
