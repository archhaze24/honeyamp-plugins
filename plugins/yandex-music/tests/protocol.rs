use honeyamp_yandex_music::rotor::{Session, start};
use honeyamp_yandex_music::{Account, Error, Shelf, account_status, raw_candidate, response};
use serde_json::{Value, json};

#[test]
fn anonymous_status_is_not_a_login() {
    assert_eq!(account_status(), json!({"method":"account.request","params":{"path":"/account/status"}}));
    let body = json!({"result":{"account":{"serviceAvailable":true},"permissions":{"values":[]}}});
    let guest = response(&json!({"status":200,"text":body.to_string()})).unwrap();
    assert!(matches!(Account::parse(&guest), Err(Error::Guest)));
    for (status, error) in
        [(401, Error::SignIn), (403, Error::Denied), (429, Error::RateLimited), (410, Error::Expired)]
    {
        assert_eq!(response(&json!({"status":status,"text":"private"})), Err(error));
    }
}

#[test]
fn identity_is_independent_of_subscription_and_region() {
    let status = json!({"account":{"uid":42,"serviceAvailable":false},"plus":{"hasPlus":true}});
    let reply = json!({"status":200,"text":json!({"result":status}).to_string()});
    let account = Account::parse(&response(&reply).unwrap()).unwrap();
    assert_eq!(account.service_available, Some(false));
    assert_eq!(account.plus, Some(true));
    let minimal = Account::parse(&json!({"account":{"uid":"42"}})).unwrap();
    assert_eq!(minimal.service_available, None);
    assert_eq!(minimal.plus, None);
    let conflict = json!({"error":{"name":"denied"},"result":status});
    assert_eq!(response(&json!({"status":200,"text":conflict.to_string()})), Err(Error::Invalid));
    for account in [json!({}), json!(null), json!({"uid":0}), json!({"uid":"42/likes","serviceAvailable":true})] {
        assert!(matches!(Account::parse(&json!({"account":account})), Err(Error::Invalid)));
    }
}

#[test]
fn collection_preserves_duplicates_missing_tracks_and_ownership() {
    let account = Account::parse(&json!({"account":{"uid":"42"},"plus":{"hasPlus":false}})).unwrap();
    assert_eq!(account.plus, Some(false));
    assert_eq!(account.request(Shelf::Tracks)["params"]["path"], "/users/42/likes/tracks");
    let mut tracks = vec![json!({"id":"7"}); 21];
    tracks[1] = Value::Null;
    let mut result = json!({"library":{"uid":42,"tracks":tracks}});
    let page = account.page(Shelf::Tracks, &result, 0).unwrap();
    assert_eq!(page.items.len(), 20);
    assert_eq!(page.items[0].as_deref(), Some("track:7"));
    assert_eq!(page.items[1], None);
    assert_eq!(page.items[2], page.items[0]);
    let end = account.page(Shelf::Tracks, &result, page.next.unwrap()).unwrap();
    assert_eq!(end.items.len(), 1);
    assert_eq!(end.next, None);
    result["library"]["uid"] = json!(43);
    assert!(matches!(account.page(Shelf::Tracks, &result, 0), Err(Error::Denied)));
    for (shelf, item, expected) in [
        (Shelf::Artists, json!({"artist":{"id":1}}), Some("artist:1")),
        (Shelf::Albums, json!({"album":{"id":2}}), Some("album:2")),
        (Shelf::Playlists, json!({"playlist":{"uid":9,"kind":3}}), Some("playlist:9:3")),
        (Shelf::Owned, json!({"uid":42,"kind":4}), Some("playlist:42:4")),
        (Shelf::Owned, json!({"uid":99,"kind":4}), None),
    ] {
        assert_eq!(account.page(shelf, &json!([item]), 0).unwrap().items[0].as_deref(), expected);
    }
}

#[test]
fn only_explicit_non_preview_raw_candidates_on_the_approved_host() {
    let info = json!({"transport":"raw","preview":false,"codec":"flac-mp4","url":"https://audio.example/1"});
    let candidate = json!({"downloadInfo":info});
    let raw = raw_candidate(&candidate, "audio.example").unwrap();
    assert_eq!(raw.extension, "m4a");
    assert_eq!(raw.url, "https://audio.example/1");
    for (field, value) in [
        ("transport", json!("encrypted")),
        ("key", json!(true)),
        ("preview", json!(true)),
        ("preview", Value::Null),
        ("codec", json!("unknown")),
        ("url", json!("https://audio.example.other/1")),
        ("url", json!("http://audio.example/1")),
    ] {
        let mut bad = candidate.clone();
        bad["downloadInfo"][field] = value;
        assert!(raw_candidate(&bad, "audio.example").is_err());
    }
}

fn batch(n: u64) -> Value {
    let song = json!({"type":"track","track":{"id":n,"albums":[{"id":7}],"available":true}});
    json!({"batchId":format!("b{n}"),"sequence":[song,{"type":"ad"},{"track":{"id":99,"available":false}},song]})
}

#[test]
fn rotor_tracks_occurrences_across_three_refills() {
    assert_eq!(start(None)["params"]["body"]["seeds"], json!(["user:onyourwave"]));
    assert_eq!(start(Some(4))["params"]["body"]["seeds"], json!(["track:4"]));
    let mut first = batch(1);
    first["radioSessionId"] = json!("s-1");
    first["wave"] = json!({"idForFrom":"source"});
    let (mut wave, mut items) = Session::open(&first).unwrap();
    assert_eq!(items.len(), 2);
    for n in 2..=4 {
        let req = wave.next_request().unwrap();
        assert_eq!(req["params"]["path"], "/rotor/session/s-1/tracks");
        let body = batch(n);
        items.extend(wave.accept(&body).unwrap());
        assert!(wave.accept(&body).is_err());
    }
    assert_eq!(wave.next_request().unwrap()["params"]["body"]["queue"], json!(["2:7", "3:7", "3:7", "4:7", "4:7"]));
    let now = "2024-02-29T00:00:00.123Z";
    let started = wave.playback(&mut items[0], &event("started", 0, 0)).unwrap();
    assert_eq!(started.len(), 2);
    assert_eq!(started[0]["params"]["body"]["event"]["type"], "radioStarted");
    assert_eq!(started[1]["params"]["body"]["event"]["type"], "trackStarted");
    assert!(wave.playback(&mut items[0], &event("started", 0, 0)).is_err());
    let skip = wave.playback(&mut items[0], &event("skipped", 0, 1250)).unwrap();
    assert_eq!(skip[0]["params"]["path"], "/rotor/session/s-1/feedback");
    assert_eq!(
        skip[0]["params"]["body"],
        json!({"batchId":"b1","event":{
            "type":"skip","trackId":"1","totalPlayedSeconds":1.25,"from":"source","timestamp":now
        }})
    );
    assert!(wave.playback(&mut items[0], &event("finished", 0, 5000)).is_err());
    assert_eq!(wave.playback(&mut items[1], &event("started", 1, 0)).unwrap().len(), 1);
    let finish = wave.playback(&mut items[1], &event("finished", 1, 30000)).unwrap();
    assert_eq!(finish[0]["params"]["body"]["event"]["type"], "trackFinished");
}

#[test]
fn empty_stale_expired_and_terminal_batches() {
    let mut first = json!({"radioSessionId":"../","batchId":"b0","sequence":[]});
    assert!(Session::open(&first).is_err());
    first["radioSessionId"] = json!("session");
    let (mut wave, items) = Session::open(&first).unwrap();
    assert!(items.is_empty());
    assert!(wave.next_request().is_ok());
    let mut stale = batch(1);
    stale["radioSessionId"] = json!("other");
    assert!(wave.accept(&stale).is_err());
    let mut last = batch(1);
    last["terminated"] = json!(true);
    assert_eq!(wave.accept(&last).unwrap().len(), 2);
    assert!(wave.next_request().is_err());
    let (mut expired, _) = Session::open(&first).unwrap();
    let mut entries = expired.accept(&batch(1)).unwrap();
    assert!(expired.accept(&json!({"radioSessionId":"other","unknownSession":true})).is_err());
    assert!(expired.next_request().is_ok());
    assert!(matches!(expired.accept(&json!({"unknownSession":true})), Err(Error::Expired)));
    assert!(expired.next_request().is_err());
    assert!(expired.playback(&mut entries[0], &event("started", 0, 0)).is_err());
}

fn event(kind: &str, entry: u64, played: u64) -> Value {
    json!({"id":"track:1","kind":kind,"entry":entry,"play_id":entry+1,"played_ms":played,
        "position_ms":120000,"at_ms":1709164800123_u64})
}

#[test]
fn seek_pause_failure_and_stale_play_do_not_send_feedback() {
    let mut first = batch(1);
    first["radioSessionId"] = json!("s");
    let (mut wave, mut items) = Session::open(&first).unwrap();
    let item = &mut items[0];
    assert!(wave.playback(item, &event("skipped", 0, 0)).is_err());
    wave.playback(item, &event("started", 0, 0)).unwrap();
    let mut late = event("finished", 0, 900);
    late["play_id"] = json!(99);
    assert!(wave.playback(item, &late).is_err());
    for kind in ["paused", "resumed", "seeked", "failed"] {
        assert!(wave.playback(item, &event(kind, 0, 1200)).unwrap().is_empty());
    }
    assert!(wave.playback(item, &event("skipped", 0, 1200)).is_err());
}
