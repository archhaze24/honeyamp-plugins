use super::*;

#[test]
fn check_uses_the_host_account_and_keeps_private_data_out_of_messages() {
    let check = handle(Request { method: "action.run".into(), params: json!({"action":"check"}) }).unwrap();
    let call = &check["$call"];
    assert_eq!(call["method"], "account.request");
    assert_eq!(call["params"], json!({"path":"/account/status"}));
    for (account, expected) in [
        (json!({"uid":12345}), "recognized your account"),
        (json!({"serviceAvailable":true}), "guest session"),
        (json!({"uid":12345,"serviceAvailable":false}), "unavailable"),
    ] {
        let text = json!({"result":{"account":account}}).to_string();
        let reply = resume(&call["state"], &json!({"status":200,"text":text})).unwrap();
        assert!(reply["message"].as_str().unwrap().contains(expected));
        assert!(!reply.to_string().contains("12345"));
    }
    for (status, expected) in [(401, "Sign in"), (403, "denied"), (429, "Too many")] {
        let reply = resume(&call["state"], &json!({"status":status})).unwrap();
        assert!(reply["message"].as_str().unwrap().contains(expected));
    }
}

const FILE: &str = "h:1234567890abcdef1234567890abcdef";

fn call(method: &str, params: Value) -> Reply {
    let interface =
        if matches!(method, "resolve" | "metadata") { "honeyamp.playback" } else { "honeyamp.music-source" };
    handle(Request {
        method: "interface.call".into(),
        params: json!({"interface":interface,"method":method,"params":params}),
    })
}

fn response(request: Value, body: Value) -> Value {
    resume(&request["$call"]["state"], &json!({"text":json!({"result":body}).to_string()})).unwrap()
}

#[test]
fn search_encodes_utf8_and_preserves_filters() {
    let req = call("search", json!({"query":"artist: Я &?"})).unwrap();
    assert_eq!(req["$call"]["params"]["path"], "/search?type=artist&text=%D0%AF%20%26%3F&page=0&page-size=6");
    let page = response(req, json!({"artists":{"total":7,"results":[{"id":"9","name":"One"}]}}));
    assert_eq!(page["next_cursor"], "1");
    assert_eq!(page["items"][3]["id"], "artist:9");
    let other = detail(page["items"][0]["id"].as_str().unwrap(), 1).unwrap();
    assert_eq!(other["$call"]["state"]["op"], "track");
    assert_eq!(other["$call"]["state"]["page"], 1);
    let empty = response(other, json!({"type":"track"}));
    assert_eq!(empty["items"], json!([]));
}

#[test]
fn shared_links_never_forward_parameters() {
    let req = call("search", json!({"query":"https://music.yandex.ru/album/1/track/2?extra=ignored"})).unwrap();
    assert_eq!(req, detail("track:2", 0).unwrap());
    for id in ["track:../", "artist:0?x", "playlist:4:-1", "matches:matches:album:1", "find:other:x"] {
        assert!(detail(id, 0).is_err());
    }
    for query in ["https://example.org/track/4", "https://music.yandex.ru/users/name/playlists/1", "  "] {
        assert!(call("search", json!({"query":query})).is_err());
    }
    for bad in [json!(-1), json!("4294967296"), json!("+2")] {
        assert!(call("browse", json!({"tab":"chart","cursor":bad})).is_err());
    }
}

#[test]
fn chart_keeps_order_and_missing_entries() {
    let r = call("browse", json!({"tab":"chart"})).unwrap();
    let t = json!({"track":{"title":"First","id":9,"available":false}});
    let p = response(r, json!({"tracks":[t,null,t],"pager":{"total":3}}));
    assert_eq!(p["items"][0], p["items"][2]);
    assert_eq!(p["items"][1]["title"], "Unavailable");
    assert!(p["items"].as_array().unwrap().iter().all(|i| i["play"] != true));
    assert!(p["next_cursor"].is_null());
}

#[test]
fn catalog_never_looks_up_local_files() {
    let t = json!({"title":"Sun","id":1,"artists":[{"name":"Sky"}]});
    let album = response(detail("album:2", 0).unwrap(), json!({"volumes":[[t],[t,t]],"pager":{"total":3}}));
    assert_eq!(array(&album["items"]).len(), 3);
    for item in array(&album["items"]) {
        assert_eq!(item["id"], "track:1");
        assert_ne!(item["play"], true);
    }
    let track = response(detail("track:1", 0).unwrap(), json!([t]));
    assert_eq!(track["items"][0]["id"], "track:1");
    assert!(track.get("$call").is_none());
    assert!(detail("matches:album:2", 0).is_err());
    assert!(call("resolve", json!({"id":FILE})).is_err());
    assert!(call("metadata", json!({"ids":[FILE]})).is_err());
}

#[test]
fn invalid_response_and_saved_ids() {
    let state = json!({"op":"pins"});
    assert_eq!(resume(&state, &json!({"pins":"album:1 playlist:2:3"})).unwrap()["items"][1]["kind"], "playlist");
    assert!(resume(&state, &json!({"pins":"track:1/2"})).is_err());
    for text in ["", "{", "{}", "{\"error\":\"denied\"}"] {
        assert!(resume(&json!({"op":"list"}), &json!({"text":text})).is_err());
    }
}

fn continuation(request: &Value, result: Value, error: Value) -> Reply {
    handle(Request {
        method: "resume".into(),
        params: json!({"state":request["$call"]["state"],"result":result,"error":error}),
    })
}

#[test]
fn cache_is_bounded_and_only_for_discovery() {
    let req = call("browse", json!({"tab":"chart"})).unwrap();
    let data = json!({"result":{"tracks":[{"track":{"id":7,"title":"Sky","coverUri":"avatars.yandex.net/get-music-content/42/song/%%"}}],"pager":{"total":8}}});
    let save = continuation(&req, json!({"status":200,"text":data.to_string()}), Value::Null).unwrap();
    assert_eq!(save["$call"]["method"], "storage.set");
    let live = continuation(&save, Value::Null, json!({"code":"quota_exceeded"})).unwrap();
    assert_eq!(live["next_cursor"], "1");
    let fallback = continuation(&req, Value::Null, json!({"code":"host_error"})).unwrap();
    assert_eq!(fallback["$call"]["method"], "storage.get");
    let copy = continuation(&fallback, json!({"value":live}), Value::Null).unwrap();
    assert_eq!(copy["items"][0]["id"], "offline");
    assert!(!copy.to_string().contains("https://"));
    assert!(copy["next_cursor"].is_null());
    assert!(continuation(&fallback, json!({"value":null}), Value::Null).is_err());
    for r in [call("search", json!({"query":"private"})), call("browse", json!({"tab":"chart","cursor":"1"}))] {
        assert!(continuation(&r.unwrap(), Value::Null, json!({"code":"host_error"})).is_err());
    }
}

#[test]
fn artwork_uses_only_public_music_images() {
    let playlist = json!({"ogImage":"avatars.yandex.net/get-music-user-playlist/42/custom/%%?1234"});
    assert_eq!(artwork(&playlist).unwrap(), "https://avatars.yandex.net/get-music-user-playlist/42/custom/300x300");
    assert!(artwork(&json!({"ogImage":"avatars.yandex.net/get-music-user-playlist/42/custom/%%?x=y"})).is_none());
    let uri = "avatars.yandex.net/get-music-content/777/example.a.1-2/%%";
    assert_eq!(
        artwork(&json!({"cover":{"uri":uri}})).unwrap(),
        "https://avatars.yandex.net/get-music-content/777/example.a.1-2/300x300"
    );
    for path in ["../secret", "a?b", "a#b", "//other", "%2f", "cover@evil"] {
        assert!(artwork(&json!({"ogImage":format!("avatars.yandex.net/get-music-content/{path}/%%")})).is_none());
    }
    let request = call("browse", json!({"tab":"albums"})).unwrap();
    let t = json!({"track":{"albums":[{"id":1,"title":"Day","coverUri":uri}]}});
    let page = response(request, json!({"tracks":[t,t],"pager":{"total":20}}));
    assert_eq!(page["layout"], "grid");
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert!(page["items"][0]["artwork"].is_string());
}

#[test]
fn bookmark_changes_use_revision_and_strip_untrusted_fields() {
    let item = json!({"title":"Sun","id":"track:12","kind":"track","play":true,"artwork":"https://example.org"});
    let request = bookmarks::toggle(&item).unwrap();
    let save = continuation(&request, json!({"revision":4,"value":[]}), Value::Null).unwrap();
    let params = &save["$call"]["params"];
    assert_eq!(params["if_revision"], 4);
    let items = &params["value"];
    assert!(items[0]["play"].is_null());
    assert!(items[0]["artwork"].is_null());
    let remove = continuation(&request, json!({"revision":5,"value":items}), Value::Null).unwrap();
    assert_eq!(remove["$call"]["params"]["value"], json!([]));
    assert!(continuation(&save, Value::Null, json!({"code":"stale_revision"})).unwrap_err().contains("changed"));
    assert!(bookmarks::toggle(&json!({"id":FILE,"title":"Local"})).is_err());
    let rows = vec![item; 23];
    let saved = json!({"revision":1,"value":rows});
    let page = continuation(&bookmarks::read(1).unwrap(), saved, Value::Null).unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 3);
    assert!(page["next_cursor"].is_null());
}

#[test]
fn public_lists_filter_private_and_other_owners() {
    let req = call("search", json!({"query":"playlists:42"})).unwrap();
    let page = response(
        req,
        json!([
            {"visibility":"private","title":"Hidden","uid":42,"kind":1},
            {"visibility":"public","title":"Other","uid":34,"kind":1},
            {"visibility":"public","title":"Public","uid":42,"kind":2}
        ]),
    );
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["items"][0]["id"], "playlist:42:2");
    assert!(call("search", json!({"query":"playlists:42?x"})).is_err());
}

#[test]
fn status_handling_never_displays_response_bodies() {
    let req = call("browse", json!({"tab":"chart"})).unwrap();
    for status in [401, 403, 404, 429] {
        let err =
            continuation(&req, json!({"status":status,"retry_after_seconds":31,"text":"internal detail"}), Value::Null)
                .unwrap_err();
        assert!(!err.contains("internal detail"));
        assert_eq!(err.contains("31"), status == 429);
    }
}

#[test]
fn artist_profile_links_to_appearances() {
    let page = response(
        detail("profile:42", 0).unwrap(),
        json!({"artist":{"name":"Artist","id":42,"counts":{"alsoAlbums":1}}}),
    );
    let id = page["items"][1]["id"].as_str().unwrap();
    assert_eq!(detail(id, 0).unwrap()["$call"]["params"]["path"], "/artists/42/also-albums?page=0&page-size=6");
}

#[test]
fn audio_access_never_returns_urls_or_queues_a_preview() {
    let request = detail("access:42", 0).unwrap();
    assert_eq!(request["$call"]["params"]["path"], "/tracks/42/download-info");
    for (variants, expected) in [
        (json!([]), "No audio"),
        (json!([{"preview":true,"downloadInfoUrl":"private"}]), "Only previews"),
        (json!([{"preview":true},{"preview":false}]), "Full track listed"),
        (json!([{}]), "Unknown"),
    ] {
        let page = response(request.clone(), variants);
        assert!(page["items"][0]["title"].as_str().unwrap().starts_with(expected));
        assert!(page["items"][0]["play"].is_null());
        assert!(!page.to_string().contains("private"));
    }
    let req = detail("track:42", 0).unwrap();
    let result = json!({"status":200,"text":json!({"result":[{"id":43,"title":"Other"}]}).to_string()});
    assert!(continuation(&req, result, Value::Null).is_err());
}

#[test]
fn catalog_cursors_stop_at_the_last_page() {
    let last = call("browse", json!({"tab":"chart","cursor":"4294967295"})).unwrap();
    let result = response(last, json!({"pager":{"total":99999999999_u64},"tracks":[{"track":{"id":1,"title":"Sky"}}]}));
    assert!(result["next_cursor"].is_null());
    for cursor in [json!("00000000001"), json!(""), json!(1), json!(false)] {
        assert!(call("browse", json!({"tab":"chart","cursor":cursor})).is_err());
    }
    let req = detail("related:1", 1 << 31).unwrap();
    let page = response(req, json!({"similarTracks":[{"id":2,"title":"Other"}]}));
    assert!(array(&page["items"]).is_empty());
}
