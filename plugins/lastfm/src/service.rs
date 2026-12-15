use crate::{
    account,
    api::{Outcome, Session, Submission},
    listen::Tracker,
    queue::{self, Queue},
};
use honeyamp_plugin_sdk::Request;
use serde_json::{Value, json};
use std::{
    fs::File,
    path::Path,
    sync::Arc,
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime},
};

struct Uploads {
    account: Arc<Session>,
    queue: Queue,
    flight: Option<(bool, JoinHandle<Outcome>)>,
    retry: Instant,
    delay: u64,
}

impl Uploads {
    fn complete(&mut self, history: bool, result: Outcome, now: Instant) -> Result<(), String> {
        match result {
            Outcome::Reconnect => return Err("Last.fm session expired. Run login again.".into()),
            Outcome::Invalid => return Err("Last.fm rejected the request. Check the app credentials.".into()),
            Outcome::Retry(wait) => {
                self.retry = now + Duration::from_secs(wait.clamp(self.delay, 86400));
                self.delay = (self.delay * 2).min(3600);
            }
            Outcome::Accepted | Outcome::Rejected => {
                if history {
                    self.queue.finish(result == Outcome::Rejected)?;
                }
                self.delay = 15;
            }
        }
        Ok(())
    }

    fn poll(&mut self, now: Instant, online: bool, track: Option<crate::listen::Track>) -> Result<(), String> {
        if self.flight.as_ref().is_some_and(|(_, h)| h.is_finished()) {
            let (history, handle) = self.flight.take().unwrap();
            self.complete(history, handle.join().map_err(|_| "Last.fm request failed.")?, now)?;
        }
        if !online || self.flight.is_some() || now < self.retry {
            return Ok(());
        }
        let request =
            track.map(Submission::Now).or_else(|| self.queue.pending.front().cloned().map(Submission::History));
        if let Some(request) = request {
            let account = self.account.clone();
            self.flight =
                Some((matches!(request, Submission::History(_)), thread::spawn(move || request.send(&account))));
        }
        Ok(())
    }
}

#[test]
fn offline_and_expired_sessions_retain_the_original_play() {
    use crate::listen::{Listen, Track};
    let dir = tempfile::tempdir().unwrap();
    let mut queue = Queue::open(dir.path(), "listener").unwrap();
    let track = Track { title: "Example".into(), artist: "Test".into(), album: None, duration_ms: 90000 };
    queue.push(Listen { track: track.clone(), timestamp: 123 }).unwrap();
    let now = Instant::now();
    let account = Arc::new(Session {
        key: String::new(),
        secret: String::new(),
        session: String::new(),
        name: "listener".into(),
    });
    let mut uploads = Uploads { account, queue, flight: None, retry: now, delay: 15 };
    uploads.poll(now, false, Some(track)).unwrap();
    assert!(uploads.flight.is_none());
    uploads.complete(true, Outcome::Retry(120), now).unwrap();
    assert_eq!(uploads.retry, now + Duration::from_secs(120));
    assert!(uploads.complete(true, Outcome::Reconnect, now).is_err());
    uploads.complete(false, Outcome::Accepted, now).unwrap();
    assert_eq!(Queue::open(dir.path(), "listener").unwrap().pending[0].timestamp, 123);
    uploads.complete(true, Outcome::Accepted, now).unwrap();
    assert!(Queue::open(dir.path(), "listener").unwrap().pending.is_empty());
}

#[derive(Default)]
pub struct Service {
    lock: Option<File>,
    tracker: Tracker,
    last: Option<Instant>,
    starts: u64,
    eligible: u64,
    network: Option<bool>,
    online: bool,
    preview: bool,
    loading: Option<JoinHandle<Result<Uploads, String>>>,
    uploads: Option<Uploads>,
}

fn call(method: &str) -> Value {
    json!({"$call":{"method":method,"params":{},"state":method}})
}

impl Service {
    pub fn handle(&mut self, request: Request) -> Result<Value, String> {
        let p = request.params;
        match request.method.as_str() {
            "action.cancel" => return Ok(json!({})),
            "action.run" => {
                let dir = Path::new(p["context"]["data_dir"].as_str().ok_or("Missing profile folder.")?);
                match p["action"].as_str() {
                    Some("status") => return Ok(json!({"message":Queue::status(dir)?})),
                    Some("preview") => self.preview = true,
                    Some("share") => {}
                    _ => return Err("Unknown Last.fm action.".into()),
                }
                self.lock = Some(queue::lock(dir)?);
                if !self.preview {
                    let dir = dir.to_owned();
                    self.loading = Some(thread::spawn(move || {
                        let account = Arc::new(account::load(&dir)?);
                        let queue = Queue::open(&dir, &account.name)?;
                        Ok(Uploads { account, queue, flight: None, retry: Instant::now(), delay: 15 })
                    }));
                }
            }
            "action.tick" => {}
            "resume" if p["state"] == "settings.get" => {
                self.online = p["result"]["legacy"] == true;
                return Ok(call("player.state"));
            }
            "resume" if p["state"] == "player.state" => return self.sample(&p["result"]),
            _ => return Err("Unknown Last.fm request.".into()),
        }
        if let Some(handle) = self.loading.take() {
            if !handle.is_finished() {
                self.loading = Some(handle);
                return Ok(json!({"next_ms":250,"progress":{"message":"Unlock the system credential store."}}));
            }
            self.uploads = Some(handle.join().map_err(|_| "Cannot start Last.fm.")??);
        }
        self.network = p["context"]["network_allowed"].as_bool();
        self.online = self.network == Some(true);
        Ok(call(if self.preview || self.network.is_some() { "player.state" } else { "settings.get" }))
    }

    fn sample(&mut self, state: &Value) -> Result<Value, String> {
        let now = Instant::now();
        let gap = self.last.replace(now).map_or(0, |t| now.duration_since(t).as_millis() as u64);
        let epoch = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_err(|_| "Check the system clock.")?;
        let events = self.tracker.sample(state, gap, epoch.as_secs());
        self.starts += u64::from(events.now.is_some());
        self.eligible += u64::from(events.scrobble.is_some());
        let message = if let Some(u) = &mut self.uploads {
            if let Some(listen) = events.scrobble {
                u.queue.push(listen)?;
            }
            u.poll(now, self.online, events.now)?;
            let mode = match (self.online, self.network) {
                (false, None) => "Uploads off on this player",
                (false, _) => "Offline",
                _ if now < u.retry => "Waiting to retry",
                _ => "Sharing",
            };
            format!("{mode}. Pending: {}. Rejected: {}.", u.queue.pending.len(), u.queue.ignored)
        } else {
            format!("Offline test. Starts: {}. Eligible plays: {}.", self.starts, self.eligible)
        };
        Ok(json!({"next_ms":500,"progress":{"done":self.eligible,"message":message}}))
    }
}
