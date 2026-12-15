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
    for msg in [json!({"command":"prepare","ids":["2","1"]}), snapshot("2", false), json!({"command":"stop"})] {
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
    call(session, "action.tick", json!({"action":"session","context":{"external_control":control}}), never)
}

fn start(session: &mut Option<Session<Double>>, player: &Double) -> Value {
    let v = call(session, "action.run", json!({"action":"session"}), never).unwrap();
    assert_eq!(v["$call"]["method"], "storage.get");
    let rows = json!([{"id":"gb:song:2","kind":"track"},{"id":"us:song:1","kind":"track"}]);
    call(session, "resume", json!({"state":v["$call"]["state"],"result":{"value":rows}}), || Ok(player.clone()))
        .unwrap()
}

#[test]
fn real_handler_waits_for_access_and_play_then_routes_controls() {
    let mut session = None;
    let player = Double::default();
    let pending = start(&mut session, &player);
    assert!(pending.get("external").is_none());
    assert_eq!(player.last(), json!({"command":"prepare","ids":["2","1"]}));
    player.respond(snapshot("2", false));
    let ready = tick(&mut session, Value::Null).unwrap();
    assert_eq!(ready["external"]["title"], "TestSong");
    assert_eq!(ready["external"]["playing"], false);
    assert_eq!(player.commands.borrow().len(), 1);
    tick(&mut session, json!({"command":"acquired"})).unwrap();
    assert_eq!(player.last()["command"], "acquired");
    tick(&mut session, json!({"command":"play"})).unwrap();
    assert_eq!(player.last()["command"], "acquired");
    player.respond(snapshot("2", false));
    tick(&mut session, Value::Null).unwrap();
    assert_eq!(player.last()["command"], "play");
    for (command, id, playing) in [("next", "2", true), ("pause", "1", true), ("previous", "1", false)] {
        player.respond(snapshot(id, playing));
        let v = tick(&mut session, json!({"command":command})).unwrap();
        assert_eq!(v["external"]["id"], id);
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
fn unavailable_song_uses_the_selected_order() {
    let mut session = None;
    let player = Double::default();
    start(&mut session, &player);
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
        start(&mut session, &player);
        player.respond(value);
        assert!(tick(&mut session, Value::Null).is_err());
        assert!(session.is_none());
    }
    let mut session = None;
    let player = Double::default();
    start(&mut session, &player);
    player.respond(snapshot("2", false));
    tick(&mut session, Value::Null).unwrap();
    assert!(tick(&mut session, json!({"command":"play"})).is_err());
    assert_eq!(player.commands.borrow().len(), 1);
}

#[test]
fn cancellation_and_end_release_the_player() {
    let mut session = None;
    let player = Double::default();
    start(&mut session, &player);
    call(&mut session, "action.cancel", json!({}), never).unwrap();
    assert!(*player.closed.borrow());
    let player = Double::default();
    start(&mut session, &player);
    player.respond(snapshot("2", false));
    tick(&mut session, Value::Null).unwrap();
    tick(&mut session, json!({"command":"acquired"})).unwrap();
    player.respond(json!({"ended":true}));
    assert_eq!(tick(&mut session, Value::Null).unwrap(), json!({}));
    assert!(session.is_none());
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
    let remove =
        call(&mut session, "resume", json!({"state":state,"result":{"revision":4,"value":params["value"]}}), never)
            .unwrap();
    assert_eq!(remove["$call"]["params"]["value"], json!([]));
    assert!(call(&mut session, "resume", json!({"state":{"op":"start"},"result":{}}), never).is_err());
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
}
