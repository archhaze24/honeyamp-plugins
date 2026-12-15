use std::time::Instant;

use honeyamp_plugin_sdk::Request;
use serde_json::{Value, json};

#[cfg(prboom)]
mod engine;

const STEPS: usize = 140;

struct Frame<'a> {
    pixels: &'a [u16],
    samples: &'a [i16],
}

trait Session {
    fn step(&mut self, buttons: u16) -> Result<Option<Frame<'_>>, String>;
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
    Waiting {
        play: bool,
    },
    Running(Box<dyn Session>, usize),
    Playing(Box<dyn Session>, Panel),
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
            ("action.run", Self::Idle) if matches!(p["action"].as_str(), Some("check" | "play")) => {
                *self = Self::Waiting { play: p["action"] == "play" };
                Ok(json!({"$call":{"method":"settings.get","params":{},"state":null}}))
            }
            ("resume", Self::Waiting { play }) => {
                let path = p["result"]["wad"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("Choose freedoom2.wad in the Freedoom settings.")?;
                let game = start(path)?;
                if *play {
                    *self = Self::Playing(game, Panel::default());
                    Ok(panel_reply())
                } else {
                    *self = Self::Running(game, 0);
                    Ok(json!({"next_ms":16}))
                }
            }
            ("action.tick", Self::Playing(game, panel)) => {
                if panel.tick(game.as_mut(), &p["context"]["panel"], Instant::now())? {
                    Ok(panel_reply())
                } else {
                    *self = Self::Finished;
                    Ok(json!({}))
                }
            }
            ("action.tick", Self::Running(game, done)) => {
                // RetroPad Start opens the menu. A confirms the highlighted entry.
                let buttons = match *done {
                    10..=12 => 1 << 3,
                    30..=32 | 50..=52 => 1 << 8,
                    _ => 0,
                };
                game.step(buttons)?.ok_or("The PrBoom engine quit before the test finished.")?;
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

fn panel_reply() -> Value {
    json!({"panel":{"width":320,"height":200},"next_ms":16})
}

fn buttons(keys: &[Value]) -> u16 {
    // Bit positions follow the classic RetroPad layout in libretro.c.
    keys.iter().filter_map(Value::as_str).fold(0, |mask, key| {
        mask | match key {
            "backspace" => 1,
            "r" => 1 << 1,
            "tab" => 1 << 2,
            "m" => 1 << 3,
            "up" | "w" => 1 << 4,
            "down" | "s" => 1 << 5,
            "left" => 1 << 6,
            "right" => 1 << 7,
            "enter" | "e" => 1 << 8,
            "space" => 1 << 9,
            "a" => 1 << 10,
            "d" => 1 << 11,
            "q" => 1 << 12,
            "f" => 1 << 13,
            _ => 0,
        }
    })
}

#[derive(Default)]
struct Panel {
    last: Option<Instant>,
    remainder: u128,
    pending: u16,
    pcm: Vec<u8>,
}

impl Panel {
    fn steps(&mut self, now: Instant) -> usize {
        // Host scheduling includes the previous response time. Keep fractional
        // ticks, but discard stalls beyond one 100 ms audio packet.
        let Some(last) = self.last.replace(now) else {
            self.remainder = 0;
            return 1;
        };
        let elapsed = now.duration_since(last).as_nanos() * 60 + self.remainder;
        self.remainder = elapsed % 1_000_000_000;
        (elapsed / 1_000_000_000).min(6) as usize
    }

    fn tick(&mut self, game: &mut dyn Session, panel: &Value, now: Instant) -> Result<bool, String> {
        if panel["focused"] != true {
            self.last = None;
            self.pending = 0;
            return Ok(true);
        }
        let keys = panel["keys"].as_array().ok_or(
            "Honeyamp did not send the panel keyboard state. Check the player revision against the plugin README.",
        )?;
        let keys = buttons(keys);
        let steps = self.steps(now);
        if steps == 0 {
            // A 16 ms poll can fall between two 60 Hz frames. Keep short taps.
            self.pending |= keys;
            return Ok(true);
        }
        self.pcm.clear();
        for i in 1..=steps {
            let input = keys | std::mem::take(&mut self.pending);
            let Some(frame) = game.step(input)? else { return Ok(false) };
            self.pcm.extend(frame.samples.iter().flat_map(|sample| sample.to_le_bytes()));
            if i == steps {
                #[cfg(target_endian = "little")]
                // SAFETY: u16 has no padding and the shared slice outlives this call.
                let pixels = unsafe {
                    std::slice::from_raw_parts(frame.pixels.as_ptr().cast::<u8>(), size_of_val(frame.pixels))
                };
                #[cfg(target_endian = "big")]
                let pixels = &frame.pixels.iter().flat_map(|pixel| pixel.to_le_bytes()).collect::<Vec<_>>();
                honeyamp_plugin_sdk::panel_frame(pixels, &self.pcm)?;
            }
        }
        Ok(true)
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
        fn step(&mut self, buttons: u16) -> Result<Option<Frame<'_>>, String> {
            self.0.push(buttons);
            Ok(Some(Frame { pixels: &[], samples: &[] }))
        }
        fn report(&self) -> Result<String, String> {
            assert_eq!(self.0.len(), STEPS);
            assert_eq!(&self.0[9..14], &[0, 8, 8, 8, 0]);
            assert_eq!(&self.0[29..34], &[0, 256, 256, 256, 0]);
            Ok("done".into())
        }
    }

    #[test]
    fn held_keys_are_a_snapshot() {
        let keys = json!(["up", "w", "a", "space", "escape"]);
        assert_eq!(buttons(keys.as_array().unwrap()), 0x610);
        assert_eq!(buttons(&[json!("enter"), json!("m")]), 0x108);
        assert_eq!(buttons(&[]), 0);
    }

    #[test]
    fn panel_clock_bounds_stalls_and_skips_unfocused_time() {
        use std::time::Duration;
        let mut panel = Panel::default();
        let now = Instant::now();
        assert_eq!(panel.steps(now), 1);
        let ticks: usize = (1..=50).map(|i| panel.steps(now + Duration::from_millis(i * 20))).sum();
        assert_eq!(ticks, 60);
        assert_eq!(panel.steps(now + Duration::from_secs(2)), 6);
        let mut game = Fake(vec![]);
        let tap = json!({"focused":true,"keys":["m"]});
        assert!(panel.tick(&mut game, &tap, now + Duration::from_millis(2016)).unwrap());
        assert_eq!(panel.pending, 8);
        let paused = json!({"focused":false,"keys":["w"]});
        assert!(panel.tick(&mut game, &paused, now + Duration::from_secs(3)).unwrap());
        assert_eq!(panel.pending, 0);
        assert!(game.0.is_empty());
        assert_eq!(panel.steps(now + Duration::from_secs(4)), 1);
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
