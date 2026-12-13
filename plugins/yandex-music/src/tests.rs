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
