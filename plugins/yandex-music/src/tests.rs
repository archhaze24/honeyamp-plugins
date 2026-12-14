use super::*;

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
    assert_eq!(p["items"][1], p["items"][3]);
    assert_eq!(p["items"][2]["title"], "Unavailable");
    assert!(p["items"].as_array().unwrap().iter().all(|i| i["play"] != true));
    assert!(p["next_cursor"].is_null());
}

#[test]
fn matches_multiple_discs_without_guessing() {
    let t = json!({"title":"Sun","id":1,"artists":[{"name":"Sky"}]});
    let mut r = response(detail("matches:album:2", 0).unwrap(), json!({"volumes":[[t],[t,t]],"pager":{"total":3}}));
    let file = json!({"title":"SUN","id":FILE,"artist":"sky","album":"Air"});
    for files in [json!([file]), json!([file, file]), json!([])] {
        assert_eq!(r["$call"]["method"], "library.tracks");
        r = resume(&r["$call"]["state"], &json!({"total":files.as_array().unwrap().len(),"items":files})).unwrap();
    }
    assert_eq!(r["items"][0]["id"], FILE);
    for i in [1, 2] {
        assert_eq!(r["items"][i]["id"], "track:1");
        assert_ne!(r["items"][i]["play"], true);
    }
}

#[test]
fn local_lookup_and_metadata_are_offline() {
    let r = response(detail("track:1", 0).unwrap(), json!([{"id":1,"title":"Sky"}]));
    let p = resume(&r["$call"]["state"], &json!({"items":[{"id":FILE,"title":"Sky"},{"id":FILE,"title":"Skylight"}]}))
        .unwrap();
    assert_eq!(p["items"].as_array().unwrap().len(), 3);
    let resolved = call("resolve", json!({"id":FILE})).unwrap();
    assert_eq!(call("metadata", json!({"ids":[FILE,"track:1",FILE]})).unwrap(), json!([resolved, null, resolved]));
    assert!(call("metadata", json!({"ids":vec![FILE;101]})).is_err());
    assert!(call("resolve", json!({"id":"track:1"})).is_err());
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
