use super::*;
use honeyamp_plugins::source::{Page, Request as Source};
const KEY: &str = "0123456789012345678901";

#[test]
fn soloist_service_stops_using_the_socket_after_settings_change() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let settings = json!({"soloist-consent":true,"soloist-port":port});
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        for event in [
            json!({"type":"auth_state","logged_in":true,"is_active":true}),
            json!({"type":"playback_state","status":"paused","is_active":true,"available_actions":{"play":{}}}),
        ] {
            ws.send(tungstenite::Message::text(event.to_string())).unwrap();
        }
        assert!(ws.read().is_err());
    });
    let mut service = soloist::Service::default();
    service.step(&settings, &Value::Null).unwrap();
    let mut changed = settings.clone();
    changed["soloist-port"] = if port == "1234" { "1235" } else { "1234" }.into();
    assert!(service.step(&changed, &json!({"command":"acquired"})).is_err());
    let mut disabled = settings;
    disabled["soloist-consent"] = false.into();
    assert!(service.step(&disabled, &json!({"command":"play"})).is_err());
    drop(service);
    server.join().unwrap();
}

#[test]
fn soloist_requires_consent_and_an_active_device_on_every_connection() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let settings = json!({"soloist-consent":true,"soloist-port":port});
    let action = json!({"action":"soloist-pause"});
    let disabled = json!({"soloist-port":port});
    assert!(soloist::action(&action, &disabled).is_err());
    assert!(soloist::queue(&disabled, &Value::Null).is_err());
    let tabs = |prefs| source("describe", json!({}), prefs)["result"]["tabs"].clone();
    assert_eq!(tabs(disabled).as_array().unwrap().len(), 5);
    assert_eq!(tabs(settings.clone()), tabs(json!({})));
    for bad in ["0", "80", "65536", "-1", "localhost:9000"] {
        assert!(soloist::action(&action, &json!({"soloist-consent":true,"soloist-port":bad})).is_err());
    }
    let server = std::thread::spawn(move || {
        for scenario in ["signed-out", "inactive", "restricted", "disconnect", "transfer", "wrong", "error", "ok"] {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            let send = |ws: &mut tungstenite::WebSocket<_>, data: Value| {
                ws.send(tungstenite::Message::text(data.to_string())).unwrap();
            };
            send(&mut socket, json!({"type":"auth_state","logged_in":scenario!="signed-out","is_active":true}));
            if scenario != "signed-out" {
                let actions = if scenario == "restricted" { json!({}) } else { json!({"pause":{}}) };
                send(
                    &mut socket,
                    json!({"type":"playback_state","is_active":scenario!="inactive","available_actions":actions}),
                );
            }
            if matches!(scenario, "signed-out" | "inactive" | "restricted") {
                assert!(socket.read().is_err());
                continue;
            }
            let message: Value = serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(message, json!({"type":"command","command":"pause"}));
            let response = match scenario {
                "disconnect" => continue,
                "transfer" => json!({"type":"device_changed","is_active":false}),
                "wrong" => json!({"type":"command_result","command":"play"}),
                "error" => json!({"type":"error","message":"untrusted data"}),
                _ => json!({"type":"command_result","command":"pause"}),
            };
            send(&mut socket, response);
        }
    });
    for _ in 0..7 {
        assert!(!soloist::action(&action, &settings).unwrap_err().contains("untrusted data"));
    }
    assert!(soloist::action(&action, &settings).is_ok());
    server.join().unwrap();
}

fn call(method: &str, params: Value) -> Value {
    let req = json!({"api":1,"method":method,"params":params});
    let bytes = honeyamp_plugin_sdk::invoke(req.to_string().as_bytes(), handle);
    serde_json::from_slice(&bytes).unwrap()
}

fn source(method: &str, params: Value, settings: Value) -> Value {
    let start = call("interface.call", json!({"interface":"honeyamp.music-source","method":method,"params":params}));
    let effect = &start["result"]["$call"];
    assert_eq!(effect["method"], "settings.get");
    call("resume", json!({"state":effect["state"],"result":settings}))
}

#[test]
fn home_uses_real_shelves_and_links() {
    let desc = source("describe", json!({"roles":true,"links":true}), json!({}));
    Source::Describe.reply(desc["result"].clone()).unwrap();
    assert_eq!(desc["result"]["tabs"][0]["id"], "home");
    assert_eq!(desc["result"]["roles"]["home"], "home");
    assert_eq!(desc["result"]["roles"]["albums"], "albums");
    let params = json!({"tab":"home","links":true,"liked_sections":true,"external_service":true});
    let mut cursor = None;
    let mut pages = Vec::new();
    let album = json!({"type":"album","name":"First","id":KEY,"artists":[{"id":KEY,"name":"Artist"}],
        "images":[{"url":"https://i.scdn.co/image/sample"}]});
    let track = json!({"type":"track","id":KEY,"name":"Song","album":album,"artists":album["artists"]});
    let playlist = json!({"type":"playlist","name":"Daily Mix 1","id":KEY});
    let other = json!({"type":"album","name":"Second","id":"1123456789012345678901"});
    let more = json!({"type":"album","name":"Third","id":"2123456789012345678901"});
    for (endpoint, items) in [
        ("me/player/recently-played", json!([{"track":track},{"track":track}])),
        ("me/playlists", json!([playlist])),
        ("me/albums", json!([{"album":album},{"album":other}])),
        ("artists/0123456789012345678901/albums", json!([album, other, more])),
        ("me/tracks", json!([{"track":track}])),
    ] {
        let mut input = params.clone();
        input["cursor"] = json!(cursor);
        let mut reply = source("browse", input, json!({}));
        let effect = &reply["result"]["$call"];
        assert_eq!(effect["params"]["path"], format!("/v1/{endpoint}?limit=10"));
        let result = json!({"status":200,"text":json!({"items":items}).to_string()});
        reply = call("resume", json!({"state":effect["state"],"result":result}));
        let page = &reply["result"];
        Source::Browse { tab: "home".into(), cursor }.reply(page.clone()).unwrap();
        cursor = page["next_cursor"].as_str().map(str::to_owned);
        assert_eq!(page["items"].as_array().unwrap().len(), 1);
        pages.push(page.clone());
    }
    assert!(cursor.is_none());
    assert_eq!(pages[0]["items"][0]["artwork"], "https://i.scdn.co/image/sample");
    assert_eq!(pages[1]["items"][0]["title"], "Daily Mix 1");
    assert_eq!(pages[2]["sections"][0]["liked_collection"], true);
    assert_eq!(pages[3]["sections"][0]["title"], "More from Artist");
    assert_eq!(pages[3]["items"][0]["title"], "Third");
    assert_eq!(pages[4]["items"][0]["play"], true);
    for link in pages.iter().skip(1).map(|p| &p["links"][0]) {
        let detail = source("detail", json!({"id":link["id"],"cursor":"10"}), json!({}));
        assert!(detail["result"]["$call"]["params"]["path"].as_str().unwrap().ends_with("&offset=10"));
    }
}

#[test]
fn home_keeps_loaded_sections_when_last_shelf_is_forbidden() {
    let start = catalog::request(
        &json!({"method":"browse","params":{"tab":"home",
        "cursor":json!(["liked","","",[]]).to_string()}}),
        &json!({}),
    )
    .unwrap();
    let state = &start["$call"]["state"];
    let end = resume(&json!({"state":state,"result":{"status":403}})).unwrap();
    assert!(end["next_cursor"].is_null());
    let error =
        resume(&json!({"state":state,"error":{"message":"System credential storage unavailable."}})).unwrap_err();
    assert!(error.contains("saved Spotify sign-in"));
}

#[test]
fn home_skips_empty_shelves_and_stops_on_rate_limits() {
    let start = catalog::request(&json!({"method":"browse","params":{"tab":"home"}}), &json!({})).unwrap();
    let advance = |effect: &Value, result: Value| resume(&json!({"state":effect["$call"]["state"],"result":result}));
    assert_eq!(advance(&start, json!({"status":429})).unwrap_err(), connect::problem(429));
    let playlists = advance(&start, json!({"status":403})).unwrap();
    let albums = advance(&playlists, json!({"status":200,"text":"{\"items\":[]}"})).unwrap();
    let track = json!({"type":"track","id":KEY,"name":"Song","artists":[{"name":"Artist","id":KEY}]});
    let data = json!({"items":[{"track":track}]});
    let liked = advance(&albums, json!({"status":403})).unwrap();
    let page = advance(&liked, json!({"status":200,"text":data.to_string()})).unwrap();
    assert_eq!(page["items"][0]["title"], "Song");
    assert_eq!(page["sections"].as_array().unwrap().len(), 1);
    assert!(page.get("links").is_none());
    Source::Browse { tab: "home".into(), cursor: None }.reply(page).unwrap();
}

#[test]
fn saved_album_through_sdk() {
    let result = source("browse", json!({"tab":"albums"}), json!({"page-size":5}));
    let effect = &result["result"]["$call"];
    assert_eq!(effect["method"], "account.request");
    assert_eq!(effect["params"]["path"], "/v1/me/albums?limit=5&offset=0");
    let album = json!({"name":"Example\nAlbum","type":"album","id":KEY,"images":[{"width":300,"url":"https://i.scdn.co/image/sample"}]});
    let body = json!({"items":[{"album":album}],"next":"https://invalid.example/never-follow"});
    let out = call("resume", json!({"state":effect["state"],"result":{"status":200,"text":body.to_string()}}));
    let page: Page = serde_json::from_value(out["result"].clone()).unwrap();
    assert_eq!(page.next_cursor.as_deref(), Some("5"));
    assert_eq!(page.items[0].title, "Example Album");
    assert_eq!(page.items[0].artwork.as_ref().unwrap().as_str(), "https://i.scdn.co/image/sample");
    assert!(!page.items[0].play);
    Source::Browse { tab: "albums".into(), cursor: None }.reply(out["result"].clone()).unwrap();
}

#[test]
fn search_bounds_and_encoding() {
    let result = source("search", json!({"query":"x&market=US #музыка","cursor":"998"}), json!({}));
    let path = result["result"]["$call"]["params"]["path"].as_str().unwrap();
    assert!(path.starts_with("/v1/search?q=x%26market%3DUS+%23%"));
    assert!(path.ends_with("limit=2&offset=998"));
    for cursor in ["-1", "1000", "0&limit=1"] {
        assert!(source("search", json!({"query":"a","cursor":cursor}), json!({}))["error"].is_string());
    }
}

#[test]
fn album_failure_uses_native_retry_and_sign_in() {
    let state = json!({"view":"albums","offset":0,"limit":5});
    for error in [json!({"code":"host_error"}), json!({"code":"sign_in_required"})] {
        assert!(resume(&json!({"state":state,"error":error})).is_err());
    }
    for status in [401, 403, 404, 429, 500] {
        assert!(resume(&json!({"state":{"command":true},"result":{"status":status}})).is_err())
    }
    assert!(resume(&json!({"state":{"command":true},"result":{"status":204}})).unwrap()["message"].is_string());
}

#[test]
fn selection_is_scoped_and_never_plays_a_sample() {
    let invoke = |name: &str, kind: &str, id: &str| {
        action(&json!({"action":name,"context":{"selection":{"kind":kind,"id":id}}}))
    };
    for kind in ["artist", "album", "playlist", "track"] {
        let id = format!("{kind}:{KEY}");
        let play = invoke("play-item", kind, &id).unwrap();
        let params = &play["$call"]["params"];
        assert_eq!(params["method"], "PUT");
        assert_eq!(params["path"], "/v1/me/player/play");
        let body = &params["body"];
        assert_eq!(if kind == "track" { &body["uris"][0] } else { &body["context_uri"] }, &format!("spotify:{id}"));
        let queue = invoke("queue-item", kind, &id);
        assert_eq!(queue.is_ok(), kind == "track");
        assert!(invoke("play-item", kind, &format!("sample:{id}")).unwrap()["$call"].is_null());
    }
    assert!(invoke("play-item", "album", &format!("track:{KEY}")).is_err());
    assert!(invoke("play-item", "track", "track:../me").is_err());
}

#[test]
fn pagination_keeps_occurrences() {
    let settings = json!({"sample":true});
    let list = source("browse", json!({"tab":"playlists"}), settings.clone());
    let mut params = json!({"id":list["result"]["items"][0]["id"]});
    let mut items = Vec::new();
    for _ in 0..13 {
        let page = source("detail", params.clone(), settings.clone());
        items.extend(page["result"]["items"].as_array().unwrap().iter().cloned());
        params["cursor"] = page["result"]["next_cursor"].clone();
    }
    assert!(params["cursor"].is_null());
    assert_eq!(items.len(), 122);
    assert_eq!(items[0], items[121]);
    assert_eq!(items[120]["title"], "Unavailable item");
    assert!(items.iter().all(|i| i["play"] != true));
}

#[test]
fn followed_artists_and_track_relations() {
    let settings = json!({"sample":true,"page-size":2});
    let artists = source("browse", json!({"tab":"artists"}), settings.clone());
    let cursor = &artists["result"]["next_cursor"];
    let next = source("browse", json!({"tab":"artists","cursor":cursor}), settings.clone());
    assert_ne!(artists["result"]["items"], next["result"]["items"]);
    let query = source("search", json!({"query":"Track 119"}), settings.clone());
    let detail = source("detail", json!({"id":query["result"]["items"][0]["id"]}), settings);
    assert_eq!(detail["result"]["items"][0]["title"], "Demo album 011");
    assert_eq!(detail["result"]["items"][1]["title"], "Demo artist 005");
}

#[test]
fn seek_is_bounded_and_device_specific() {
    let mut device = json!({"currently_playing_type":"track","device":{"id":"fixture&id"},"progress_ms":3000,"item":{"duration_ms":9000}});
    for (name, target) in [("forward", 8999), ("backward", 0)] {
        let effect = action(&json!({"action":name})).unwrap();
        let state = &effect["$call"]["state"];
        let req = resume(&json!({"state":state,"result":{"status":200,"text":device.to_string()}})).unwrap();
        assert_eq!(
            req["$call"]["params"]["path"],
            format!("/v1/me/player/seek?position_ms={target}&device_id=fixture%26id")
        );
        assert!(resume(&json!({"state":state,"result":{"status":204}})).is_err());
    }
    device["device"]["is_restricted"] = true.into();
    assert!(resume(&json!({"state":{"seek":"forward"},"result":{"status":200,"text":device.to_string()}})).is_err());
}

#[test]
fn invalid_rows_are_inert() {
    let data = json!({"items":[{"item":{"type":"track","name":"Test","id":KEY,"is_playable":false}},{"track":{"id":KEY,"name":"Local","type":"track","is_local":true}},null]});
    let state = json!({"view":"playlist","offset":0,"limit":5});
    let page = catalog::page(&state, &data).unwrap();
    for row in page["items"].as_array().unwrap() {
        assert!(catalog::split(row["id"].as_str().unwrap()).is_err());
        assert_ne!(row["open"], true);
    }
}

#[test]
fn metadata_reuse_excludes_live_queue_and_does_not_persist_personal_searches() {
    for (view, memory, disk) in [
        ("queue", false, false),
        ("search", true, false),
        ("liked", true, false),
        ("album", true, true),
        ("artist", true, true),
        ("track", true, true),
    ] {
        let state = json!({"view":view,"cache_reads":true});
        let call = catalog::metadata(state, "/v1/test".into());
        let params = &call["$call"]["params"];
        assert_eq!(params["cache_read"] == true, memory);
        assert_eq!(params["cache_disk"] == true, disk);
    }
}

#[test]
fn playlist_denial_is_not_a_playback_or_subscription_error() {
    let error = resume(&json!({"state":{"view":"playlist"},"result":{"status":403}})).unwrap_err();
    assert!(error.contains("playlist") && !error.contains("Premium"));
}

#[test]
fn native_navigation_and_sample_relations() {
    let settings = json!({"sample":true,"soloist-consent":true});
    let description = source("describe", json!({"roles":true,"external_service":true}), settings.clone());
    let descriptor = &description["result"];
    Source::Describe.reply(descriptor.clone()).unwrap();
    assert_eq!(descriptor["roles"]["favorites"], "liked");
    assert!(descriptor["external_service"].is_null());
    let liked =
        source("browse", json!({"tab":"liked","liked_collection":true,"external_service":true}), settings.clone());
    let track = &liked["result"]["items"][0];
    assert_eq!(liked["result"]["liked_collection"], true);
    assert_eq!(track["liked"], true);
    assert_eq!(track["play"], false);
    let artist = source("detail", json!({"id":track["artist_id"],"links":true,"subject":true}), settings.clone());
    assert_eq!(artist["result"]["subject"]["id"], track["artist_id"]);
    assert_eq!(artist["result"]["items"][0]["id"], track["album_id"]);
    let album = source("detail", json!({"id":track["album_id"]}), settings.clone());
    assert_eq!(album["result"]["items"][0]["id"], track["id"]);
    assert_eq!(track["disc"], 1);
    assert_eq!(track["number"], 1);
    let detail = source("detail", json!({"id":track["id"],"subject":true,"links":true}), settings);
    assert_eq!(detail["result"]["subject"]["id"], track["id"]);
    Source::Detail { id: track["id"].as_str().unwrap().into(), cursor: None }.reply(detail["result"].clone()).unwrap();
}

#[test]
fn grouped_search_opens_a_paged_category() {
    let settings = json!({"sample":true,"page-size":2});
    let search = source("search", json!({"query":"Demo","links":true}), settings.clone());
    let page = &search["result"];
    Source::Search { query: "Demo".into(), cursor: None }.reply(page.clone()).unwrap();
    assert_eq!(page["sections"][1]["start"], 2);
    assert_eq!(page["sections"][1]["layout"], "grid");
    assert_eq!(page["links"][1]["title"], "Albums");
    assert!(page["next_cursor"].is_null());
    let id = &page["links"][1]["id"];
    let result = source("detail", json!({"id":id,"cursor":"2"}), settings);
    assert_eq!(result["result"]["items"][0]["title"], "Demo album 002");
    assert_eq!(result["result"]["next_cursor"], "4");
    let api = source("detail", json!({"id":"results:album:One & Two","cursor":"2"}), json!({}));
    assert_eq!(api["result"]["$call"]["params"]["path"], "/v1/search?q=One+%26+Two&type=album&limit=10&offset=2");
    assert!(source("detail", json!({"id":"results:track&market=US:a"}), json!({}))["error"].is_string());
}

#[test]
fn play_requires_both_host_support_and_consent() {
    for consent in [false, true] {
        for supported in [false, true] {
            let settings = json!({"soloist-consent":consent,"player":"Soloist"});
            let descriptor = source("describe", json!({"external_service":supported}), settings.clone());
            assert_eq!(descriptor["result"]["external_service"] == "soloist-session", consent && supported);
            let request = source(
                "browse",
                json!({"tab":"top","rank":true,"cursor":"5","explicit":true,"external_service":supported}),
                settings,
            );
            let state = &request["result"]["$call"]["state"];
            let data = json!({"items":[{"type":"track","id":KEY,"name":"Song","explicit":true}]});
            let page = resume(&json!({"state":state,"result":{"status":200,"text":data.to_string()}})).unwrap();
            let track = &page["items"][0];
            assert_eq!(track["play"], consent && supported);
            assert_eq!(track["explicit"], true);
            assert_eq!(track["rank"], 6);
        }
    }
}
