use super::*;

#[test]
fn older_hosts_get_no_extra_fields() {
    assert!(describe(&json!({})).unwrap().get("search_actions").is_none());
    assert_eq!(empty(&json!({}), "bookmarks").unwrap(), json!({"items":[]}));
    assert!(empty(&json!({"components":true}), "songs").unwrap()["components"].is_array());
}

#[test]
fn shared_links_keep_only_one_destination() {
    for (input, canonical) in [
        ("https://music.youtube.com/watch?x=3&v=demo_id0001&list=dummy#start", "watch?v=demo_id0001"),
        ("https://youtu.be/demo_id0001?si=discard", "watch?v=demo_id0001"),
        ("https://www.youtube.com/playlist?list=PLdemo-1&si=discard", "playlist?list=PLdemo-1"),
        ("https://m.youtube.com/channel/UCdemo1", "browse/UCdemo1"),
        ("https://music.youtube.com/browse/MPREb_demo", "browse/MPREb_demo"),
        ("https://music.youtube.com/browse/UCdemo1", "browse/UCdemo1"),
    ] {
        let link = Link::parse(input).unwrap();
        assert_eq!(Link::from_id(&link.id()).unwrap(), link);
        assert_eq!(link.url(), format!("https://music.youtube.com/{canonical}"));
    }
}

#[test]
fn ambiguous_or_unrelated_urls_do_not_become_searches() {
    for s in [
        "https://music.youtube.com.example.org/watch?v=demo_id0001",
        "https://music.youtube.com@example.org/watch?v=demo_id0001",
        "https://music.youtube.com:443/watch?v=demo_id0001",
        "https://music.youtube.com/playlist?list=PL1&list=PL2",
        "https://www.youtube.com/watch?v=demo_id0001&v",
        "https://music.youtube.com/watch?v=short",
        "https://music.youtube.com/browse/MPREb_demo/../x",
        "https://music.youtube.com/playlist?list=PLdemo%2Fz",
        "https://youtu.be/demo_id0001/redirect",
        "https://youtu.be/demo_#id0001",
        "https://youtu.be/demo_id0001\\extra",
        "http://music.youtube.com/watch?v=demo_id0001",
        "//music.youtube.com/watch?v=demo_id0001",
    ] {
        assert!(Link::search(s).is_err(), "{s}");
    }
}

#[test]
fn browser_actions_rebuild_urls_from_the_expected_item_kind() {
    let run = |id: &str, kind: &str| {
        handle(Request {
            method: "action.run".into(),
            params: json!({"action":"open","context":{"selection":{"kind":kind,"id":id,"title":"Other"}}}),
        })
    };
    assert_eq!(
        run("q:Кот & dog?", "collection").unwrap()["open_url"],
        "https://music.youtube.com/search?q=%D0%9A%D0%BE%D1%82%20%26%20dog%3F"
    );
    for id in ["q:a\nb", "q:\u{2028}", "q:https://example.org", "list:PL#id", "artist:MPREb_demo", "v:demo_id0001"] {
        assert!(run(id, "collection").is_err(), "{id}");
    }
    assert!(Link::search(&"é".repeat(121)).is_err());
    assert!(run("v:demo_id0001", "playlist").is_err());
}

#[test]
fn reads_and_writes_cannot_overwrite_a_concurrent_change() {
    let entry = json!({"title":"Drum","subtitle":"Room","id":"v:demo_id0001"});
    let update = |value: Value, revision: Value| {
        library::resume(&json!({"state":{"op":"bookmark","entry":entry},
        "result":{"value":value,"revision":revision}}))
    };
    let req = update(Value::Null, json!(12)).unwrap();
    assert_eq!(req["$call"]["params"]["if_revision"], 12);
    assert_eq!(req["$call"]["params"]["value"], json!([entry]));
    assert_eq!(update(json!([entry]), json!(13)).unwrap()["$call"]["params"]["value"], json!([]));
    assert!(update(json!("corrupt"), json!(13)).is_err());
    assert!(update(Value::Null, Value::Null).is_err());
    let conflict = library::resume(&json!({"state":req["$call"]["state"],"error":{"code":"stale_revision"}}));
    assert_eq!(conflict.unwrap_err(), "The list changed. Try again.");
}

#[test]
fn importing_without_required_metadata_fails_before_a_storage_request() {
    let clean = json!({"video":"demo_id0001","title":"Sample"});
    assert!(library::import(&json!([clean,{"video":"demo_id0002","title":"  "}])).is_err());
    let invalid = library::import(&json!([clean,{"video":"short","title":"Test"}])).unwrap_err();
    assert!(invalid.contains("Song 2 in this batch"));
    assert!(library::import(&json!([])).is_err());
    assert!(library::import(&json!(vec![&clean; 101])).is_err());
    assert!(library::import(&json!([clean])).is_ok());
}
