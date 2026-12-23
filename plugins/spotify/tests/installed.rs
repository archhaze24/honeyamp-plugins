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
            "/v1/me/player" => {
                let player = json!({"is_playing":false,"progress_ms":0,"item":{"id":"0123456789012345678901","type":"track","name":"Example","duration_ms":90000}});
                Ok(json!({"status":200,"text":player.to_string()}))
            }
            "/v1/me/player/pause" => Ok(json!({"status":204})),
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
    let error = registry
        .invoke_source(id, digest, &Request::Browse { tab: "albums".into(), cursor: None }, &mut api)
        .unwrap_err();
    assert_eq!(error, "Run :spotify login, then reopen this tab.");
    api.signed_in = true;
    let Reply::Page(page) = browse("liked", &mut api) else { panic!() };
    let track = &page.items[0];
    assert_eq!(track.title, "Example");
    assert!(track.play);
    let Reply::Descriptor(descriptor) = registry.invoke_source(id, digest, &Request::Describe, &mut api).unwrap()
    else {
        panic!()
    };
    assert_eq!(descriptor.external_service.as_deref(), Some("connect-session"));
    for action in ["play-item", "queue-item"] {
        registry.invoke_item_action(id, digest, action, track, &mut api).unwrap();
    }
    assert_eq!(api.calls[2]["body"]["uris"][0], "spotify:track:0123456789012345678901");
    assert_eq!(api.calls[3]["method"], "POST");
    {
        let mut service = registry.resident(id, digest, "connect-session").unwrap();
        let first = service.step(json!({"network_allowed":true}), &mut api).unwrap();
        assert_eq!(first["external"]["title"], "Example");
        service.step(json!({"external_control":{"command":"acquired"}}), &mut api).unwrap();
        service
            .step(json!({"external_control":{"command":"play_item","kind":"track","id":track.id}}), &mut api)
            .unwrap();
        assert_eq!(api.calls.last().unwrap()["body"]["uris"][0], "spotify:track:0123456789012345678901");
        service.step(json!({"external_control":{"command":"stop"}}), &mut api).unwrap();
        assert_eq!(api.calls.last().unwrap()["path"], "/v1/me/player/pause");
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    registry.set_setting(id, "soloist-port", Some(json!(port))).unwrap();
    assert!(registry.invoke_item_action(id, digest, "soloist-play-item", track, &mut api).is_err());
    listener.set_nonblocking(true).unwrap();
    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    listener.set_nonblocking(false).unwrap();
    registry.set_setting(id, "soloist-consent", Some(json!(true))).unwrap();
    let server = std::thread::spawn(move || {
        for (index, expected) in
            ["play", "add_to_queue", "get_queue", "get_queue", "status", "play", "skip_next", "skip_prev", "seek"]
                .into_iter()
                .enumerate()
        {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            let send = |ws: &mut tungstenite::WebSocket<_>, data: Value| {
                ws.send(tungstenite::Message::text(data.to_string())).unwrap();
            };
            send(&mut socket, json!({"type":"auth_state","logged_in":true,"is_active":true}));
            send(
                &mut socket,
                json!({"type":"playback_state","is_active":true,"status":"paused",
                       "available_actions":{"play":{},"add_to_queue":{},"skip_next":{},"skip_prev":{},"seek":{}}}),
            );
            if expected == "status" {
                continue;
            }
            let request: Value = serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(request["type"], "command");
            assert_eq!(request["command"], expected);
            let uri = "spotify:track:0123456789012345678901";
            if expected == "get_queue" {
                assert_eq!(request["limit"], 0);
                let entry = json!({"uid":uri,"source":"queue","item":{"uri":uri,"decorations":{"identity":{"name":"Same track"}}}});
                send(&mut socket, json!({"type":"queue_changed","upcoming":vec![entry;53]}));
            } else {
                if expected == "seek" {
                    assert_eq!(request["position_ms"], 0);
                }
                if index < 2 {
                    assert_eq!(request["uri"], uri);
                } else {
                    assert!(request.get("uri").is_none());
                }
                send(&mut socket, json!({"type":"command_result","command":expected}));
            }
        }
    });
    for action in ["soloist-play-item", "soloist-queue-item"] {
        registry.invoke_item_action(id, digest, action, track, &mut api).unwrap();
    }
    let mut cursor = None;
    for size in [50, 3] {
        let request = Request::Browse { tab: "soloist".into(), cursor };
        let Reply::Page(page) = registry.invoke_source(id, digest, &request, &mut api).unwrap() else { panic!() };
        assert_eq!(page.items.len(), size);
        assert!(page.items.iter().all(|item| item.id == track.id && !item.play && item.title == "Same track"));
        cursor = page.next_cursor;
    }
    assert!(cursor.is_none());
    let status = registry.invoke_action(id, "soloist-status", &mut api).unwrap();
    assert!(status["message"].as_str().unwrap().contains("paused"));
    for action in ["soloist-play", "soloist-next", "soloist-previous", "soloist-restart"] {
        registry.invoke_action(id, action, &mut api).unwrap();
    }
    server.join().unwrap();
    let before_revoke = api.calls.len();
    registry.revoke(id).unwrap();
    assert!(registry.invoke_item_action(id, digest, "play-item", track, &mut api).is_err());
    assert_eq!(api.calls.len(), before_revoke);
}

#[test]
#[ignore = "requires a native executable below the 16 MiB package limit"]
fn installed_soloist_service() {
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    let mut api = AccountFixture::default();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let binary = std::fs::read(env!("CARGO_BIN_EXE_honeyamp-spotify")).unwrap();
    let package = Package::build(&manifest, &binary).unwrap();
    let id = manifest.id.as_str();
    let digest = package.digest();
    registry.install(&package, "local").unwrap();
    registry.approve(id, digest).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    registry.set_setting(id, "soloist-port", Some(json!(listener.local_addr().unwrap().port().to_string()))).unwrap();
    let start = || registry.resident(id, digest, "soloist-session").unwrap();
    assert!(start().step(json!({}), &mut api).is_err());
    listener.set_nonblocking(true).unwrap();
    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    listener.set_nonblocking(false).unwrap();
    registry.set_setting(id, "soloist-consent", Some(json!(true))).unwrap();
    let mut service = registry.resident(id, digest, "soloist-session").unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let send = |ws: &mut tungstenite::WebSocket<_>, data: Value| {
            ws.send(tungstenite::Message::text(data.to_string())).unwrap();
        };
        let read = |ws: &mut tungstenite::WebSocket<_>| {
            serde_json::from_str::<Value>(ws.read().unwrap().to_text().unwrap()).unwrap()
        };
        send(&mut ws, json!({"type":"auth_state","logged_in":true,"is_active":true}));
        for (i, cmd) in
            ["", "", "", "play", "", "seek", "skip_next", "skip_prev", "pause", "play", "play", "add_to_queue", "pause"]
                .into_iter()
                .enumerate()
        {
            if i > 0 {
                assert_eq!(read(&mut ws), json!({"type":"command","command":"get_state"}));
            }
            let status = if i < 5 || i == 9 { "paused" } else { "playing" };
            send(
                &mut ws,
                json!({"type":"playback_state","is_active":true,"status":status,
                "item":{"decorations":{"identity":{"name":"Track"},"playback":{"duration_ms":90000},
                    "parent":{"entity":{"entity_type":"album","decorations":{"identity":{"name":"Album"}}}},
                    "creators":[{"entity":{"decorations":{"identity":{"name":"Artist"}}}}]}},
                "position":{"position_ms":if i < 6 { 1000 } else { 32123 }},
                "available_actions":{"play":{},"pause":{},"skip_next":{},"skip_prev":{},"seek":{},"add_to_queue":{}}}),
            );
            if !cmd.is_empty() {
                let mut expected = json!({"type":"command","command":cmd});
                if cmd == "seek" {
                    expected["position_ms"] = 32123.into();
                }
                if matches!(i, 10 | 11) {
                    expected["uri"] = "spotify:track:0123456789012345678901".into();
                }
                assert_eq!(read(&mut ws), expected);
                send(&mut ws, json!({"type":"command_result","command":cmd}));
            }
        }
    });
    for (i, cmd) in [
        "",
        "play_item",
        "acquired",
        "play",
        "",
        "seek",
        "next",
        "previous",
        "pause",
        "play",
        "play_item",
        "queue_item",
        "stop",
    ]
    .into_iter()
    .enumerate()
    {
        let context = match cmd {
            "" => json!({}),
            "seek" => json!({"external_control":{"command":cmd,"position_ms":32123}}),
            "play_item" | "queue_item" => {
                json!({"external_control":{"command":cmd,"kind":"track","id":"track:0123456789012345678901"}})
            }
            _ => json!({"external_control":{"command":cmd}}),
        };
        let reply = service.step(context, &mut api).unwrap();
        if cmd == "stop" {
            assert_eq!(reply, json!({}));
        } else {
            assert_eq!(
                reply,
                json!({"next_ms":100,"external":{"playing":i >= 5 && i != 9,
                "title":"Track","artist":"Artist","album":"Album","duration_ms":90000,
                "position_ms":if i < 6 { 1000 } else { 32123 }}})
            );
        }
    }
    server.join().unwrap();
    assert!(api.calls.is_empty());
}
