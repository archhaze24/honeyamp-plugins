use super::*;
use service::{Player, Session};
use std::{cell::RefCell, rc::Rc};

#[cfg(unix)]
#[test]
fn pipe_delivers_one_json_message_per_line_and_detects_exit() {
    use std::{
        process::Command,
        thread,
        time::{Duration, Instant},
    };
    fn wait(pipe: &mut transport::Pipe) -> Reply {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Some(reply) = pipe.receive()? {
                return Ok(reply);
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("pipe did not answer")
    }
    let mut pipe = transport::Pipe::spawn(&mut Command::new("cat")).unwrap();
    for msg in [json!({"command":"load","ids":["2","1"]}), snapshot("2", false), json!({"command":"stop"})] {
        pipe.send(msg.clone()).unwrap();
        assert_eq!(wait(&mut pipe).unwrap(), msg);
    }
    let mut closed = transport::Pipe::spawn(&mut Command::new("true")).unwrap();
    assert!(wait(&mut closed).is_err());
}
#[derive(Clone, Default)]
struct Double {
    commands: Rc<RefCell<Vec<Value>>>,
    reply: Rc<RefCell<Option<Value>>>,
    closed: Rc<RefCell<bool>>,
}

impl Double {
    fn respond(&self, value: Value) {
        *self.reply.borrow_mut() = Some(value);
    }
    fn last(&self) -> Value {
        self.commands.borrow().last().unwrap().clone()
    }
}

impl Player for Double {
    fn send(&mut self, command: Value) -> Result<(), String> {
        self.commands.borrow_mut().push(command);
        Ok(())
    }
    fn receive(&mut self) -> Result<Option<Value>, String> {
        Ok(self.reply.borrow_mut().take())
    }
}

impl Drop for Double {
    fn drop(&mut self) {
        *self.closed.borrow_mut() = true;
    }
}

fn snapshot(id: &str, playing: bool) -> Value {
    json!({"id":id,"playing":playing,"position_ms":1200,"duration_ms":90000,
        "title":"Test\nSong","artist":"Example","album":"Demo"})
}

fn call(
    session: &mut Option<Session<Double>>,
    method: &str,
    params: Value,
    launch: impl FnOnce() -> Result<Double, String>,
) -> Reply {
    handle(Request { method: method.into(), params }, session, launch)
}

fn never() -> Result<Double, String> {
    panic!("unexpected MusicKit launch")
}

fn tick(session: &mut Option<Session<Double>>, control: Value) -> Reply {
    let context = json!({"network_allowed":true,"external_control":control});
    call(session, "action.tick", json!({"action":"session","context":context}), never)
}

fn start(session: &mut Option<Session<Double>>, player: &Double) {
    let params = json!({"action":"session","context":{"network_allowed":true}});
    let pending = call(session, "action.run", params, || Ok(player.clone())).unwrap();
    assert!(pending.get("external").is_none());
    assert_eq!(player.last(), json!({"command":"prepare"}));
}

fn acquire(session: &mut Option<Session<Double>>, player: &Double) {
    start(session, player);
    player.respond(json!({"idle":true}));
    let ready = tick(session, Value::Null).unwrap();
    assert_eq!(ready["external"], json!({"title":"Apple Music for Mac","playing":false}));
    assert_eq!(player.commands.borrow().len(), 1);
    tick(session, json!({"command":"acquired"})).unwrap();
    assert_eq!(player.last()["command"], "acquired");
    player.respond(json!({"idle":true}));
}

fn select(session: &mut Option<Session<Double>>, id: &str) -> Reply {
    tick(session, json!({"command":"play_item","kind":"track","id":id}))
}

fn resume(session: &mut Option<Session<Double>>, call_result: &Value, result: Value) -> Reply {
    call(session, "resume", json!({"state":call_result["$call"]["state"],"result":result}), never)
}

#[test]
fn play_reads_the_saved_queue_only_on_demand_and_routes_controls() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    let read = tick(&mut session, json!({"command":"play"})).unwrap();
    assert_eq!(read["$call"]["method"], "storage.get");
    let rows = json!([{"id":"gb:song:2","kind":"track"},{"id":"us:song:1","kind":"track"}]);
    resume(&mut session, &read, json!({"value":rows})).unwrap();
    assert_eq!(player.last()["command"], "acquired");
    tick(&mut session, Value::Null).unwrap();
    assert_eq!(player.last(), json!({"command":"load","ids":["2","1"]}));
    player.respond(snapshot("2", false));
    let ready = tick(&mut session, Value::Null).unwrap();
    assert_eq!(ready["external"]["title"], "TestSong");
    assert_eq!(ready["external"]["playing"], false);
    assert_eq!(player.last()["command"], "play");
    for (command, id, key, playing) in
        [("next", "2", "gb:song:2", true), ("pause", "1", "us:song:1", true), ("previous", "1", "us:song:1", false)]
    {
        player.respond(snapshot(id, playing));
        let v = tick(&mut session, json!({"command":command})).unwrap();
        assert_eq!(v["external"]["id"], key);
        assert_eq!(v["external"]["playing"], playing);
        assert_eq!(player.last()["command"], command);
    }
    player.respond(snapshot("2", false));
    tick(&mut session, json!({"command":"seek","position_ms":123456})).unwrap();
    assert_eq!(player.last(), json!({"command":"seek","position_ms":90000}));
    player.respond(snapshot("2", false));
    tick(&mut session, Value::Null).unwrap();
    assert_eq!(player.last()["command"], "status");
    assert_eq!(tick(&mut session, json!({"command":"stop"})).unwrap(), json!({}));
    assert!(*player.closed.borrow());
    assert!(session.is_none());
}

#[test]
fn selection_works_without_a_saved_queue_and_reports_the_exact_catalog_id() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    let control = json!({"command":"play_item","kind":"track","id":"jp:song:9","following":["us:song:8"]});
    let idle = tick(&mut session, control).unwrap();
    assert!(idle["external"].get("id").is_none());
    assert_eq!(player.last(), json!({"command":"load","ids":["9","8"]}));
    player.respond(snapshot("9", false));
    let selected = tick(&mut session, Value::Null).unwrap();
    assert_eq!(selected["external"]["id"], "jp:song:9");
    assert_eq!(player.last()["command"], "play");
    player.respond(snapshot("9", true));
    let control = json!({"command":"queue_item","kind":"track","id":"fr:song:7"});
    tick(&mut session, control).unwrap();
    assert_eq!(player.last(), json!({"command":"append","ids":["7"]}));
    player.respond(snapshot("8", true));
    assert_eq!(tick(&mut session, Value::Null).unwrap()["external"]["id"], "us:song:8");
    player.respond(snapshot("7", true));
    assert_eq!(tick(&mut session, Value::Null).unwrap()["external"]["id"], "fr:song:7");
}

#[test]
fn queue_item_starts_paused_and_a_new_selection_supersedes_a_pending_play() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    tick(&mut session, json!({"command":"queue_item","kind":"track","id":"gb:song:1"})).unwrap();
    assert_eq!(player.last()["command"], "append");
    player.respond(snapshot("1", false));
    tick(&mut session, Value::Null).unwrap();
    assert_eq!(player.last()["command"], "status");
    player.respond(snapshot("1", false));
    select(&mut session, "us:song:2").unwrap();
    select(&mut session, "jp:song:2").unwrap();
    player.respond(snapshot("2", false));
    assert_eq!(tick(&mut session, Value::Null).unwrap()["external"]["id"], "us:song:2");
    assert_eq!(player.last(), json!({"command":"load","ids":["2"]}));
    assert!(!player.commands.borrow().iter().any(|cmd| cmd["command"] == "play"));
    player.respond(snapshot("2", false));
    assert_eq!(tick(&mut session, Value::Null).unwrap()["external"]["id"], "jp:song:2");
    assert_eq!(player.last()["command"], "play");
}

#[test]
fn rejecting_a_duplicate_append_preserves_the_active_subscription_track() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    select(&mut session, "us:song:5").unwrap();
    player.respond(snapshot("5", false));
    tick(&mut session, Value::Null).unwrap();
    player.respond(snapshot("5", true));
    let duplicate = json!({"command":"queue_item","kind":"track","id":"jp:song:5"});
    let report = tick(&mut session, duplicate).unwrap();
    assert_eq!(report["external"]["id"], "us:song:5");
    assert_eq!(report["external"]["playing"], true);
    assert!(report["progress"]["message"].as_str().unwrap().contains("distinct"));
    assert_eq!(player.last()["command"], "play");
    assert!(!*player.closed.borrow());
}

#[test]
fn pause_during_loading_cancels_the_queued_play() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    select(&mut session, "us:song:1").unwrap();
    tick(&mut session, json!({"command":"pause"})).unwrap();
    player.respond(snapshot("1", false));
    tick(&mut session, Value::Null).unwrap();
    assert_eq!(player.last()["command"], "pause");
    assert!(!player.commands.borrow().iter().any(|cmd| cmd["command"] == "play"));
}

#[test]
fn album_selection_uses_all_tracks_in_order_even_beyond_the_first_page() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    let control = json!({"command":"play_item","kind":"album","id":"gb:album:42"});
    let lookup = tick(&mut session, control).unwrap();
    assert_eq!(lookup["$call"]["params"]["path"], "/lookup?id=42&country=gb&entity=song&limit=200");
    let mut results = vec![json!({"wrapperType":"collection","collectionType":"Album",
        "collectionId":42,"collectionName":"Test album"})];
    for id in (1..=26).rev() {
        results.push(json!({"wrapperType":"track","kind":"song","collectionId":42,"trackId":id,"trackName":"Test"}));
    }
    results.push(json!({"wrapperType":"track","kind":"song","collectionId":41,"trackId":27,"trackName":"Other"}));
    let loaded = resume(&mut session, &lookup, json!({"text":json!({"results":results}).to_string()})).unwrap();
    assert_eq!(loaded["external"]["playing"], false);
    tick(&mut session, Value::Null).unwrap();
    assert_eq!(player.last()["ids"], json!((1..=26).rev().map(|n| n.to_string()).collect::<Vec<_>>()));
    player.respond(snapshot("26", false));
    assert_eq!(tick(&mut session, Value::Null).unwrap()["external"]["id"], "gb:song:26");
    assert_eq!(player.last()["command"], "play");
}

#[test]
fn unavailable_song_uses_the_selected_order() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    let control = json!({"command":"play_item","kind":"track","id":"gb:song:2","following":["us:song:1"]});
    tick(&mut session, control).unwrap();
    player.respond(json!({"error":"catalog","id":"1"}));
    assert!(tick(&mut session, Value::Null).unwrap_err().contains("Song 2"));
    assert!(session.is_none());
}

#[test]
fn access_failures_never_claim_control_or_echo_private_data() {
    for code in ["authorization", "subscription", "catalog", "setup", "playback", "unexpected"] {
        let mut session = None;
        let player = Double::default();
        start(&mut session, &player);
        player.respond(json!({"error":code,"detail":"private"}));
        let error = tick(&mut session, Value::Null).unwrap_err();
        assert!(!error.contains("private"));
        assert!(*player.closed.borrow());
        assert_eq!(player.commands.borrow().len(), 1);
    }
}

#[test]
fn rejects_unselected_tracks_invalid_times_and_early_play() {
    let mut invalid = snapshot("2", false);
    invalid["duration_ms"] = json!(604800001);
    for value in [snapshot("3", false), snapshot("2", true), invalid, json!({})] {
        let mut session = None;
        let player = Double::default();
        acquire(&mut session, &player);
        select(&mut session, "us:song:2").unwrap();
        player.respond(value);
        assert!(tick(&mut session, Value::Null).is_err());
        assert!(session.is_none());
    }
    let mut session = None;
    let player = Double::default();
    start(&mut session, &player);
    player.respond(snapshot("2", true));
    assert!(tick(&mut session, Value::Null).is_err());
    let player = Double::default();
    start(&mut session, &player);
    player.respond(json!({"idle":true}));
    tick(&mut session, Value::Null).unwrap();
    assert!(tick(&mut session, json!({"command":"play"})).is_err());
    assert_eq!(player.commands.borrow().len(), 1);
}

#[test]
fn cancellation_stop_and_end_release_the_player() {
    let mut session = None;
    let player = Double::default();
    start(&mut session, &player);
    call(&mut session, "action.cancel", json!({}), never).unwrap();
    assert!(*player.closed.borrow());
    let player = Double::default();
    acquire(&mut session, &player);
    assert_eq!(tick(&mut session, json!({"command":"stop"})).unwrap(), json!({}));
    assert!(*player.closed.borrow());
    let player = Double::default();
    acquire(&mut session, &player);
    select(&mut session, "gb:song:2").unwrap();
    player.respond(json!({"ended":true}));
    assert_eq!(tick(&mut session, Value::Null).unwrap(), json!({}));
    assert!(session.is_none());
}

#[test]
fn offline_or_revoked_access_stops_before_launch_or_another_helper_request() {
    for context in [json!({}), json!({"network_allowed":false})] {
        let params = json!({"action":"session","context":context});
        let mut session = None;
        assert!(call(&mut session, "action.run", params.clone(), never).is_err());
        let player = Double::default();
        acquire(&mut session, &player);
        select(&mut session, "us:song:1").unwrap();
        player.respond(snapshot("1", false));
        let stop = call(&mut session, "action.tick", params, never).unwrap();
        assert!(stop.get("next_ms").is_none());
        assert!(session.is_none() && *player.closed.borrow());
        assert_eq!(player.last()["command"], "load");
    }
}

#[test]
fn an_empty_mac_queue_or_revocation_after_a_read_never_starts_playback() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    let read = tick(&mut session, json!({"command":"play"})).unwrap();
    assert!(resume(&mut session, &read, json!({"value":[]})).is_err());
    assert!(*player.closed.borrow());

    let player = Double::default();
    acquire(&mut session, &player);
    let read = tick(&mut session, json!({"command":"play"})).unwrap();
    resume(&mut session, &read, json!({"value":[{"id":"gb:song:2","kind":"track"}]})).unwrap();
    let offline = json!({"action":"session","context":{"network_allowed":false}});
    let stop = call(&mut session, "action.tick", offline, never).unwrap();
    assert!(stop.get("next_ms").is_none());
    assert_eq!(player.last()["command"], "acquired");
    assert!(*player.closed.borrow());
}

#[test]
fn a_foreign_album_or_a_different_first_song_never_starts_playback() {
    let mut session = None;
    let player = Double::default();
    acquire(&mut session, &player);
    let control = json!({"command":"play_item","kind":"album","id":"gb:album:42"});
    let lookup = tick(&mut session, control).unwrap();
    let body = json!({"results":[{"wrapperType":"collection","collectionType":"Album",
        "collectionId":41,"collectionName":"Other album"}]});
    assert!(resume(&mut session, &lookup, json!({"text":body.to_string()})).is_err());
    assert!(*player.closed.borrow());
    let player = Double::default();
    acquire(&mut session, &player);
    let control = json!({"command":"play_item","kind":"track","id":"us:song:1","following":["us:song:2"]});
    tick(&mut session, control).unwrap();
    player.respond(snapshot("2", false));
    assert!(tick(&mut session, Value::Null).is_err());
    assert_eq!(player.last()["command"], "load");
    assert!(*player.closed.borrow());
}

#[test]
fn invalid_or_ambiguous_selections_never_reach_musickit() {
    for control in [
        json!({"kind":"artist","id":"us:artist:2"}),
        json!({"kind":"track","id":"2"}),
        json!({"kind":"album","id":"us:song:2"}),
        json!({"kind":"track","id":"gb:song:2","following":["jp:song:2"]}),
        json!({"kind":"track","id":"gb:song:2","following":["us:album:42"]}),
    ] {
        let mut session = None;
        let player = Double::default();
        acquire(&mut session, &player);
        let mut play = control;
        play["command"] = json!("play_item");
        assert!(tick(&mut session, play).is_err());
        assert_eq!(player.last()["command"], "acquired");
    }
}

#[test]
fn queue_is_revision_checked_and_excludes_foreign_items() {
    let mut session = None;
    for id in ["us:album:1", "us:song:1?x", "local:1", "us:song:0"] {
        assert!(
            call(
                &mut session,
                "action.run",
                json!({"action":"queue","context":{"selection":{"kind":"track","id":id}}}),
                never
            )
            .is_err()
        );
    }
    let item = json!({"kind":"track","id":"us:song:1","title":"Synthetic","play":true,"url":"private"});
    let add = call(&mut session, "action.run", json!({"action":"queue","context":{"selection":item}}), never).unwrap();
    let state = &add["$call"]["state"];
    let write = call(&mut session, "resume", json!({"state":state,"result":{"revision":3}}), never).unwrap();
    let params = &write["$call"]["params"];
    assert_eq!(params["if_revision"], 3);
    assert!(!params.to_string().contains("private"));
    assert!(params["value"][0].get("play").is_none());
    let foreign = json!({"kind":"track","id":"gb:song:1","title":"Synthetic"});
    let conflict =
        call(&mut session, "action.run", json!({"action":"queue","context":{"selection":foreign}}), never).unwrap();
    let error = resume(&mut session, &conflict, json!({"revision":4,"value":params["value"]})).unwrap_err();
    assert!(error.contains("another catalog country"));
    let remove =
        call(&mut session, "resume", json!({"state":state,"result":{"revision":4,"value":params["value"]}}), never)
            .unwrap();
    assert_eq!(remove["$call"]["params"]["value"], json!([]));
    assert!(
        call(&mut session, "resume", json!({"state":{"op":"saved"},"error":{"code":"stale_revision"}}), never).is_err()
    );
}

#[test]
fn synthetic_search_reuses_the_catalog_without_playback_urls() {
    let mut session = None;
    let call1 = call(
        &mut session,
        "interface.call",
        json!({"interface":"honeyamp.music-source","method":"search","params":{"query":"test"}}),
        never,
    )
    .unwrap();
    let get = call(&mut session, "resume", json!({"state":call1["$call"]["state"],"result":{"country":"GB"}}), never)
        .unwrap();
    assert_eq!(get["$call"]["params"]["host"], "itunes.apple.com");
    let body = json!({"results":[{"wrapperType":"track","kind":"song","trackId":1,"trackName":"Test","previewUrl":"private"}]});
    let page =
        call(&mut session, "resume", json!({"state":get["$call"]["state"],"result":{"text":body.to_string()}}), never)
            .unwrap();
    assert!(!page.to_string().contains("private"));
    assert_eq!(page["items"][0]["id"], "gb:song:1");
    assert!(page["items"][0].get("play").is_none());
    let descriptor = browse(&json!("describe"), &json!({})).unwrap();
    assert!(descriptor.get("external_service").is_none());
}
