use super::*;

fn invoke(method: &str, params: Value) -> Reply {
    handle(Request { method: method.into(), params })
}

fn resume(call: &Value, result: Value) -> Reply {
    invoke("resume", json!({"state":call["$call"]["state"],"result":result}))
}

fn search(query: &str) -> Value {
    let v = invoke(
        "interface.call",
        json!({"interface":"honeyamp.music-source","method":"search","params":{"query":query}}),
    )
    .unwrap();
    resume(&v, json!({"country":"GB"})).unwrap()
}

fn action(action: &str, item: Value) -> Reply {
    invoke("action.run", json!({"action":action,"context":{"selection":item}}))
}

#[test]
fn shared_song_keeps_storefront_and_discards_tracking() {
    let v = search("https://music.apple.com/jp/album/a/12?uo=4&i=34#x");
    assert_eq!(v["$call"]["params"]["path"], "/lookup?id=34&country=jp");
    let result = action("open", json!({"id":"jp:song:34"})).unwrap();
    assert_eq!(result, json!({"open_url":"https://music.apple.com/jp/song/34"}));
}

#[test]
fn rejects_untrusted_routes() {
    for s in [
        "https://music.apple.com.evil.org/us/song/1",
        "https://music.apple.com/us/album/1?i=0",
        "https://music.apple.com/us/playlist/1",
        "https://music.apple.com/us/artist/1%2F2",
    ] {
        assert!(catalog::start(&json!("search"), &json!({"query":s}), "us").is_err());
    }
    for id in ["us:song:0", "us:song:1?x", "us:song:1:2", "..:album:3", "us:artist:+1", "us:artist:01", "us:playlist:3"]
    {
        assert!(action("open", json!({"id":id})).is_err());
    }
}

#[test]
fn lookup_checks_identity_and_ignores_preview() {
    let v = search("https://music.apple.com/us/song/34");
    let mut body = json!({"results":[{"wrapperType":"track","kind":"song","trackId":35,"trackName":"A\nB",
        "artistName":"Artist","artistId":7,"collectionName":"Album","collectionId":12,
        "trackTimeMillis":123000,"previewUrl":"https://example.org/preview","artworkUrl100":"https://example.org/image"}]});
    assert!(resume(&v, json!({"text":body.to_string()})).is_err());
    body["results"][0]["trackId"] = json!(34);
    let page = resume(&v, json!({"text":body.to_string()})).unwrap();
    let rows = page["items"].as_array().unwrap();
    assert_eq!(rows[0]["title"], "A B");
    assert_eq!(rows[0]["duration_ms"], 123000);
    assert_eq!(rows[1]["id"], "us:artist:7");
    assert_eq!(rows[2]["id"], "us:album:12");
    assert!(rows.iter().all(|r| r["play"] != true));
    assert!(!page.to_string().contains("example.org"));
    assert!(action("open", rows[0].clone()).is_ok());
}

#[test]
fn search_encodes_term_and_pages_results() {
    let mut v = search("artist: A&B + 夢");
    assert_eq!(
        v["$call"]["params"]["path"],
        "/search?term=A%26B%20%2B%20%E5%A4%A2&country=gb&media=music&entity=musicArtist&limit=50"
    );
    let artists =
        (1..=26).map(|id| json!({"wrapperType":"artist","artistId":id,"artistName":"Example"})).collect::<Vec<_>>();
    let result = json!({"text":json!({"results":artists}).to_string()});
    let page = resume(&v, result.clone()).unwrap();
    assert_eq!(page["next_cursor"], "25");
    v["$call"]["state"]["offset"] = json!(25);
    let page = resume(&v, result).unwrap();
    assert_eq!(page["items"][0]["id"], "gb:artist:26");
    assert!(page["next_cursor"].is_null());
}

#[test]
fn errors_do_not_echo_responses() {
    let v = search("something");
    for status in [200, 401, 403, 429, 500] {
        assert!(!resume(&v, json!({"status":status,"text":"private response"})).unwrap_err().contains("private"));
    }
    assert!(catalog::detail(&json!({"id":"us:song:1","cursor":"-1"})).is_err());
    assert!(catalog::start(&json!("browse"), &json!({"tab":"topsongs"}), "xx/").is_err());
}

#[test]
fn bookmark_round_trip_checks_revision_and_preserves_id() {
    let item = json!({"id":"us:album:123","kind":"album","title":"Album","open":false});
    let call = action("bookmark", item).unwrap();
    let save = resume(&call, json!({"revision":0})).unwrap();
    let params = &save["$call"]["params"];
    assert_eq!(params["if_revision"], 0);
    assert_eq!(params["value"][0]["open"], true);
    let conflict = json!({"state":save["$call"]["state"],"error":{"code":"stale_revision"}});
    assert_eq!(invoke("resume", conflict).unwrap_err(), "Bookmarks changed. Try again.");
    let remove = resume(&call, json!({"revision":1,"value":params["value"]})).unwrap();
    assert_eq!(remove["$call"]["params"]["value"], json!([]));
    assert_eq!(remove["$call"]["params"]["if_revision"], 1);
    assert!(resume(&call, json!({"revision":1,"value":{}})).is_err());
}

#[test]
fn chart_positions_follow_the_feed_only_when_the_host_supports_rank() {
    let body = json!({"feed":{"entry":[
        {"id":{"attributes":{"im:id":"0"}}},
        {"id":{"attributes":{"im:id":"12"}},"im:name":{"label":"Album"}}]}});
    for rank in [false, true] {
        let request = catalog::start(&json!("browse"), &json!({"tab":"topalbums","rank":rank}), "FR").unwrap();
        let page = resume(&request, json!({"text":body.to_string()})).unwrap();
        assert_eq!(page["items"][0]["id"], "fr:album:12");
        assert_eq!(page["items"][0]["rank"].as_u64(), rank.then_some(2));
    }
}

#[test]
fn manifest_is_catalog_only() {
    let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
    assert_eq!(manifest["provides"], json!({"honeyamp.music-source":"1.3.0"}));
    assert_eq!(manifest["permissions"], json!([{"network":"itunes.apple.com"},{"open_url":"music.apple.com"}]));
}
