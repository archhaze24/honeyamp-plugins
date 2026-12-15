use honeyamp_plugin_sdk::Request;
use serde_json::{Value, json};

#[cfg(prboom)]
mod engine;

const STEPS: usize = 140;

trait Session {
    fn step(&mut self, buttons: u16) -> Result<(), String>;
    fn report(&self) -> Result<String, String>;
}

#[cfg(not(prboom))]
fn start(_: &str) -> Result<Box<dyn Session>, String> {
    Err("This build lacks PrBoom. Rebuild with PRBOOM_DIR.".into())
}

#[cfg(prboom)]
fn start(path: &str) -> Result<Box<dyn Session>, String> {
    Ok(Box::new(engine::Game::open(path)?))
}

#[derive(Default)]
enum Job {
    #[default]
    Idle,
    Waiting,
    Running(Box<dyn Session>, usize),
    Finished,
}

impl Job {
    fn handle(&mut self, request: Request) -> Result<Value, String> {
        let p = request.params;
        match (request.method.as_str(), &mut *self) {
            ("action.cancel", _) => {
                *self = Self::Finished;
                Ok(json!({}))
            }
            ("action.run", Self::Idle) if p["action"] == "check" => {
                *self = Self::Waiting;
                Ok(json!({"$call":{"method":"settings.get","params":{},"state":null}}))
            }
            ("resume", Self::Waiting) => {
                let path = p["result"]["wad"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("Choose freedoom2.wad in the Freedoom settings.")?;
                *self = Self::Running(start(path)?, 0);
                Ok(json!({"next_ms":16}))
            }
            ("action.tick", Self::Running(game, done)) => {
                // RetroPad Start opens the menu. A confirms the highlighted entry.
                let buttons = match *done {
                    10..=12 => 1 << 3,
                    30..=32 | 50..=52 => 1 << 8,
                    _ => 0,
                };
                game.step(buttons)?;
                *done += 1;
                if *done == STEPS {
                    let message = game.report()?;
                    *self = Self::Finished;
                    Ok(json!({"message":message}))
                } else {
                    Ok(json!({"progress":{"done":*done,"total":STEPS},"next_ms":16}))
                }
            }
            _ => Err("Unexpected Freedoom job request.".into()),
        }
    }
}

fn main() -> std::io::Result<()> {
    let mut job = Job::default();
    honeyamp_plugin_sdk::run_session(move |request| job.handle(request))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, params: Value) -> Request {
        Request { method: method.into(), params }
    }

    #[test]
    fn manifest_and_settings() {
        honeyamp_plugins::Manifest::parse(include_bytes!("../plugin.json")).unwrap();
        let mut job = Job::Idle;
        assert!(job.handle(request("action.tick", json!({}))).is_err());
        let reply = job.handle(request("action.run", json!({"action":"check"}))).unwrap();
        assert_eq!(reply["$call"]["method"], "settings.get");
        assert!(job.handle(request("resume", json!({"result":{"wad":""}}))).is_err());
        job.handle(request("action.cancel", json!({}))).unwrap();
        assert!(job.handle(request("resume", json!({}))).is_err());
    }

    struct Fake(Vec<u16>);

    impl Session for Fake {
        fn step(&mut self, buttons: u16) -> Result<(), String> {
            self.0.push(buttons);
            Ok(())
        }
        fn report(&self) -> Result<String, String> {
            assert_eq!(self.0.len(), STEPS);
            assert_eq!(&self.0[9..14], &[0, 8, 8, 8, 0]);
            assert_eq!(&self.0[29..34], &[0, 256, 256, 256, 0]);
            Ok("done".into())
        }
    }

    #[test]
    fn cancel_stops_ticks() {
        let mut job = Job::Running(Box::new(Fake(vec![])), 0);
        job.handle(request("action.tick", json!({}))).unwrap();
        job.handle(request("action.cancel", json!({}))).unwrap();
        assert!(job.handle(request("action.tick", json!({}))).is_err());
    }

    #[test]
    fn job_ends_once() {
        let mut job = Job::Running(Box::new(Fake(vec![])), 0);
        let tick = || request("action.tick", json!({}));
        for i in 1..STEPS {
            assert_eq!(job.handle(tick()).unwrap()["progress"]["done"], i);
        }
        assert_eq!(job.handle(tick()).unwrap(), json!({"message":"done"}));
        assert!(job.handle(tick()).is_err());
    }
}
