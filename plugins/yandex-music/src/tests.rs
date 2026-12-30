use super::*;

mod offline {
    use super::*;

    fn start(method: &str, params: Value) -> Reply {
        handle(Request {
            method: "interface.call".into(),
            params: json!({"interface":"honeyamp.offline","method":method,"params":params}),
        })
    }

    fn status() -> Value {
        json!({
            "account": {"uid":42, "serviceAvailable":true, "now":"2027-01-01T04:00:00+03:00"},
            "permissions":{"values":["library-play","library-cache"],"until":"2027-01-02T03:00:00+03:00"}
        })
    }

    fn denied(result: &Value) {
        assert_eq!(result["expires"], 0);
        assert_eq!(result["cache"], false);
        assert_eq!(result["pin"], false);
        assert_eq!(result["retain_on_logout"], false);
    }

    #[test]
    fn checks_current_account_without_browsing_cache_and_obeys_the_deadline() {
        let request = start("access", json!({})).unwrap();
        let call = &request["$call"];
        assert_eq!(call["method"], "account.request");
        assert_eq!(call["params"], json!({"path":"/account/status"}));
        let mut data = status();
        let expected = json!({"account":"42","expires":1798848000u64,"pin":true,"cache":true,"retain_on_logout":false});
        assert_eq!(api(&request, data.clone()).unwrap(), expected);
        data["permissions"]["until"] = json!("2027-01-02T00:00:00.900Z");
        data["account"]["uid"] = json!("42");
        assert_eq!(api(&request, data.clone()).unwrap(), expected);
        data["account"]["uid"] = json!(77);
        assert_eq!(api(&request, data).unwrap()["account"], "77");
        assert!(start("access", json!({"cache_reads":true})).is_err());
        assert!(start("browse", json!({})).is_err());
    }

    #[test]
    fn a_subscription_and_default_permissions_do_not_grant_offline_access() {
        let request = start("access", json!({})).unwrap();
        for (path, value) in [
            ("/permissions/values", json!(["library-play"])),
            ("/permissions/values", json!(["library-cache"])),
            ("/permissions/values", json!(["library-play", "library-cache-legacy"])),
            ("/permissions/values", Value::Null),
            ("/permissions/until", json!("2027-01-01T01:00:00Z")),
            ("/permissions/until", json!("2027-01-01T00:59:59Z")),
            ("/permissions/until", json!("2027-02-29T16:00:00Z")),
            ("/permissions/until", Value::Null),
            ("/account/now", Value::Null),
            ("/account/uid", json!(0)),
            ("/account/uid", json!("not a uid")),
            ("/account/serviceAvailable", Value::Null),
            ("/account/serviceAvailable", json!(false)),
        ] {
            let mut data = status();
            data["permissions"]["default"] = data["permissions"]["values"].clone();
            data["plus"] = json!({"hasPlus":true});
            *data.pointer_mut(path).unwrap() = value;
            denied(&api(&request, data).unwrap());
        }
    }

    #[test]
    fn denies_revoked_access_and_retains_the_previous_deadline_on_a_temporary_error() {
        let request = start("access", json!({})).unwrap();
        for code in [401, 403, 404, 410] {
            denied(&continuation(&request, json!({"status":code}), Value::Null).unwrap());
        }
        for text in ["{}", "!", r#"{"error":"private detail"}"#] {
            let result = continuation(&request, json!({"status":200,"text":text}), Value::Null).unwrap();
            denied(&result);
            assert!(!result.to_string().contains("private detail"));
        }
        for code in [408, 429, 500, 502, 503, 504] {
            assert!(continuation(&request, json!({"status":code}), Value::Null).is_err());
        }
        assert!(continuation(&request, Value::Null, json!({"message":"offline"})).is_err());
    }
}

#[test]
fn repeated_album_key_keeps_search_results_playable() {
    let req = call("search", json!({"query":"piano","locale":"en"})).unwrap();
    let text =
        r#"{"result":{"tracks":{"total":1,"results":[{"title":"Piano","id":"8","albums":[],"albums":[{"id":"7"}]}]}}}"#;
    let page = continuation(&req, json!({"status":200,"text":text}), Value::Null).unwrap();
    assert_eq!(page["items"][0]["album_id"], "album:7");
    assert_eq!(page["items"][0]["play"], true);
}

#[test]
fn older_players_receive_only_source_v1_fields() {
    let req = call("browse", json!({"tab":"home"})).unwrap();
    let likes = api(&req, json!({"account":{"uid":42}})).unwrap();
    let own = api(&likes, json!([{"album":{"id":7,"title":"Radio","artists":[{"id":8,"name":"Sun"}]}}])).unwrap();
    let page = api(&own, json!([])).unwrap();
    assert!(page.get("sections").is_none());
    assert_eq!(array(&page["items"]).len(), 1);
    assert_eq!(page["items"][0]["id"], "album:7");
    assert!(page["items"][0].get("artist_id").is_none() && page["items"][0].get("liked").is_none());
}

#[test]
fn locale_survives_continuations_without_translating_catalog_titles() {
    let ru = |method: &str, mut params: Value| {
        params["locale"] = json!("ru-RU");
        call(method, params).unwrap()
    };
    let desc = continuation(&ru("describe", json!({})), json!({}), Value::Null).unwrap();
    assert_eq!(desc["tabs"][0]["title"], "Главная");
    assert!(desc.get("items").is_none() && desc.get("sections").is_none());
    let req = ru("browse", json!({"tab":"home"}));
    let likes = api(&req, json!({"account":{"uid":42}})).unwrap();
    let own = api(&likes, json!([{"album":{"id":7,"title":"Radio","trackCount":24}}])).unwrap();
    let page = api(&own, json!([])).unwrap();
    assert_eq!(page["items"][0]["title"], "Моя волна");
    assert!(page.get("tabs").is_none());
    assert_eq!(page["items"][1]["title"], "Radio");
    assert!(page["items"][1]["subtitle"].is_null());
    assert_eq!(page["sections"][1]["title"], "Любимые альбомы");
}

#[test]
fn describe_places_the_selected_start_screen_first() {
    let req = call("describe", json!({})).unwrap();
    assert_eq!(req["$call"]["method"], "settings.get");
    for (settings, first) in [(json!({}), "home"), (json!({"start":"library-albums"}), "library-albums")] {
        let desc = continuation(&req, settings, Value::Null).unwrap();
        assert_eq!(desc["tabs"][0]["id"], first);
        assert_eq!(array(&desc["tabs"]).len(), 7);
    }
}

fn api(req: &Value, data: Value) -> Reply {
    continuation(req, json!({"status":200,"text":json!({"result":data}).to_string()}), Value::Null)
}

fn song(id: u64) -> Value {
    json!({"id":id,"title":"Sky","available":true,"durationMs":123000,"artists":[{"id":4,"name":"Rain"}],
        "albums":[{"id":7,"title":"Sea","trackPosition":{"volume":2,"index":3}}]})
}

#[test]
fn metadata_matches_large_reversed_batches_with_missing_rows() {
    let ids = (1..=100).map(|id| format!("track:{id}")).collect::<Vec<_>>();
    let request = call("metadata", json!({"ids":ids})).unwrap();
    let tracks = (1..=100)
        .rev()
        .filter(|id| id % 7 != 0)
        .map(|id| {
            let mut row = song(id);
            row["title"] = json!(format!("Song {id}"));
            row
        })
        .collect();
    let reply = api(&request, Value::Array(tracks)).unwrap();
    assert_eq!(array(&reply).len(), 100);
    for (i, row) in array(&reply).iter().enumerate() {
        let id = i + 1;
        if id % 7 == 0 {
            assert!(row.is_null());
        } else {
            assert_eq!(row["stream"]["title"], format!("Song {id}"));
        }
    }
}

#[test]
fn queue_metadata_matches_ids_and_never_resolves_urls() {
    let req = call("metadata", json!({"ids":["track:9","track:8","track:9","track:7"]})).unwrap();
    assert_eq!(req["$call"]["params"]["path"], "/tracks?track-ids=9,8,9,7");
    let reply = api(&req, json!([song(7), song(9)])).unwrap();
    assert_eq!(reply[0], reply[2]);
    assert_eq!(reply[0]["stream"]["artist"], "Rain");
    assert_eq!(reply[3]["stream"]["album"], "Sea");
    assert!(reply[1].is_null());
    assert!(!reply.to_string().contains("url"));
    let page = response(detail("album:7", 0).unwrap(), json!({"volumes":[[song(9)]],"pager":{"total":1}}));
    let item = &page["items"][0];
    assert_eq!(item["disc"], 2);
    assert_eq!(item["number"], 3);
    assert_eq!(item["album_id"], "album:7");
    assert_eq!(item["artist_id"], "artist:4");
}

#[test]
fn queue_metadata_preserves_missing_playlist_and_library_positions() {
    let ids = json!(["missing:0", "track:9:album:7", "missing:2:1", "track:8", "track:9:album:7", "missing:0:5"]);
    let req = call("metadata", json!({"ids":ids})).unwrap();
    assert_eq!(req["$call"]["params"]["path"], "/tracks?track-ids=9:7,8,9:7");
    let mut other = song(8);
    other["title"] = json!("Tide");
    let reply = api(&req, json!([other, song(9)])).unwrap();
    assert_eq!(array(&reply).len(), 6);
    assert_eq!(reply[1], reply[4]);
    assert_eq!(reply[1]["stream"]["title"], "Sky");
    assert_eq!(reply[3]["stream"]["title"], "Tide");
    for i in [0, 2, 5] {
        assert!(reply[i].is_null());
    }
    let missing = json!({"ids":["missing:5","missing:1:0"], "stream_details":true, "item_actions":true});
    assert_eq!(call("metadata", missing).unwrap(), json!([null, null]));
    for bad in ["missing:", "missing::0", "missing:3:", "missing:-1", "missing:1:2:3", "track:0", "other:1"] {
        assert!(call("metadata", json!({"ids":["track:9",bad]})).is_err(), "{bad}");
    }
    assert!(call("resolve", json!({"id":"missing:1:0"})).is_err());
}

#[test]
fn encrypted_transport_is_not_a_playable_mp3() {
    let request = call("resolve", json!({"id":"track:9"})).unwrap();
    let info = api(&request, json!([song(9)])).unwrap();
    let mut variant = json!({"preview":false,"codec":"mp3","bitrateInKbps":320,
        "downloadInfoUrl":"https://storage.mds.yandex.net/protected"});
    for transport in [json!("encrypted"), json!(""), json!(null), json!(false), json!("other")] {
        variant["transport"] = transport;
        assert_eq!(api(&info, json!([variant])).unwrap(), json!({"unavailable":true}));
    }
    variant["transport"] = json!("encrypted");
    let mut raw = variant.clone();
    raw["transport"] = json!("raw");
    raw["bitrateInKbps"] = json!(128);
    raw["downloadInfoUrl"] = json!("https://storage.mds.yandex.net/raw");
    let chosen = api(&info, json!([variant, raw])).unwrap();
    assert_eq!(chosen["$call"]["params"]["path"], "/raw");
    raw["key"] = json!("not-public");
    assert_eq!(api(&info, json!([raw])).unwrap(), json!({"unavailable":true}));
}

#[test]
fn playback_rejects_previews_and_refreshes_once() {
    let req = call("resolve", json!({"id":"track:9"})).unwrap();
    assert_eq!(api(&req, json!([song(8)])).unwrap(), json!({"unavailable":true}));
    let info = api(&req, json!([song(9)])).unwrap();
    assert_eq!(info["$call"]["method"], "account.request");
    let mut entry = json!({"preview":true,"codec":"mp3","downloadInfoUrl":"https://storage.mds.yandex.net/info/9"});
    assert_eq!(api(&info, json!([entry])).unwrap(), json!({"unavailable":true}));
    entry["preview"] = json!(false);
    let location = api(&info, json!([entry])).unwrap();
    assert_eq!(location["$call"]["params"]["path"], "/info/9");
    let expired = json!({"status":403,"text":"private"});
    let refresh = continuation(&location, expired.clone(), Value::Null).unwrap();
    assert_eq!(refresh["$call"]["params"], info["$call"]["params"]);
    let second = api(&refresh, json!([entry])).unwrap();
    assert!(continuation(&second, expired, Value::Null).is_err());
    let xml = "<download-info><host>mds.storage.yandex.net</host><path>/a/b.mp3</path><ts>123abcde123abcde</ts><s>test</s></download-info>";
    for bad in [xml.replace("mds.storage.yandex.net", "example.org"), xml.replace("/a/", "/../")] {
        assert!(continuation(&second, json!({"status":200,"text":bad}), Value::Null).is_err());
    }
    let audio = continuation(&second, json!({"status":200,"text":xml}), Value::Null).unwrap();
    assert_eq!(continuation(&second, json!({"text":xml}), Value::Null).unwrap(), audio);
    for bad in [
        json!({"status":null,"text":xml}),
        json!({"status":"200","text":xml}),
        json!({"error":true,"text":xml}),
        json!({"text":"bad"}),
    ] {
        assert!(continuation(&second, bad, Value::Null).is_err());
    }
    let url = audio["stream"]["url"].as_str().unwrap();
    assert!(url.starts_with("https://mds.storage.yandex.net/get-mp3/") && url.ends_with("/123abcde123abcde/a/b.mp3"));
    assert_eq!(audio["stream"]["duration_ms"], 123000);
    entry["downloadInfoUrl"] = json!("https://api.music.yandex.net/info/9?format=xml");
    let alternate = api(&info, json!([entry])).unwrap();
    assert_eq!(alternate["$call"]["method"], "http.get");
    assert_eq!(alternate["$call"]["params"]["host"], "api.music.yandex.net");
    assert_eq!(alternate["$call"]["params"]["path"], "/info/9?format=xml");
    let xml = xml.replace("mds.storage.yandex.net", "api.music.yandex.net");
    let audio = continuation(&alternate, json!({"status":200,"text":xml}), Value::Null).unwrap();
    assert!(audio["stream"]["url"].as_str().unwrap().starts_with("https://api.music.yandex.net/get-mp3/"));
    for host in ["api.music.yandex.net.other.org", "api.music.yandex.net@other.org", "api.music.yandex.net:444"] {
        entry["downloadInfoUrl"] = json!(format!("https://{host}/info"));
        assert_eq!(api(&info, json!([entry])).unwrap(), json!({"unavailable":true}));
    }
    entry["downloadInfoUrl"] = json!("https://storage.mds.yandex.net.example.org/info");
    assert_eq!(api(&info, json!([entry])).unwrap(), json!({"unavailable":true}));
}

#[test]
fn collection_binds_to_account_and_handles_missing_tracks() {
    let req = library::browse("library-tracks", 0).unwrap();
    let list = api(&req, json!({"account":{"uid":42}})).unwrap();
    assert!(api(&list, json!({"library":{"uid":43,"tracks":[]}})).is_err());
    let meta = api(&list, json!({"library":{"uid":42,"tracks":[{"id":9},null,{"id":9}]}})).unwrap();
    let page = api(&meta, json!([song(9)])).unwrap();
    assert_eq!(page["items"][0], page["items"][2]);
    assert_eq!(page["items"][0]["liked"], true);
    assert_eq!(page["items"][1]["title"], "Unavailable");
    assert!(page["items"][1]["play"].is_null());
    for (add, action) in [(true, "add-multiple"), (false, "remove")] {
        let change = library::like(&json!({"id":"track:9"}), add).unwrap();
        let write = api(&change, json!({"account":{"uid":42}})).unwrap();
        assert_eq!(
            write["$call"]["params"],
            json!({"path":format!("/users/42/likes/tracks/{action}"),"method":"POST","form":{"track-ids":"9"}})
        );
        assert!(api(&write, json!({"revision":3})).unwrap().get("item_state").is_none());
    }
}

#[test]
fn menu_requires_explicit_host_support_even_on_cached_pages() {
    let req = call("browse", json!({"tab":"picks","locale":"ru","item_actions":true})).unwrap();
    let save = api(&req, json!([{"uid":414787002,"kind":9,"visibility":"public","title":"Sky"}])).unwrap();
    assert!(save["$call"]["params"]["value"]["items"][0].get("actions").is_none());
    let live = continuation(&save, Value::Null, Value::Null).unwrap();
    assert_eq!(live["items"][0]["actions"], json!(["like"]));
    for params in [
        json!({"tab":"picks"}),
        json!({"tab":"picks","locale":"ru"}),
        json!({"tab":"picks","locale":"en","item_actions":false}),
    ] {
        let old = call("browse", params).unwrap();
        let read = continuation(&old, Value::Null, json!({"code":"host_error"})).unwrap();
        let page = continuation(&read, json!({"value":live}), Value::Null).unwrap();
        assert!(array(&page["items"]).iter().all(|i| i.get("actions").is_none()));
    }
    let read = continuation(&req, Value::Null, json!({"code":"host_error"})).unwrap();
    let page = continuation(&read, json!({"value":live}), Value::Null).unwrap();
    assert_eq!(page["items"][0]["actions"], json!([]));
    assert_eq!(page["items"][1]["actions"], json!([]));
    for id in ["wave", "personal:1:2", "missing:0", "records:3"] {
        assert_eq!(library::actions(&json!({"id":id})), json!([]));
    }
    assert_eq!(library::actions(&json!({"id":"artist:7"})), json!([]));
}

#[test]
fn liked_collection_is_opt_in_and_does_not_replace_item_state() {
    for (method, key, value, data) in [
        ("browse", "tab", "library-albums", json!([{"album":{"id":7,"title":"Sea"}}])),
        ("browse", "tab", "library-artists", json!([{"artist":{"id":4,"name":"Rain"}}])),
        ("detail", "id", "tab:library-playlists", json!([{"playlist":{"uid":17,"kind":9,"title":"Night"}}])),
    ] {
        for enabled in [false, true] {
            let req = call(method, json!({(key):value,"locale":"en","item_actions":true,"liked_collection":enabled}))
                .unwrap();
            let list = api(&req, json!({"account":{"uid":42}})).unwrap();
            let page = api(&list, data.clone()).unwrap();
            assert_eq!(page.get("liked_collection").and_then(Value::as_bool), enabled.then_some(true));
            assert_eq!(page["items"][0]["liked"], true);
            assert_eq!(page["items"][0]["actions"], json!(["unlike"]));
        }
    }
    for tab in ["home", "library-owned", "picks"] {
        let req = call("browse", json!({"tab":tab,"locale":"en","liked_collection":true})).unwrap();
        assert!(req["$call"]["state"].get("liked_collection").is_none());
    }
}

#[test]
fn search_checks_membership_once_per_page_and_keeps_guest_results() {
    let data = json!({"tracks":{"total":2,"results":[song(8),song(9)]}});
    let search =
        |likes| call("search", json!({"query":"Sky","locale":"ru","item_actions":true,"likes":likes})).unwrap();
    let public = api(&search(false), data.clone()).unwrap();
    assert_eq!(public["items"][0]["actions"], json!(["like"]));
    let status = api(&search(true), data).unwrap();
    assert_eq!(status["$call"]["on_error"], true);
    assert_eq!(continuation(&status, Value::Null, json!({"code":"host_error"})).unwrap(), public);
    let list = api(&status, json!({"account":{"uid":42}})).unwrap();
    assert_eq!(list["$call"]["params"]["path"], "/users/42/likes/tracks");
    assert_eq!(list["$call"]["on_error"], true);
    assert_eq!(api(&list, json!({"library":{"uid":43,"tracks":[]}})).unwrap(), public);
    let page = api(&list, json!({"library":{"uid":42,"tracks":[{"id":"9"}]}})).unwrap();
    assert_eq!(page["items"][0]["liked"], false);
    assert_eq!(page["items"][0]["actions"], json!(["like"]));
    assert_eq!(page["items"][1]["liked"], true);
    assert_eq!(page["items"][1]["actions"], json!(["unlike"]));
}

#[test]
fn artist_overview_checks_the_subject_and_both_sections() {
    let req = call(
        "detail",
        json!({"id":"artist:4","links":true,"subject":true,"locale":"en","likes":true,"item_actions":true}),
    )
    .unwrap();
    let status =
        api(&req, json!({"artist":{"id":4,"name":"Rain"},"popularTracks":[song(9)],"albums":[{"title":"Sea","id":7}]}))
            .unwrap();
    let artists = api(&status, json!({"account":{"uid":42}})).unwrap();
    let albums = api(&artists, json!([{"artist":{"id":4}}])).unwrap();
    let tracks = api(&albums, json!([{"album":{"id":7}}])).unwrap();
    let page = api(&tracks, json!({"library":{"uid":42,"tracks":[]}})).unwrap();
    assert_eq!(page["subject"]["actions"], json!(["unlike"]));
    assert_eq!(page["items"][0]["liked"], false);
    assert_eq!(page["items"][1]["liked"], true);
}

#[test]
fn metadata_and_wave_keep_actions_inside_the_stream() {
    let req = call(
        "metadata",
        json!({"ids":["track:9","track:8","track:7","track:9"],"stream_details":true,"item_actions":true}),
    )
    .unwrap();
    let status = api(&req, json!([song(7), song(9)])).unwrap();
    let annotate = |req: &Value| {
        let list = api(req, json!({"account":{"uid":42}})).unwrap();
        api(&list, json!({"library":{"uid":42,"tracks":[{"id":9}]}})).unwrap()
    };
    let rows = annotate(&status);
    assert_eq!(rows[0]["stream"]["actions"], json!(["unlike"]));
    assert_eq!(rows[0], rows[3]);
    assert!(rows[1].is_null());
    assert_eq!(rows[2]["stream"]["liked"], false);
    let wave = json!({"$call":{"state":{"op":"wave:saved","item_actions":true,"stream_details":true,
        "reply":{"items":[{"id":"track:9","stream":playback::stream(&song(9))}],"next_cursor":"wave_a"}}}});
    let batch = annotate(&continuation(&wave, Value::Null, Value::Null).unwrap());
    assert_eq!(batch["items"][0]["stream"]["liked"], true);
    assert!(batch["items"][0].get("actions").is_none());
    assert_eq!(batch["next_cursor"], "wave_a");
}

#[test]
fn menu_changes_only_after_a_confirmed_like() {
    let req = call("browse", json!({"tab":"library-tracks","locale":"en","item_actions":true})).unwrap();
    let list = api(&req, json!({"account":{"uid":42}})).unwrap();
    let meta = api(&list, json!({"library":{"uid":42,"tracks":[{"id":9}]}})).unwrap();
    let page = api(&meta, json!([song(9)])).unwrap();
    let mut selection = page["items"][0].clone();
    assert_eq!(selection["actions"], json!(["unlike"]));
    for (action, next, liked) in [("unlike", "like", false), ("like", "unlike", true)] {
        let req = handle(Request {
            method: "action.run".into(),
            params: json!({"action":action,"context":{"selection":selection}}),
        })
        .unwrap();
        let write = api(&req, json!({"account":{"uid":42}})).unwrap();
        assert!(api(&write, json!({})).is_err());
        let reply = api(&write, json!({"revision":4})).unwrap();
        assert_eq!(reply["item_state"], json!({"liked":liked,"actions":[next]}));
        selection["actions"] = reply["item_state"]["actions"].clone();
    }
}

#[test]
fn wave_refill_keeps_only_playback_fields_during_revision_retry() {
    let first = api(
        &WaveCache::default().open("start:wave"),
        json!({"radioSessionId":"test","batchId":"b1","sequence":[{"track":song(9)}]}),
    )
    .unwrap();
    let value = &first["$call"]["params"]["value"];
    let reply = continuation(&first, json!({"revision":1}), Value::Null).unwrap();
    let read = wave::next(&reply["next_cursor"]).unwrap();
    let next = continuation(&read, json!({"revision":1,"value":value}), Value::Null).unwrap();
    let mut track = song(12);
    track["albums"][0]["coverUri"] = json!("x".repeat(8192));
    track["artists"][0]["popularTracks"] = json!("x".repeat(8192));
    let batch = json!({"batchId":"b2","sequence":vec![json!({"track":track});5],"wave":{"idForFrom":"source","image":"x".repeat(8192)}});
    let reload = api(&next, batch).unwrap();
    assert!(reload.to_string().len() < 3000);
    let save = continuation(&reload, json!({"revision":2,"value":value}), Value::Null).unwrap();
    let retry = continuation(&save, Value::Null, json!({"code":"stale_revision"})).unwrap();
    let save = continuation(&retry, json!({"revision":3,"value":value}), Value::Null).unwrap();
    assert_eq!(save["$call"]["params"]["if_revision"], 3);
    let page = continuation(&save, json!({"revision":4}), Value::Null).unwrap();
    // A repeat of the same cursor must not send another request to the station.
    let cached = json!({"revision":4,"value":save["$call"]["params"]["value"]});
    assert_eq!(continuation(&read, cached, Value::Null).unwrap(), page);
    assert_eq!(array(&page["items"]).len(), 5);
    assert_eq!(page["items"][0]["stream"]["title"], "Sky");
    assert!(page["items"][0]["stream"].get("artist_id").is_none());
}

#[test]
fn wave_repeats_a_pending_refill_until_its_first_track_starts() {
    // The player can pause after the guest saved a refill but before it could append it.
    let start = WaveCache::default().open("start:wave");
    let save = api(
        &start,
        json!({"radioSessionId":"test","batchId":"b1",
        "sequence":[{"track":song(9)},{"track":song(9)},{"track":song(10)}]}),
    )
    .unwrap();
    let cache = |call: &Value, rev| json!({"value":call["$call"]["params"]["value"],"revision":rev});
    let first = continuation(&save, json!({"revision":1}), Value::Null).unwrap();
    let read = wave::next(&first["next_cursor"]).unwrap();
    let refill = continuation(&read, cache(&save, 1), Value::Null).unwrap();
    let page = continuation(&refill, json!({"revision":2}), Value::Null).unwrap();
    assert_eq!(array(&page["items"]).len(), 2);
    // Two calls can read the same revision if the listener resumes before the first reply arrives.
    let raced = continuation(&refill, Value::Null, json!({"code":"stale_revision"})).unwrap();
    assert_eq!(continuation(&raced, cache(&refill, 2), Value::Null).unwrap(), page);
    // Keep distinct occurrences of track 9. Starting the preceding copy doesn't acknowledge the refill.
    let started = |context: &Value| {
        wave::event(&json!({"id":"track:9","entry":1,"play_id":1,
        "kind":"started","at_ms":1000,"played_ms":0,"event_context":context}))
        .unwrap()
    };
    let previous = continuation(&started(&first["items"][0]["event_context"]), cache(&refill, 2), Value::Null).unwrap();
    assert_eq!(continuation(&read, cache(&previous, 3), Value::Null).unwrap(), page);
    let stale = wave::next(&json!("wave_other_1")).unwrap();
    assert!(continuation(&stale, cache(&previous, 3), Value::Null).is_err());
    let played = continuation(&started(&page["items"][0]["event_context"]), cache(&previous, 3), Value::Null).unwrap();
    assert!(continuation(&read, cache(&played, 4), Value::Null).is_err());
    let next = wave::next(&page["next_cursor"]).unwrap();
    let request = continuation(&next, cache(&played, 4), Value::Null).unwrap();
    assert_eq!(request["$call"]["params"]["path"], "/rotor/session/test/tracks");
}

#[test]
fn wave_buffers_first_batch_and_sends_only_real_playback_events() {
    let start = WaveCache::default().open("start:wave");
    let save =
        api(&start, json!({"radioSessionId":"test","batchId":"b1","sequence":[{"track":song(9)},{"track":song(9)}]}))
            .unwrap();
    let cache = json!({"value":save["$call"]["params"]["value"],"revision":1});
    let first = continuation(&save, json!({"revision":1}), Value::Null).unwrap();
    assert_eq!(array(&first["items"]).len(), 1);
    let next = wave::next(&first["next_cursor"]).unwrap();
    let store = continuation(&next, cache.clone(), Value::Null).unwrap();
    assert_eq!(store["$call"]["method"], "storage.set");
    let second = continuation(&store, json!({"revision":2}), Value::Null).unwrap();
    assert_ne!(first["items"][0]["event_context"], second["items"][0]["event_context"]);
    let mut event = json!({"id":"track:9","entry":1,"play_id":1,"kind":"started","at_ms":1000,"played_ms":0,"event_context":first["items"][0]["event_context"]});
    let update = continuation(&wave::event(&event).unwrap(), cache, Value::Null).unwrap();
    let radio = continuation(&update, json!({"revision":3}), Value::Null).unwrap();
    assert_eq!(radio["$call"]["params"]["body"]["event"]["type"], "radioStarted");
    let started = continuation(&radio, json!({"status":200}), Value::Null).unwrap();
    assert_eq!(started["$call"]["params"]["body"]["event"]["type"], "trackStarted");
    event["kind"] = json!("skipped");
    event["played_ms"] = json!(1250);
    let update = continuation(
        &wave::event(&event).unwrap(),
        json!({"value":update["$call"]["params"]["value"],"revision":3}),
        Value::Null,
    )
    .unwrap();
    let history = array(&update["$call"]["params"]["value"]["history"]);
    assert_eq!(history.len(), 1);
    assert_eq!(history[0][0], second["items"][0]["event_context"]);
    let skip = continuation(&update, json!({"revision":4}), Value::Null).unwrap();
    assert_eq!(skip["$call"]["params"]["body"]["event"]["totalPlayedSeconds"], 1.25);
}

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
    assert_eq!(req["$call"]["params"]["path"], "/search?type=artist&text=%D0%AF%20%26%3F&page=0&page-size=24");
    let page = response(req, json!({"artists":{"total":25,"results":[{"id":"9","name":"One"}]}}));
    assert_eq!(page["next_cursor"], "1");
    assert_eq!(page["items"][0]["id"], "artist:9");
    let other = search("track", "Я &?", 1).unwrap();
    assert_eq!(other["$call"]["state"]["op"], "track");
    assert_eq!(other["$call"]["state"]["page"], 1);
    let empty = response(other, json!({"type":"track"}));
    assert_eq!(empty["items"], json!([]));
}

#[test]
fn shared_links_never_forward_parameters() {
    let req = call("search", json!({"query":"https://music.yandex.ru/album/1/track/2?extra=ignored"})).unwrap();
    assert_eq!(req, call("detail", json!({"id":"track:2"})).unwrap());
    for id in ["track:../", "artist:0?x", "playlist:4:-1", "matches:matches:album:1", "find:other:x"] {
        assert!(detail(id, 0).is_err());
    }
    for query in ["https://example.org/track/4", "https://music.yandex.ru/users/name/playlists/1", "  "] {
        assert!(call("search", json!({"query":query})).is_err());
    }
    for bad in [json!(-1), json!("4294967296"), json!("+2")] {
        assert!(call("browse", json!({"tab":"picks","cursor":bad})).is_err());
    }
}

#[test]
fn playlist_edits_use_the_signed_in_owner_and_the_original_position() {
    let entry = json!({"track":song(9),"id":9,"albumId":21});
    let list = json!({"tracks":[entry,null,entry],"title":"Night","uid":42,"kind":9,"revision":7,
        "trackCount":27,"pager":{"page":1,"perPage":24,"total":27}});
    let account = json!({"account":{"uid":42}});
    let open = |params: Value, uid: u64| {
        let start = call("detail", params).unwrap();
        let reply = api(&start, list.clone()).unwrap();
        if reply["$call"].is_null() {
            return reply;
        }
        let likes = api(&reply, json!({"account":{"uid":uid}})).unwrap();
        continuation(&likes, Value::Null, json!({"code":"unavailable"})).unwrap()
    };
    let mut params = json!({"id":"personal:42:9","cursor":"1","locale":"en","likes":true,"item_actions":true});
    let old = open(params.clone(), 42);
    assert!(old["items"][0].get("playlist_edit").is_none());
    params["playlist_edits"] = json!(true);
    let own = open(params.clone(), 42);
    assert!(own.get("$playlist").is_none());
    let row = &own["items"][2];
    assert_eq!(row["album_id"], "album:21");
    assert_eq!(own["items"][0]["playlist_edit"]["remove"]["entry"], "7:24");
    assert!(own["items"][1].get("playlist_edit").is_none());
    assert_eq!(
        row["playlist_edit"],
        json!({"add":true,"remove":{"playlist":"personal:42:9","title":"Night","entry":"7:26"}})
    );
    assert_eq!(open(params.clone(), 8)["items"][0]["playlist_edit"], json!({"add":true}));
    params["likes"] = json!(false);
    assert!(open(params, 42)["items"][0].get("playlist_edit").is_none());
    let remove = &row["playlist_edit"]["remove"];
    let mut item = row.clone();
    item.as_object_mut().unwrap().remove("playlist_edit");
    let edit = call(
        "playlist_edit",
        json!({"op":"remove","selection":item,"playlist":remove["playlist"],"entry":remove["entry"]}),
    )
    .unwrap();
    let reread = api(&edit, account).unwrap();
    assert_eq!(reread["$call"]["params"]["path"], "/users/42/playlists/9?page=1&page-size=24");
    let submit = api(&reread, list.clone()).unwrap();
    assert_eq!(submit["$call"]["params"]["method"], "POST");
    assert_eq!(submit["$call"]["params"]["form"]["revision"], "7");
    let diff: Value = serde_json::from_str(submit["$call"]["params"]["form"]["diff"].as_str().unwrap()).unwrap();
    assert_eq!(diff, json!([{"op":"delete","from":26,"to":27}]));
    assert_eq!(
        continuation(&submit, Value::Null, json!({"code":"timeout"})).unwrap(),
        json!({"ok":false,"error":"uncertain"})
    );
    let mut changed = list;
    changed["revision"] = json!(8);
    assert_eq!(api(&reread, changed).unwrap(), json!({"ok":false,"error":"changed"}));
}

#[test]
fn owner_can_remove_the_only_unavailable_track_without_a_like_lookup() {
    let params = json!({"id":"personal:42:9","likes":true,"item_actions":true,"playlist_edits":true});
    let start = call("detail", params).unwrap();
    let mut track = song(9);
    track["available"] = json!(false);
    let mut list = json!({"tracks":[null,{"id":9,"track":track}],"title":"Night","uid":42,"kind":9,
        "revision":7,"trackCount":2,"pager":{"page":0,"perPage":24,"total":2}});
    let request = api(&start, list.clone()).unwrap();
    assert!(request["$call"].is_object());
    let result = api(&request, json!({"account":{"uid":42}})).unwrap();
    assert!(result.get("$call").is_none());
    assert!(result["items"][0].get("playlist_edit").is_none());
    assert_eq!(
        result["items"][1]["playlist_edit"],
        json!({"remove":{"playlist":"personal:42:9","title":"Night","entry":"7:1"}})
    );
    let other = api(&request, json!({"account":{"uid":8}})).unwrap();
    assert!(other["items"][1].get("playlist_edit").is_none());
    let failed = continuation(&request, Value::Null, json!({"code":"unavailable"})).unwrap();
    assert!(failed["items"][1].get("playlist_edit").is_none());
    list["tracks"][1] = Value::Null;
    assert!(api(&start, list).unwrap().get("$call").is_none());
}

#[test]
fn search_can_offer_an_authenticated_picker_without_a_playlist_context() {
    let start = call(
        "search",
        json!({"query":"Sky","likes":true,"item_actions":true,"playlist_edits":true,"cache_reads":true}),
    )
    .unwrap();
    let account = json!({"account":{"uid":42}});
    let status = api(&start, json!({"tracks":{"total":1,"results":[song(8)]}})).unwrap();
    let likes = api(&status, account.clone()).unwrap();
    let page = api(&likes, json!({"tracks":[]})).unwrap();
    let mut item = page["items"][0].clone();
    assert_eq!(item.as_object_mut().unwrap().remove("playlist_edit"), Some(json!({"add":true})));
    let pick = call("playlist_choices", json!({"selection":item,"locale":"en"})).unwrap();
    assert_eq!(pick["$call"]["params"], json!({"path":"/account/status"}));
    let lists = api(&pick, account).unwrap();
    assert!(lists["$call"]["params"].get("cache_read").is_none());
    let choices =
        api(&lists, json!([{"uid":42,"kind":4,"title":"Jazz"},{"uid":5,"kind":4,"title":"Followed"}])).unwrap();
    assert_eq!(choices["items"], json!([{"id":"personal:42:4","title":"Jazz"}]));
}

#[test]
fn playlist_keeps_order_and_missing_entries() {
    let r = detail("playlist:42:9", 0).unwrap();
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
        assert_eq!(item["play"], true);
    }
    let track = response(detail("track:1", 0).unwrap(), json!([t]));
    assert_eq!(track["items"][0]["id"], "track:1");
    assert!(track.get("$call").is_none());
    assert!(detail("matches:album:2", 0).is_err());
    assert!(call("resolve", json!({"id":FILE})).is_err());
    assert!(call("metadata", json!({"ids":[FILE]})).is_err());
}

#[test]
fn invalid_response_and_removed_settings() {
    for tab in ["saved", "chart", "albums", "artists"] {
        let req = call("browse", json!({"tab":tab})).unwrap();
        for (settings, expected) in [(json!({}), "home"), (json!({"start":"library-albums"}), "library-albums")] {
            assert_eq!(continuation(&req, settings, Value::Null).unwrap()["$call"]["state"]["tab"], expected);
        }
    }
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
    let req = call("browse", json!({"tab":"picks"})).unwrap();
    let data = json!({"result":vec![json!({"uid":414787002,"kind":9,"visibility":"public","title":"Sky","coverUri":"avatars.yandex.net/get-music-content/42/song/%%"});18]});
    let save = continuation(&req, json!({"status":200,"text":data.to_string()}), Value::Null).unwrap();
    assert_eq!(save["$call"]["method"], "storage.set");
    let live = continuation(&save, Value::Null, json!({"code":"quota_exceeded"})).unwrap();
    assert_eq!(array(&live["items"]).len(), 1);
    let next = call("browse", json!({"tab":"picks","cursor":live["next_cursor"]})).unwrap();
    assert_eq!(next["$call"]["state"]["page"], 1);
    assert!(next["$call"]["state"]["cache"].is_null());
    let last = response(next, data["result"].clone());
    assert_eq!(last["items"], json!([]));
    assert!(last["next_cursor"].is_null());
    let fallback = continuation(&req, Value::Null, json!({"code":"host_error"})).unwrap();
    assert_eq!(fallback["$call"]["method"], "storage.get");
    let copy = continuation(&fallback, json!({"value":live}), Value::Null).unwrap();
    assert_eq!(copy["items"][0]["id"], "offline");
    assert!(!copy.to_string().contains("https://"));
    assert!(copy["next_cursor"].is_null());
    assert!(continuation(&fallback, json!({"value":null}), Value::Null).is_err());
    for r in [call("search", json!({"query":"private"})), call("browse", json!({"tab":"picks","cursor":"1"}))] {
        assert!(continuation(&r.unwrap(), Value::Null, json!({"code":"host_error"})).is_err());
    }
}

#[test]
fn album_and_artist_actions_use_their_own_ids() {
    for kind in ["artist", "album"] {
        let item = json!({"id":format!("{kind}:7"),"open":true,"liked":true,"actions":["unlike"]});
        assert_eq!(library::actions(&item), json!(["unlike"]));
        for add in [true, false] {
            let req = library::like(&item, add).unwrap();
            let post = api(&req, json!({"account":{"uid":42}})).unwrap();
            let action = if add { "add-multiple" } else { "remove" };
            assert_eq!(
                post["$call"]["params"],
                json!({"method":"POST","path":format!("/users/42/likes/{kind}s/{action}"),"form":{format!("{kind}-ids"):"7"}})
            );
            assert!(api(&post, json!({"revision":1})).is_err());
            assert_eq!(api(&post, json!("ok")).unwrap()["item_state"]["liked"], add);
        }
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
    let request = detail("playlist:42:9", 0).unwrap();
    let t = json!({"track":{"id":7,"title":"Sky","coverUri":"invalid","albums":[{"id":1,"coverUri":uri}]}});
    let page = response(request, json!({"tracks":[t],"pager":{"total":1}}));
    assert!(page["items"][0]["artwork"].is_string());
}

fn playlist_batch(ids: impl IntoIterator<Item = u64>) -> Value {
    Value::Array(
        ids.into_iter().map(|kind| json!({"uid":42,"kind":kind,"title":"Mix","visibility":"public"})).collect(),
    )
}

#[test]
fn public_playlists_keep_the_first_occurrence_across_pages() {
    let first = call("search", json!({"query":"playlists:42"})).unwrap();
    let first = response(first, playlist_batch(1..=18));
    assert_eq!(array(&first["items"]).len(), 18);
    let next =
        call("search", json!({"query":"https://music.yandex.ru/users/42/playlists","cursor":first["next_cursor"]}))
            .unwrap();
    assert_eq!(next["$call"]["params"]["path"], "/users/42/playlists/list?page=1&page-size=18");
    let second = response(next, playlist_batch([19, 20, 18, 17].into_iter().chain(21..=34)));
    assert_eq!(array(&second["items"]).len(), 16);
    for (i, item) in array(&second["items"]).iter().enumerate() {
        assert_eq!(item["id"], format!("playlist:42:{}", 19 + i));
    }
    let last = call("search", json!({"query":"playlists:42","cursor":second["next_cursor"]})).unwrap();
    assert_eq!(last["$call"]["params"]["path"], "/users/42/playlists/list?page=2&page-size=18");
    let last = response(last, playlist_batch([33, 35, 35, 36, 34]));
    assert_eq!(array(&last["items"]).len(), 2);
    assert_eq!(last["items"][0]["id"], "playlist:42:35");
    assert_eq!(last["items"][1]["id"], "playlist:42:36");
    assert!(last["next_cursor"].is_null());
}

#[test]
fn public_cursor_is_bounded_and_only_valid_for_its_owner() {
    let mut cursor = Value::Null;
    let mut ids = (0..100).map(|i| u64::MAX - i);
    for page in 0..5 {
        let request = call("search", json!({"query":"playlists:42","cursor":cursor})).unwrap();
        assert_eq!(request["$call"]["state"]["page"], page);
        let reply = response(request, playlist_batch(ids.by_ref().take(18)));
        cursor = reply["next_cursor"].clone();
        assert!(cursor.as_str().unwrap().len() <= 1024);
    }
    for query in ["playlists:43", "track:42", "playlist:42:1", "artist:Test"] {
        assert!(call("search", json!({"query":query,"cursor":cursor})).is_err());
    }
    for bad in ["[0,42,[1]]", "[1,42,[]]", "[1,42,[-1]]", "[2,42,[3]]ignored", "[4294967296,42,[1]]"] {
        assert!(call("search", json!({"query":"playlists:42","cursor":bad})).is_err());
    }
    let old = call("search", json!({"query":"playlists:42","cursor":"4294967295"})).unwrap();
    assert!(response(old, playlist_batch(0..18))["next_cursor"].is_null());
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
    let req = call("browse", json!({"tab":"picks"})).unwrap();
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
    assert_eq!(detail(id, 0).unwrap()["$call"]["params"]["path"], "/artists/42/also-albums?page=0&page-size=24");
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
    let last = detail("playlist:42:9", u32::MAX).unwrap();
    let result = response(last, json!({"pager":{"total":99999999999_u64},"tracks":[{"track":{"id":1,"title":"Sky"}}]}));
    assert!(result["next_cursor"].is_null());
    for cursor in [json!("00000000001"), json!(""), json!(1), json!(false)] {
        assert!(call("browse", json!({"tab":"picks","cursor":cursor})).is_err());
    }
    let req = detail("related:1", 1 << 31).unwrap();
    let page = response(req, json!({"similarTracks":[{"id":2,"title":"Other"}]}));
    assert!(array(&page["items"]).is_empty());
}

#[test]
fn home_only_marks_liked_album_tiles_when_supported() {
    for enabled in [false, true] {
        let req =
            call("browse", json!({"tab":"home","locale":"ru","liked_sections":enabled,"item_actions":true})).unwrap();
        let likes = api(&req, json!({"account":{"uid":42}})).unwrap();
        let own = api(&likes, json!([{"album":{"id":7,"title":"Sky"}}])).unwrap();
        let page = api(&own, json!([{"uid":42,"kind":9,"title":"Mix"}])).unwrap();
        assert!(page.get("liked_collection").is_none());
        assert!(page["sections"][0].get("liked_collection").is_none());
        assert_eq!(page["sections"][1]["liked_collection"].as_bool(), enabled.then_some(true));
        assert!(page["sections"][2].get("liked_collection").is_none());
        assert_eq!(page["items"][1]["liked"], true);
        assert_eq!(page["items"][1]["actions"], json!(["unlike"]));
    }
}

#[test]
fn home_keeps_personal_playlists_authenticated_and_waits_for_play() {
    let req = library::browse("home", 0).unwrap();
    let likes = api(&req, json!({"account":{"uid":42}})).unwrap();
    let own = api(&likes, json!([{"album":{"id":7,"title":"Album"}}])).unwrap();
    let page = api(&own, json!([{"uid":42,"kind":9,"title":"Private"},{"uid":43,"kind":8,"title":"Other"}])).unwrap();
    assert_eq!(page["items"][0]["radio_cursor"], "start:wave");
    assert_eq!(page["items"][1]["id"], "album:7");
    assert_eq!(page["items"][2]["id"], "personal:42:9");
    assert_eq!(array(&page["items"]).len(), 3);
    assert_eq!(page["sections"][2]["start"], 2);
    let request = detail("personal:42:9", 0).unwrap();
    assert_eq!(request["$call"]["method"], "account.request");
    assert!(detail("personal:42:9?x", 0).is_err());
}

#[test]
fn modern_navigation_keeps_search_and_artist_links_out_of_results() {
    let desc = call("describe", json!({"locale":"en","links":true})).unwrap();
    let tabs = continuation(&desc, json!({}), Value::Null).unwrap();
    assert_eq!(
        array(&tabs["tabs"]).iter().map(|t| t["id"].as_str().unwrap()).collect::<Vec<_>>(),
        ["home", "library-albums", "library-tracks", "library-artists", "library-owned", "picks"]
    );
    let req = call("search", json!({"locale":"ru","categories":true,"query":"album:Sky"})).unwrap();
    for body in [json!({"type":"album"}), json!({"albums":{"total":1,"results":[{"id":7,"title":"Sky"}]}})] {
        let page = api(&req, body).unwrap();
        assert_eq!(page["selected_category"], "album:");
        assert_eq!(page["categories"][2]["title"], "Альбомы");
        assert!(array(&page["items"]).iter().all(|i| i["kind"] == "album"));
    }
    let req = call("detail", json!({"locale":"ru","links":true,"id":"artist:4"})).unwrap();
    let body = json!({"artist":{"id":4,"name":"Rain","cover":{"uri":"avatars.yandex.net/get-music-content/42/img/%%"}},"popularTracks":[song(9)],"albums":[{"title":"Sky","id":7}]});
    let page = api(&req, body.clone()).unwrap();
    assert!(page.get("subject").is_none());
    let req =
        call("detail", json!({"locale":"en","links":true,"id":"artist:4","subject":true,"item_actions":true})).unwrap();
    let subject = api(&req, body).unwrap()["subject"].clone();
    assert_eq!(subject["id"], "artist:4");
    assert_eq!(subject["actions"], json!(["like"]));
    assert!(page.get("action_labels").is_none());
    let localized =
        call("detail", json!({"locale":"ru-RU","links":true,"id":"artist:4","action_labels":true})).unwrap();
    let translated = api(&localized, json!({"artist":{"id":4,"name":"Rain"},"popularTracks":[song(9)]})).unwrap();
    assert_eq!(translated["action_labels"]["like"], "Мне нравится");
    assert_eq!(translated["action_labels"]["unlike"], "Убрать лайк");
    assert_eq!(subject["open"], false);
    assert_eq!(page["heading"]["title"], "Rain");
    assert!(page["heading"]["artwork"].is_string());
    assert_eq!(page["sections"][1]["start"], 1);
    assert_eq!(page["links"][0]["id"], "songs:4");
    assert_eq!(page["links"][0]["title"], "Популярные треки");
    let list = detail("songs:4", 0).unwrap();
    assert_eq!(response(list, json!({"tracks":[song(9)],"pager":{"total":1}}))["items"][0]["id"], "track:9");
}

#[test]
fn private_playlists_stay_in_account_requests() {
    let req = call("browse", json!({"locale":"en","links":true,"tab":"library-owned"})).unwrap();
    let account = json!({"account":{"uid":42}});
    let own = api(&req, account.clone()).unwrap();
    let page = api(&own, json!([])).unwrap();
    let follow = call("detail", json!({"id":page["links"][0]["id"],"locale":"en","item_actions":true})).unwrap();
    let likes = api(&follow, account.clone()).unwrap();
    let liked = api(&likes, json!([{"playlist":{"uid":99,"kind":7,"title":"Sun"}}])).unwrap();
    let item = &liked["items"][0];
    assert_eq!(item["actions"], json!(["unlike"]));
    let post = api(&library::like(item, false).unwrap(), account).unwrap();
    assert_eq!(post["$call"]["params"]["form"], json!({"playlist-ids":"99:7"}));
    assert_eq!(api(&post, json!("ok")).unwrap()["item_state"]["actions"], json!(["like"]));
    assert!(library::like(&json!({"id":"personal:42:1"}), true).is_err());
    assert!(library::like(&json!({"id":"playlist:42:1/2"}), true).is_err());
}

#[test]
fn stream_details_follow_the_selected_variant() {
    let mut track = song(9);
    track["albums"][0]["coverUri"] = json!("avatars.yandex.net/get-music-content/9/art/%%");
    for details in [false, true] {
        let req = call("resolve", json!({"id":"track:9","stream_details":details})).unwrap();
        let info = api(&req, json!([track])).unwrap();
        let choices = json!([{"preview":false,"codec":"mp3","bitrateInKbps":192,"downloadInfoUrl":"https://storage.mds.yandex.net/a"},
            {"preview":false,"codec":"mp3","bitrateInKbps":320,"downloadInfoUrl":"https://storage.mds.yandex.net/b"},
            {"preview":true,"codec":"mp3","bitrateInKbps":512,"downloadInfoUrl":"https://storage.mds.yandex.net/c"}]);
        let loc = api(&info, choices).unwrap();
        assert_eq!(loc["$call"]["params"]["path"], "/b");
        let xml = "<download-info><host>mds.storage.yandex.net</host><path>/a/b.mp3</path><ts>123abcde123abcde</ts><s>test</s></download-info>";
        let out = continuation(&loc, json!({"text":xml}), Value::Null).unwrap();
        for key in ["artwork", "album_id", "artist_id", "bitrate_kbps"] {
            assert_eq!(out["stream"].get(key).is_some(), details);
        }
        if details {
            assert_eq!(out["stream"]["bitrate_kbps"], 320);
        }
    }
}

#[test]
fn wave_bounds_history_when_the_player_prefetches_without_events() {
    let mut track = song(9);
    track["albums"][0]["coverUri"] = json!("avatars.yandex.net/get-music-content/9/art/%%");
    let request = |cursor: &str| {
        let params = json!({"cursor":cursor,"stream_details":true});
        handle(Request {
            method: "interface.call".into(),
            params: json!({"interface":"honeyamp.radio","method":"next","params":params}),
        })
        .unwrap()
    };
    let start = WaveCache::default().drive(request("start:wave")).unwrap();
    let mut save =
        api(&start, json!({"radioSessionId":"test","batchId":"first","sequence":[{"track":track}]})).unwrap();
    for index in 1..=12 {
        let reply = continuation(&save, json!({"revision":index}), Value::Null).unwrap();
        let stream = &reply["items"][0]["stream"];
        assert_eq!(stream["artist_id"], "artist:4");
        assert_eq!(stream["album_id"], "album:7");
        assert!(stream["artwork"].is_string());
        let next = request(reply["next_cursor"].as_str().unwrap());
        let cache = json!({"value":save["$call"]["params"]["value"],"revision":index});
        let fetch = continuation(&next, cache.clone(), Value::Null).unwrap();
        let batch = json!({"batchId":format!("batch{index}"),"sequence":vec![json!({"track":track});5]});
        let reload = api(&fetch, batch).unwrap();
        save = continuation(&reload, cache, Value::Null).unwrap();
        assert!(array(&save["$call"]["params"]["value"]["history"]).len() <= 24);
    }
}

#[test]
fn guest_and_expired_collection_requests_use_the_host_sign_in_prompt() {
    let req = call("browse", json!({"tab":"home"})).unwrap();
    let guest = json!({"account":{"serviceAvailable":true}});
    assert_eq!(api(&req, guest).unwrap_err(), "Sign in to this music service.");
    for req in [req, detail("personal:42:1", 0).unwrap()] {
        assert_eq!(continuation(&req, json!({"status":401}), Value::Null).unwrap_err(), SIGN_IN);
        assert_ne!(continuation(&req, json!({"status":403}), Value::Null).unwrap_err(), SIGN_IN);
    }
}

#[test]
fn discovery_capabilities_are_negotiated() {
    for supported in [false, true] {
        let req = call(
            "describe",
            json!({"links":true,"roles":supported,"collection_query":supported,"release_separator":supported,
                "playlist_add_for_recent":supported}),
        )
        .unwrap();
        let desc = continuation(&req, json!({}), Value::Null).unwrap();
        assert_eq!(desc["playlist_add_for_recent"].as_bool(), supported.then_some(true));
        assert_eq!(desc["release_separator"].as_str(), supported.then_some(":"));
        assert_eq!(desc["collection_query"].as_str(), supported.then_some("collection:"));
        assert_eq!(desc["roles"]["favorites"].as_str(), supported.then_some("library-tracks"));
        assert_eq!(desc["saved_playlists_link"].as_str(), supported.then_some("tab:library-playlists"));
    }
}

#[test]
fn mixed_search_features_exact_artist_once_and_opens_typed_pages() {
    let req = call("search", json!({"locale":"ru","links":true,"categories":true,"query":"rain: &"})).unwrap();
    assert_eq!(req["$call"]["params"]["path"], "/search?type=all&text=rain%3A%20%26&page=0&page-size=24");
    let page = api(
        &req,
        json!({
            "best":{"type":"artist"},
            "artists":{"results":[{"name":"Rain: &","id":4},{"name":"More","id":5}]},
            "tracks":{"results":[song(9)]},
            "albums":{"results":[{"id":7,"title":"Sky"}]},
            "playlists":{"results":[{"uid":42,"kind":6,"title":"Cloud"}]}
        }),
    )
    .unwrap();
    assert!(page.get("categories").is_none());
    assert_eq!(page["items"][0]["id"], "artist:4");
    assert_eq!(page["items"][3]["id"], "artist:5");
    assert_eq!(page["sections"][0]["layout"], "rows");
    assert_eq!(page["sections"][3]["layout"], "grid");
    assert_eq!(page["sections"][4]["start"], 4);
    assert_eq!(page["links"][0]["title"], "Треки");
    let all = call("detail", json!({"id":page["links"][0]["id"],"cursor":"1"})).unwrap();
    assert_eq!(all["$call"]["params"]["path"], "/search?type=track&text=rain%3A%20%26&page=1&page-size=24");
    let empty = api(&req, json!({})).unwrap();
    assert_eq!(empty["items"], json!([]));
    assert_eq!(empty["sections"], json!([]));
}

#[test]
fn split_collection_stops_before_tracks_even_when_the_last_shelf_is_empty() {
    let req =
        call("describe", json!({"links":true,"roles":true,"collection_query":true,"collection_tracks":true})).unwrap();
    let desc = continuation(&req, json!({}), Value::Null).unwrap();
    assert_eq!(desc["roles"]["collection_tracks"], "library-tracks");
    assert_eq!(desc["collection_query"], "collection:shelves");
    let req = call("search", json!({"links":true,"query":desc["collection_query"],"cursor":"3"})).unwrap();
    let likes = api(&req, json!({"account":{"uid":42}})).unwrap();
    let page = api(&likes, json!([])).unwrap();
    assert_eq!(page["items"], json!([]));
    assert!(page["next_cursor"].is_null());
    assert!(page["$call"].is_null());
}

#[test]
fn collection_skips_empty_shelves_and_pages_tracks_in_order() {
    let req = call("search", json!({"query":"collection:","links":true,"locale":"en","cursor":"3"})).unwrap();
    let account = json!({"account":{"uid":42}});
    let likes = api(&req, account.clone()).unwrap();
    let next = api(&likes, json!([])).unwrap();
    let ids = api(&next, account.clone()).unwrap();
    let tracks = (1..=61).map(|id| json!({"id":id})).collect::<Vec<_>>();
    let data = json!({"library":{"uid":42,"tracks":tracks}});
    let meta = api(&ids, data.clone()).unwrap();
    let first = api(&meta, json!((1..=60).rev().map(song).collect::<Vec<_>>())).unwrap();
    assert_eq!(first["items"][0]["id"], "track:1");
    assert_eq!(first["items"][59]["id"], "track:60");
    assert_eq!(first["sections"][0]["title"], "Tracks");
    let req = call("search", json!({"query":"collection:","links":true,"locale":"en","cursor":first["next_cursor"]}))
        .unwrap();
    let meta = api(&api(&req, account).unwrap(), data).unwrap();
    let last = api(&meta, json!([song(61)])).unwrap();
    assert_eq!(last["items"][0]["id"], "track:61");
    assert!(last["next_cursor"].is_null());
}

#[test]
fn profile_includes_requested_release_and_keeps_section_offsets() {
    let req = call("detail", json!({"id":"artist:4:album:8","subject":true,"links":true,"locale":"ru"})).unwrap();
    let release = api(
        &req,
        json!({"artist":{"id":4,"name":"Rain"},"albums":[{"id":7,"title":"Sea"}],
        "alsoAlbums":[{"id":9,"title":"Sky"}],"similarArtists":[{"id":5,"name":"Wind"}]}),
    )
    .unwrap();
    assert_eq!(release["$call"]["params"]["path"], "/albums/8");
    let page = api(&release, json!({"id":8,"title":"Ice","artists":[{"id":4}]})).unwrap();
    assert_eq!(page["subject"]["id"], "artist:4:album:8");
    assert_eq!(page["items"][0]["id"], "album:8");
    assert_eq!(page["sections"][1]["start"], 2);
    assert_eq!(page["sections"][2]["start"], 3);
    for i in 0..3 {
        assert_eq!(page["sections"][i]["title"], page["links"][i]["title"]);
    }
}

#[test]
fn live_version_follows_playlist_id_through_resolution() {
    let mut live = song(9);
    live["version"] = json!("acoustic live");
    let list = detail("playlist:42:1", 0).unwrap();
    let page = api(&list, json!({"tracks":[{"id":9,"track":live}],"pager":{"total":1}})).unwrap();
    let resolve = call("resolve", json!({"id":page["items"][0]["id"]})).unwrap();
    let download = api(&resolve, json!([song(8), live])).unwrap();
    assert_eq!(download["$call"]["params"]["path"], "/tracks/9/download-info");
    assert_eq!(download["$call"]["state"]["stream"]["title"], "Sky (acoustic live)");
    assert_eq!(page["items"][0]["title"], download["$call"]["state"]["stream"]["title"]);
}

#[test]
fn search_uses_best_type_without_promoting_a_partial_artist() {
    let req = call("search", json!({"locale":"en","links":true,"query":"rai"})).unwrap();
    let data = json!({"best":{"type":"album"},"tracks":{"results":[song(9)]},
        "artists":{"results":[{"name":"Rain","id":4}]},"albums":{"results":[{"title":"Sky","id":7}]}});
    let page = api(&req, data.clone()).unwrap();
    assert_eq!(page["items"][0]["id"], "album:7");
    assert_eq!(page["sections"][2]["title"], "Artists");
    assert_eq!(page["sections"][2]["layout"], "grid");
    let typed = call("search", json!({"locale":"en","links":true,"categories":true,"query":"album:rai"})).unwrap();
    let page = api(&typed, json!({"albums":{"total":1,"results":[{"title":"Sky","id":7}]}})).unwrap();
    assert!(page.get("categories").is_none());
    let long = call("search", json!({"locale":"en","links":true,"query":"я".repeat(256)})).unwrap();
    assert_eq!(api(&long, data).unwrap()["links"], json!([]));
}

#[test]
fn collection_returns_private_items_without_browse_navigation() {
    let req =
        call("search", json!({"query":"collection:","links":true,"locale":"ru","cursor":"2","item_actions":true}))
            .unwrap();
    let lists = api(&req, json!({"account":{"uid":42}})).unwrap();
    let page = api(&lists, json!([{"uid":42,"kind":8,"title":"Sky","visibility":"private"}])).unwrap();
    assert_eq!(page["items"][0]["id"], "personal:42:8");
    assert_eq!(page["items"][0]["actions"], json!([]));
    assert_eq!(page["sections"][0]["title"], "Мои плейлисты");
    assert!(page.get("links").is_none());
    assert_eq!(page["next_cursor"], "3");
}

#[test]
fn artist_keeps_likes_and_falls_back_when_release_is_unavailable() {
    let req = call(
        "detail",
        json!({"id":"artist:4:album:8","subject":true,"links":true,"locale":"en",
        "likes":true,"item_actions":true}),
    )
    .unwrap();
    let release = api(&req, json!({"artist":{"id":4,"name":"Rain"}})).unwrap();
    let absent = continuation(&release, json!({"status":404}), Value::Null).unwrap();
    let membership = api(&absent, json!({"account":{"uid":42}})).unwrap();
    let page = api(&membership, json!([{"artist":{"id":4}}])).unwrap();
    assert_eq!(page["subject"]["liked"], true);
    assert_eq!(page["items"], json!([]));
    assert_eq!(page["links"], json!([]));
    let present = api(&req, json!({"artist":{"id":4,"name":"Rain"},"alsoAlbums":[{"id":8,"title":"Snow"}]})).unwrap();
    assert_eq!(present["$call"]["state"]["op"], "likes");
    assert_eq!(present["$call"]["state"]["page"]["links"][0]["id"], "appearances:4");
}

#[test]
fn detailed_likes_resume_after_the_small_first_page() {
    let ids = (1..=85).map(|id| json!({"id":id})).collect::<Vec<_>>();
    let mut cursor = Value::Null;
    for (first, last) in [(1, 24), (25, 84), (85, 85)] {
        let req = call("browse", json!({"tab":"library-tracks","queue_metadata":true,"cursor":cursor})).unwrap();
        let likes = api(&req, json!({"account":{"uid":42}})).unwrap();
        let tracks = api(&likes, json!({"library":{"uid":42,"tracks":ids}})).unwrap();
        let page = api(&tracks, json!((first..=last).map(song).collect::<Vec<_>>())).unwrap();
        let rows = array(&page["items"]);
        assert_eq!(rows.len(), (last - first + 1) as usize);
        for (row, id) in rows.iter().zip(first..=last) {
            assert_eq!(row["id"], format!("track:{id}"));
        }
        cursor = page["next_cursor"].clone();
    }
    assert!(cursor.is_null());
}

#[test]
fn liked_tracks_carry_queue_metadata_for_capable_players() {
    let request = call("browse", json!({"tab":"library-tracks","queue_metadata":true})).unwrap();
    let likes = api(&request, json!({"account":{"uid":42}})).unwrap();
    let ids = (1..=61).map(|id| json!({"id":id})).collect::<Vec<_>>();
    let tracks = api(&likes, json!({"library":{"uid":42,"tracks":ids}})).unwrap();
    let page = api(&tracks, json!((1..=24).map(song).collect::<Vec<_>>())).unwrap();
    assert_eq!(array(&page["items"]).len(), 24);
    assert_eq!(page["items"][23]["queue_metadata"]["album"], "Sea");
    assert!(page["items"][0]["queue_metadata"].get("url").is_none());
    assert!(page["next_cursor"].is_string());
}

#[test]
fn cache_only_collection_reads_when_supported() {
    let request = call("browse", json!({"tab":"library-tracks","cache_reads":true})).unwrap();
    assert_eq!(request["$call"]["params"]["cache_read"], true);
    assert!(request["$call"]["params"]["cache_disk"].is_null());
    let likes = api(&request, json!({"account":{"uid":42}})).unwrap();
    assert_eq!(likes["$call"]["params"]["cache_read"], true);
    assert_eq!(likes["$call"]["params"]["cache_disk"], true);
    let tracks = api(&likes, json!({"library":{"uid":42,"tracks":[{"id":9}]}})).unwrap();
    assert_eq!(tracks["$call"]["params"]["cache_read"], true);
    assert_eq!(tracks["$call"]["params"]["cache_disk"], true);
    let resolve = call("resolve", json!({"id":"track:9","cache_reads":true})).unwrap();
    assert!(resolve["$call"]["params"]["cache_read"].is_null());
    assert!(resolve["$call"]["params"]["cache_disk"].is_null());
    let legacy = call("browse", json!({"tab":"library-tracks"})).unwrap();
    assert!(legacy["$call"]["params"]["cache_read"].is_null());
}

#[test]
fn modern_home_uses_full_shelves_and_localized_history_slot() {
    let request =
        call("browse", json!({"tab":"home","locale":"ru","explicit":true,"links":true,"liked_sections":true})).unwrap();
    let albums = api(&request, json!({"account":{"uid":42}})).unwrap();
    let releases = (1..=21)
        .map(|id| json!({"album":{"id":id,"title":"Sky","year":2024,"trackCount":10,"artists":[{"name":"Sun"}]}}))
        .collect::<Vec<_>>();
    let artists = api(&albums, json!(releases)).unwrap();
    let own =
        api(&artists, json!([{"artist":{"id":1,"name":"Sun","genres":["numetal","rusrap","new_sound"]}}])).unwrap();
    let tracks = api(&own, json!([{"uid":42,"kind":9,"title":"Mix"}])).unwrap();
    let meta = api(&tracks, json!({"library":{"uid":42,"tracks":[{"id":9}]}})).unwrap();
    let page = api(&meta, json!([song(9)])).unwrap();
    assert_eq!(page["recent_title"], "Недавно прослушано");
    assert_eq!(page["prefetch_albums"], true);
    assert_eq!(page["sections"][0]["start"], 0);
    assert_eq!(page["sections"][1]["start"], 1);
    assert_eq!(page["items"][0]["kind"], "station");
    assert_eq!(page["sections"][2]["start"], 21);
    assert_eq!(page["sections"][2]["liked_collection"], true);
    assert_eq!(page["sections"][3]["title"], "Мои плейлисты");
    assert_eq!(page["sections"][4]["title"], "Недавно понравившиеся треки");
    assert_eq!(page["items"][1]["subtitle"], "Sun");
    assert_eq!(page["items"][21]["subtitle"], "Ню-метал · Русский рэп · New sound");
    assert_eq!(page["items"][23]["id"], "track:9");
    assert_eq!(page["links"][3]["id"], "tab:library-tracks");
    assert_eq!(genres::title("numetal", false), "Nu Metal");
}

#[test]
fn track_profile_keeps_the_subject_when_similar_tracks_fail() {
    let req = call(
        "detail",
        json!({"id":"track:9","locale":"ru","links":true,"subject":true,"item_actions":true,"explicit":true}),
    )
    .unwrap();
    let mut t = song(9);
    t["contentWarning"] = json!("explicit");
    t["coverUri"] = json!("avatars.yandex.net/get-music-content/42/song/%%");
    let similar = api(&req, json!([t])).unwrap();
    let partial = continuation(&similar, json!({"status":404}), Value::Null).unwrap();
    assert_eq!(partial["heading"]["title"], "Sky");
    assert!(partial["heading"]["artwork"].is_string());
    assert_eq!(partial["subject"]["explicit"], true);
    assert_eq!(partial["subject"]["actions"], json!(["like"]));
    assert_eq!(partial["items"][0]["id"], "artist:4");
    assert_eq!(partial["items"][1]["id"], "album:7");
    let page = api(&similar, json!({"similarTracks":[{"id":8,"title":"Sky","explicit":true}]})).unwrap();
    assert_eq!(page["sections"][2]["title"], "Похожие треки");
    assert_eq!(page["items"][2]["explicit"], true);
    let old = call("detail", json!({"id":"track:9","locale":"en","links":true,"subject":true})).unwrap();
    let legacy = api(&old, json!([t])).unwrap();
    assert!(legacy["items"][0].get("explicit").is_none());
}

#[test]
fn album_details_keep_release_year_and_track_count() {
    let req =
        call("detail", json!({"id":"album:7","locale":"ru","explicit":true,"subject":true,"links":true})).unwrap();
    let page = api(
        &req,
        json!({"title":"Sun","year":2024,"artists":[{"name":"Rain"}],"pager":{"total":24},"volumes":[[song(9)]]}),
    )
    .unwrap();
    assert_eq!(page["heading"]["subtitle"], "Rain · 2024 · 24 трека");
}

#[test]
fn download_tags_belong_to_the_selected_release() {
    let mut track = song(9);
    track["artists"] = json!([{"name":"Rain"},{"name":"Guest"}]);
    track["albums"] = json!([
        {"id":7,"title":"Sea","genre":"pop","artists":[{"name":"Rain"}],"year":1998,
         "trackPosition":{"volume":1,"index":1}},
        {"id":8,"title":"Lake","genre":"numetal","artists":[{"name":"Rain"},{},{"name":"Sun"}],"year":2024,
         "trackPosition":{"volume":2,"index":3}}
    ]);
    for enabled in [false, true] {
        let req = call(
            "resolve",
            json!({"id":"track:9:album:8","release_metadata":true,"download_metadata":enabled,"stream_details":true}),
        )
        .unwrap();
        let info = api(&req, json!([track])).unwrap();
        let stream = &info["$call"]["state"]["stream"];
        assert_eq!(stream["artist"], "Rain, Guest");
        assert_eq!(stream["album"], "Lake");
        assert_eq!(stream["year"], 2024);
        assert_eq!(stream["disc"], 2);
        assert_eq!(stream["number"], 3);
        assert_eq!(stream["album_artist"].as_str(), enabled.then_some("Rain, Sun"));
        assert_eq!(stream["genre"].as_str(), enabled.then_some("Nu Metal"));
    }
    track["albums"][1] = json!({"id":8,"title":"Lake","artists":[],"genre":" ","year":0,
        "trackPosition":{"volume":0,"index":65536}});
    let req =
        call("metadata", json!({"ids":["track:9:album:8"],"release_metadata":true,"download_metadata":true})).unwrap();
    let rows = api(&req, json!([track])).unwrap();
    assert_eq!(rows[0]["stream"]["album"], "Lake");
    for key in ["album_artist", "genre", "year", "number", "disc"] {
        assert!(rows[0]["stream"].get(key).is_none());
    }
}

#[test]
fn selected_release_survives_queue_and_playback() {
    let id = "track:53408:album:19235265";
    let mut nirvana = song(53408);
    nirvana["title"] = json!("Something In The Way");
    nirvana["coverUri"] = json!("avatars.yandex.net/get-music-content/42/old/%%");
    nirvana["albums"] = json!([{"id":19235265,"title":"Nevermind","version":"30th Anniversary Super Deluxe",
        "coverUri":"avatars.yandex.net/get-music-content/42/selected/%%","year":1991,"trackPosition":{"volume":1,"index":12}}]);
    let mut other = song(53408);
    other["albums"][0]["id"] = json!(294912);
    let mut metallica = song(21944);
    metallica["title"] = json!("Blackened");
    metallica["albums"] =
        json!([{"id":3935391,"title":"...And Justice For All","year":1988,"trackPosition":{"volume":1,"index":1}}]);
    let request = call(
        "metadata",
        json!({"stream_details":true,"release_metadata":true,
        "ids":[id,"track:21944:album:3935391","track:53408:album:294912"]}),
    )
    .unwrap();
    assert_eq!(request["$call"]["params"]["path"], "/tracks?track-ids=53408:19235265,21944:3935391,53408:294912");
    let rows = api(&request, json!([other, metallica, nirvana])).unwrap();
    let stream = &rows[0]["stream"];
    assert_eq!(stream["album"], "Nevermind (30th Anniversary Super Deluxe)");
    assert_eq!(stream["album_id"], "album:19235265");
    assert_eq!(stream["year"], 1991);
    assert_eq!(stream["disc"], 1);
    assert_eq!(stream["number"], 12);
    assert_eq!(stream["artwork"], "https://avatars.yandex.net/get-music-content/42/selected/300x300");
    assert_eq!(rows[1]["stream"]["number"], 1);
    assert_eq!(rows[1]["stream"]["year"], 1988);
    assert_eq!(rows[2]["stream"]["album_id"], "album:294912");
    let resolve = call("resolve", json!({"id":id,"release_metadata":true,"stream_details":true})).unwrap();
    assert_eq!(api(&resolve, json!([other])).unwrap(), json!({"unavailable":true}));
    let info = api(&resolve, json!([nirvana])).unwrap();
    assert_eq!(info["$call"]["state"]["stream"], *stream);
    let selection = json!({"id":id,"play":true});
    assert_eq!(library::actions(&selection), json!(["like"]));
    assert_eq!(library::like(&selection, true).unwrap()["$call"]["state"]["id"], "53408");
    assert!(call("resolve", json!({"id":"track:53408:album:1,2"})).is_err());
}

#[test]
fn track_profile_opens_the_album_and_keeps_artist_navigation() {
    for id in ["track:9", "track:9:album:7"] {
        let req = call(
            "detail",
            json!({"id":id,"release_metadata":true,"queue_metadata":true,
            "locale":"en","subject":true,"links":true,"explicit":true}),
        )
        .unwrap();
        let record = api(&req, json!([song(9)])).unwrap();
        assert_eq!(record["$call"]["state"]["arg"], "album:7");
        let related =
            api(&record, json!({"title":"Sea","year":2001,"volumes":[[song(8),song(9)]],"pager":{"total":2}})).unwrap();
        let page = api(&related, json!({"similarTracks":[song(10)]})).unwrap();
        assert_eq!(page["subject"]["id"], id);
        assert_eq!(page["subject"]["artist_id"], "artist:4");
        assert_eq!(page["sections"][0]["title"], "Sea");
        assert_eq!(page["links"][0]["id"], "album:7");
        assert_eq!(page["items"][0]["id"], "track:8:album:7");
        assert_eq!(page["items"][1]["id"], id);
        assert_eq!(page["items"][1]["queue_metadata"]["year"], 2001);
        assert_eq!(page["items"][1]["queue_metadata"]["number"], 3);
        assert_eq!(page["sections"][1]["title"], "Similar tracks");
        let partial = continuation(&record, json!({"status":404}), Value::Null).unwrap();
        let fallback = api(&partial, json!({"similarTracks":[]})).unwrap();
        assert_eq!(fallback["subject"]["id"], id);
        assert_eq!(fallback["links"][0]["id"], "album:7");
    }
}

#[test]
fn inline_album_finds_the_selected_track_on_a_later_page() {
    let req = call(
        "detail",
        json!({"id":"track:90","release_metadata":true,
        "locale":"en","subject":true,"links":true,"explicit":true}),
    )
    .unwrap();
    let record = api(&req, json!([song(90)])).unwrap();
    let tracks = (1..=75).map(song).collect::<Vec<_>>();
    let next = api(&record, json!({"volumes":[tracks],"pager":{"total":90}})).unwrap();
    assert_eq!(next["$call"]["params"]["path"], "/albums/7/with-tracks?page=1&page-size=75");
    let related = api(&next, json!({"volumes":[[song(90)]],"pager":{"total":90}})).unwrap();
    let page = api(&related, json!({"similarTracks":[]})).unwrap();
    assert_eq!(page["items"][0]["id"], "track:90");
}

#[test]
fn similar_artist_pages_keep_portraits_from_nested_covers() {
    let req = detail("artists:9262", 0).unwrap();
    let page = response(
        req,
        json!({"similarArtists":[{"id":17956,"name":"Kurt Cobain",
        "cover":{"uri":"avatars.yandex.net/get-music-content/34131/2b43ce21.p.17956/%%"}}]}),
    );
    assert_eq!(
        page["items"][0]["artwork"],
        "https://avatars.yandex.net/get-music-content/34131/2b43ce21.p.17956/300x300"
    );
}

#[test]
fn liked_queue_batches_do_not_request_membership_again() {
    let req = call(
        "metadata",
        json!({"ids":["track:9","track:10"],"stream_details":true,
        "known_liked":true,"item_actions":true}),
    )
    .unwrap();
    let rows = api(&req, json!([song(9)])).unwrap();
    assert_eq!(rows[0]["stream"]["liked"], true);
    assert_eq!(rows[0]["stream"]["actions"], json!(["unlike"]));
    assert!(rows[1].is_null());
}

#[test]
fn liked_queue_index_reuses_the_first_page_lookup() {
    let query =
        call("browse", json!({"tab":"library-tracks","queue_ids":true,"liked_collection":true,"locale":"en"})).unwrap();
    let likes = api(&query, json!({"account":{"uid":42}})).unwrap();
    let rows = (1..=125).map(|id| json!({"id":id})).collect::<Vec<_>>();
    let tracks = api(&likes, json!({"library":{"uid":42,"tracks":rows}})).unwrap();
    let first = api(&tracks, json!([song(1)])).unwrap();
    assert_eq!(array(&first["items"]).len(), 20);
    assert_eq!(first["queue_ids"][124], "track:125");
    assert_eq!(first["liked_collection"], true);
    assert!(first.get("playlist_add_for_queue_ids").is_none());
}

#[test]
fn liked_tracks_only_offer_add_for_indexed_ids_when_the_player_supports_it() {
    let mut params = json!({"tab":"library-tracks","likes":true,"item_actions":true,"queue_ids":true,
        "liked_collection":true,"playlist_edits":true});
    let open = |params: Value| {
        let query = call("browse", params).unwrap();
        let likes = api(&query, json!({"account":{"uid":42}})).unwrap();
        let rows = (1..=25).map(|id| json!({"id":id})).collect::<Vec<_>>();
        let tracks = api(&likes, json!({"library":{"uid":42,"tracks":rows}})).unwrap();
        api(&tracks, json!([song(1)])).unwrap()
    };
    assert!(open(params.clone()).get("playlist_add_for_queue_ids").is_none());
    params["playlist_add_for_queue_ids"] = json!(true);
    let first = open(params.clone());
    assert_eq!(first["queue_ids"][24], "track:25");
    assert_eq!(first["playlist_add_for_queue_ids"], true);
    params["playlist_edits"] = json!(false);
    assert!(open(params).get("playlist_add_for_queue_ids").is_none());
}

#[test]
fn liked_albums_use_server_pages_and_compact_membership() {
    let request = call("browse", json!({"tab":"library-albums","locale":"en","explicit":true,"cursor":"1"})).unwrap();
    let data = json!({"account":{"uid":42}});
    let albums = api(&request, data.clone()).unwrap();
    assert_eq!(albums["$call"]["params"]["path"], "/users/42/likes/albums?rich=true&page=1&page-size=20");
    let page = api(&albums, json!([{"album":{"id":21,"title":"Sky"}}])).unwrap();
    assert_eq!(page["items"][0]["id"], "album:21");
    assert!(page["next_cursor"].is_null());
    assert_eq!(page["prefetch_albums"], true);
    let account = honeyamp_yandex_music::Account::parse(&data).unwrap();
    let albums = honeyamp_yandex_music::Shelf::Albums;
    assert_eq!(account.request(albums)["params"]["path"], "/users/42/likes/albums");
    assert_eq!(account.page(albums, &json!([{"id":21}]), 0).unwrap().items, vec![Some("album:21".into())]);
}

#[derive(Default)]
struct WaveCache {
    rows: std::collections::BTreeMap<String, Value>,
    revision: u64,
}

impl WaveCache {
    fn step(&mut self, request: &Value) -> Reply {
        let call = &request["$call"];
        let params = &call["params"];
        assert_eq!(params["area"], "cache");
        let key = params["key"].as_str().unwrap();
        let row = self.rows.get(key).cloned().unwrap_or(json!({"value":null,"revision":0}));
        if call["method"] == "storage.get" {
            return continuation(request, row, Value::Null);
        }
        assert_eq!(call["method"], "storage.set");
        if params["if_revision"] != row["revision"] {
            return continuation(request, Value::Null, json!({"code":"stale_revision"}));
        }
        self.revision += 1;
        self.rows.insert(key.into(), json!({"value":params["value"],"revision":self.revision}));
        continuation(request, json!({"revision":self.revision}), Value::Null)
    }

    fn drive(&mut self, mut request: Value) -> Reply {
        for _ in 0..16 {
            if !matches!(request["$call"]["method"].as_str(), Some("storage.get" | "storage.set")) {
                return Ok(request);
            }
            request = self.step(&request)?;
        }
        panic!("Too many storage requests");
    }

    fn open(&mut self, cursor: &str) -> Value {
        self.drive(wave::next(&json!(cursor)).unwrap()).unwrap()
    }

    fn start(&mut self, track: &str, skip: bool) -> Value {
        self.drive(track_radio(json!({"track_id":track,"skip_seed":skip,"stream_details":true})).unwrap()).unwrap()
    }
}

fn track_radio(params: Value) -> Reply {
    handle(Request {
        method: "interface.call".into(),
        params: json!({"interface":"honeyamp.radio","method":"start","params":params}),
    })
}

fn wave_batch(session: &str, batch: &str, tracks: &[u64]) -> Value {
    let rows = tracks.iter().map(|&id| json!({"track":song(id)})).collect::<Vec<_>>();
    json!({"radioSessionId":session,"batchId":batch,"sequence":rows})
}

fn station_batch(track: u64, session: &str, batch: &str, tracks: &[u64]) -> Value {
    let mut result = wave_batch(session, batch, tracks);
    result["wave"] = json!({"stationId":format!("track:{track}")});
    result
}

#[test]
fn track_radio_rejects_a_general_missing_or_different_station() {
    let mut cache = WaveCache::default();
    let request = cache.start("track:9:album:42", false);
    let mut missing = wave_batch("test", "first", &[9]);
    assert!(api(&request, missing.clone()).is_err());
    missing["wave"] = json!({"stationId":"user:onyourwave"});
    assert!(api(&request, missing).is_err());
    assert!(api(&request, station_batch(10, "test", "first", &[9])).is_err());
    // The chosen track does not have to appear among the recommendations.
    assert!(api(&request, station_batch(9, "test", "first", &[10])).is_ok());
}

#[test]
fn track_radio_requires_explicit_host_support_and_a_valid_track() {
    for flags in [
        json!({}),
        json!({"track_radio":false}),
        json!({"track_radio":1}),
        json!({"locale":"ru","roles":true,"track_radio":true}),
    ] {
        let settings = call("describe", flags.clone()).unwrap();
        let desc = continuation(&settings, json!({"start":"library-albums"}), Value::Null).unwrap();
        assert_eq!(desc["tabs"][0]["id"], "library-albums");
        assert_eq!(desc.get("track_radio"), (flags["track_radio"] == true).then_some(&Value::Bool(true)));
    }
    for id in [
        "track:0",
        "track:01",
        "track:18446744073709551616",
        "track:7:album:0",
        "track:7:album:18446744073709551616",
        "track:7:album:4:album:5",
        "track:7/path",
        "track:7x",
        "album:7",
        "start:wave",
    ] {
        assert!(track_radio(json!({"track_id":id,"skip_seed":false})).is_err());
    }
    assert!(track_radio(json!({"track_id":12,"skip_seed":false})).is_err());
    assert!(track_radio(json!({"track_id":"track:12","skip_seed":"yes"})).is_err());
    let mut cache = WaveCache::default();
    for (id, seed) in [("track:18446744073709551615", "track:18446744073709551615"), ("track:8:album:7", "track:8")] {
        let request = cache.start(id, false);
        assert_eq!(request["$call"]["params"]["path"], "/rotor/session/new");
        assert_eq!(request["$call"]["params"]["body"]["seeds"], json!([seed]));
    }
    assert_eq!(cache.open("start:wave")["$call"]["params"]["body"]["seeds"], json!(["user:onyourwave"]));
}

#[test]
fn track_radio_keeps_the_requested_edition_only_when_rotor_lists_it() {
    let mut cache = WaveCache::default();
    let start = track_radio(json!({"track_id":"track:9:album:42","skip_seed":false,
        "stream_details":true,"item_actions":true,"cache_reads":true}))
    .unwrap();
    let request = cache.drive(start).unwrap();
    let mut first = station_batch(9, "test", "first", &[9, 9]);
    first["sequence"][0]["track"]["albums"] = json!([{"id":7,"title":"Sea"},{"id":42,"title":"Lake"}]);
    let status = cache.drive(api(&request, first).unwrap()).unwrap();
    assert_eq!(status["$call"]["params"]["cache_read"], true);
    let likes = api(&status, json!({"account":{"uid":17}})).unwrap();
    let page = api(&likes, json!({"library":{"uid":17,"tracks":[{"id":9}]}})).unwrap();
    assert_eq!(array(&page["items"]).len(), 1);
    let row = &page["items"][0];
    assert_eq!(row["id"], "track:9:album:42");
    assert_eq!(row["stream"]["album"], "Lake");
    assert_eq!(row["stream"]["album_id"], "album:42");
    assert_eq!(row["stream"]["liked"], true);
    assert!(row["stream"].get("url").is_none());
    let second = cache.open(page["next_cursor"].as_str().unwrap());
    assert_eq!(second["items"][0]["id"], "track:9");
    assert_eq!(second["items"][0]["stream"]["album"], "Sea");
    for (track, expected) in [(9, "track:9"), (10, "track:10")] {
        let request = cache.start("track:9:album:42", false);
        let mut batch = station_batch(9, "another", "first", &[track]);
        batch["terminated"] = json!(true);
        let page = cache.drive(api(&request, batch).unwrap()).unwrap();
        assert_eq!(page["items"][0]["id"], expected);
        assert!(page["next_cursor"].is_null());
    }
}

#[test]
fn track_radio_skips_the_playing_seed_until_the_first_other_playable_track() {
    let mut cache = WaveCache::default();
    let request = cache.start("track:9:album:42", true);
    let initial = api(&request, station_batch(9, "test", "one", &[9, 9])).unwrap();
    assert_eq!(initial["$call"]["params"]["path"], "/rotor/session/test/tracks");
    assert_eq!(initial["$call"]["params"]["body"]["feedbacks"], json!([]));
    let mut batch = wave_batch("test", "two", &[9, 10, 9, 11, 9]);
    batch["sequence"][1]["track"]["durationMs"] = json!(0);
    batch["sequence"][2]["track"]["albums"][0]["id"] = json!(42);
    let store = api(&initial, batch).unwrap();
    assert_eq!(array(&store["$call"]["params"]["value"]["history"]).len(), 2);
    let page = cache.drive(store).unwrap();
    assert_eq!(array(&page["items"]).len(), 1);
    assert_eq!(page["items"][0]["id"], "track:11");
    let next = cache.open(page["next_cursor"].as_str().unwrap());
    assert_eq!(next["items"][0]["id"], "track:9");
    let fetch = cache.open(next["next_cursor"].as_str().unwrap());
    assert_eq!(fetch["$call"]["params"]["path"], "/rotor/session/test/tracks");
    let refill = cache.drive(api(&fetch, wave_batch("test", "three", &[9, 12])).unwrap()).unwrap();
    assert_eq!(array(&refill["items"]).len(), 2);
    assert_eq!(refill["items"][0]["id"], "track:9");
}

#[test]
fn failed_track_radio_never_replaces_the_previous_wave_or_opens_a_general_station() {
    let mut cache = WaveCache::default();
    let home = cache.open("start:wave");
    let page = cache.drive(api(&home, wave_batch("home", "first", &[1])).unwrap()).unwrap();
    let request = cache.start("track:2", true);
    for status in [401, 403, 429, 503] {
        assert!(continuation(&request, json!({"status":status}), Value::Null).is_err());
    }
    assert!(continuation(&request, Value::Null, json!({"code":"host_error"})).is_err());
    assert!(api(&request, json!({"unknownSession":true})).is_err());
    let mut empty = station_batch(2, "empty", "last", &[2]);
    empty["terminated"] = json!(true);
    assert!(api(&request, empty).is_err());
    let follow = api(&request, station_batch(2, "empty", "one", &[])).unwrap();
    assert_eq!(follow["$call"]["params"]["path"], "/rotor/session/empty/tracks");
    assert!(api(&follow, wave_batch("empty", "two", &[])).is_err());
    assert!(api(&follow, wave_batch("other", "two", &[3])).is_err());
    let refill = cache.open(page["next_cursor"].as_str().unwrap());
    assert_eq!(refill["$call"]["params"]["path"], "/rotor/session/home/tracks");
}

#[test]
fn late_open_initial_and_refill_cannot_replace_a_newer_station_in_a_reused_slot() {
    let mut cache = WaveCache::default();
    let open = cache.start("track:1", false);
    let initial = api(&cache.start("track:2", true), station_batch(2, "two", "first", &[2])).unwrap();
    let home = cache.open("start:wave");
    let page = cache.drive(api(&home, wave_batch("home", "first", &[3])).unwrap()).unwrap();
    let refill = cache.open(page["next_cursor"].as_str().unwrap());
    let reload = api(&refill, wave_batch("home", "second", &[4])).unwrap();
    let save = cache.step(&reload).unwrap();
    let mut latest = Value::Null;
    for id in 4..=7 {
        let request = cache.start(&format!("track:{id}"), false);
        latest = cache.drive(api(&request, station_batch(id, &format!("s{id}"), "first", &[id])).unwrap()).unwrap();
    }
    assert_eq!(cache.rows.len(), 5);
    assert!(cache.drive(api(&open, station_batch(1, "one", "first", &[1])).unwrap()).is_err());
    assert!(cache.drive(api(&initial, wave_batch("two", "second", &[8])).unwrap()).is_err());
    assert!(cache.drive(reload).is_err());
    assert!(cache.drive(save).is_err());
    let next = cache.open(latest["next_cursor"].as_str().unwrap());
    assert_eq!(next["$call"]["params"]["path"], "/rotor/session/s7/tracks");
}

#[test]
fn concurrent_stations_keep_independent_feedback_for_the_same_track() {
    let mut cache = WaveCache::default();
    let begin = track_radio(json!({"track_id":"track:9:album:7","skip_seed":false})).unwrap();
    let reserve = cache.step(&begin).unwrap();
    let other = cache.start("track:8", false);
    let first = cache.drive(reserve).unwrap();
    assert_eq!(first["$call"]["params"]["body"]["seeds"], json!(["track:9"]));
    let b = cache.drive(api(&other, station_batch(8, "b", "two", &[9])).unwrap()).unwrap();
    let a = cache.drive(api(&first, station_batch(9, "a", "one", &[9])).unwrap()).unwrap();
    let event = |page: &Value, kind: &str| {
        let row = &page["items"][0];
        wave::event(&json!({"event_context":row["event_context"],"id":row["id"],"entry":1,
            "kind":kind,"at_ms":1000,"play_id":2,"played_ms":1234}))
        .unwrap()
    };
    assert!(cache.drive(event(&a, "finished")).unwrap().is_null());
    for (page, session, batch) in [(&a, "a", "one"), (&b, "b", "two")] {
        let radio = cache.drive(event(page, "started")).unwrap();
        assert_eq!(radio["$call"]["params"]["path"], format!("/rotor/session/{session}/feedback"));
        assert_eq!(radio["$call"]["params"]["body"]["event"]["type"], "radioStarted");
        let track = continuation(&radio, json!({"status":200}), Value::Null).unwrap();
        assert_eq!(track["$call"]["params"]["body"]["event"]["trackId"], "9");
        assert_eq!(track["$call"]["params"]["body"]["batchId"], batch);
        assert!(cache.drive(event(page, "started")).unwrap().is_null());
    }
    for (page, kind, expected) in [(&a, "skipped", "skip"), (&b, "finished", "trackFinished")] {
        let end = cache.drive(event(page, kind)).unwrap();
        assert_eq!(end["$call"]["params"]["body"]["event"]["type"], expected);
        assert!(cache.drive(event(page, kind)).unwrap().is_null());
    }
}

#[test]
fn legacy_wave_cursor_and_feedback_still_use_the_original_cache_key() {
    let mut cache = WaveCache::default();
    let request = cache.open("start:wave");
    let mut save = api(&request, wave_batch("legacy", "first", &[1])).unwrap();
    let mut station = save["$call"]["params"]["value"].take();
    let digest = format!("{:x}", md5::compute("legacy"));
    let context = format!("ym_{digest}_0_0");
    station["generation"] = json!(digest);
    station["history"][0][0] = json!(context);
    cache.rows.insert("wave".into(), json!({"value":station,"revision":1}));
    let event = wave::event(&json!({"event_context":context,"id":"track:1","entry":1,
        "kind":"started","at_ms":1000,"play_id":2,"played_ms":1234}))
    .unwrap();
    assert_eq!(cache.drive(event).unwrap()["$call"]["params"]["path"], "/rotor/session/legacy/feedback");
    assert_eq!(cache.open(&format!("wave_{digest}_1"))["$call"]["params"]["path"], "/rotor/session/legacy/tracks");
}
