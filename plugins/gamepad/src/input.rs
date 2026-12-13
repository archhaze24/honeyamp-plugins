use sdl2::controller::{Axis, Button, GameController};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const BUTTONS: &[(&str, Button)] = &[
    ("back", Button::Back),
    ("a", Button::A),
    ("b", Button::B),
    ("x", Button::X),
    ("y", Button::Y),
    ("start", Button::Start),
    ("lb", Button::LeftShoulder),
    ("rb", Button::RightShoulder),
    ("up", Button::DPadUp),
    ("down", Button::DPadDown),
    ("left", Button::DPadLeft),
    ("right", Button::DPadRight),
    ("ls", Button::LeftStick),
    ("rs", Button::RightStick),
];

const AXES: &[(&str, Axis, i32)] = &[
    ("lt", Axis::TriggerLeft, 1),
    ("rt", Axis::TriggerRight, 1),
    ("l-left", Axis::LeftX, -1),
    ("l-right", Axis::LeftX, 1),
    ("l-up", Axis::LeftY, -1),
    ("l-down", Axis::LeftY, 1),
    ("r-left", Axis::RightX, -1),
    ("r-right", Axis::RightX, 1),
    ("r-up", Axis::RightY, -1),
    ("r-down", Axis::RightY, 1),
];

pub type Levels = BTreeMap<String, u8>;

fn levels(pad: &GameController) -> Levels {
    let mut result = Levels::new();
    for &(key, button) in BUTTONS {
        if pad.button(button) {
            result.insert(key.into(), 100);
        }
    }
    for &(key, axis, sign) in AXES {
        let value = sign * i32::from(pad.axis(axis));
        if value > 0 {
            result.insert(key.into(), (value * 100 / 32767) as u8);
        }
    }
    result
}

#[derive(Default, Serialize, Deserialize)]
pub struct Gesture {
    ready: bool,
    held: Option<String>,
    repeat_at: u64,
}

impl Gesture {
    // One gesture at a time. A chord or a diagonal must return to neutral before another press.
    pub fn sample(&mut self, settings: &Value, now: u64, levels: Option<&Levels>, identify: bool) -> Option<String> {
        let Some(levels) = levels else {
            *self = Self::default();
            return None;
        };
        let threshold = settings["threshold"].as_u64().unwrap_or(55) as u8;
        let active = |key: &str| identify || settings[key] != "Off";
        if let Some(key) = &self.held {
            if levels.get(key).is_some_and(|&v| u16::from(v) * 4 >= u16::from(threshold) * 3) {
                if settings["repeat"] == true
                    && matches!(settings[key].as_str(), Some("Next" | "Previous"))
                    && now >= self.repeat_at
                {
                    self.repeat_at = now + 350;
                    return Some(key.clone());
                }
                return None;
            }
            self.held = None;
        }
        let pressed = BUTTONS
            .iter()
            .map(|b| b.0)
            .chain(AXES.iter().map(|a| a.0))
            .find(|&key| active(key) && levels.get(key).is_some_and(|&v| v >= threshold));
        if pressed.is_none() {
            self.ready = true;
        } else if self.ready {
            self.ready = false;
            self.repeat_at = now + 600;
            self.held = pressed.map(str::to_owned);
            return self.held.clone();
        }
        None
    }
}

// The broker holds the read end of stdout. A closed pipe ends the wait without writing a partial reply.
#[cfg(unix)]
fn wait_for_sample(ms: i32) -> bool {
    let mut pipe = libc::pollfd { fd: libc::STDOUT_FILENO, events: 0, revents: 0 };
    // SAFETY: poll borrows one initialized descriptor for the duration of this call.
    unsafe { libc::poll(&mut pipe, 1, ms) == 0 }
}

#[cfg(not(unix))]
fn wait_for_sample(ms: i32) -> bool {
    std::thread::sleep(Duration::from_millis(ms as u64));
    true
}

pub fn listen(settings: &Value, gesture: &mut Gesture, elapsed: u64, identify: bool) -> Result<Option<String>, String> {
    let start = Instant::now();
    let sdl = sdl2::init()?;
    let controllers = sdl.game_controller()?;
    let mut events = sdl.event_pump()?;
    let mut pad: Option<GameController> = None;
    let mut seen = false;
    let mut inaccessible = false;
    loop {
        let now = elapsed + start.elapsed().as_millis() as u64;
        if now >= 4000 {
            return if seen {
                Ok(None)
            } else if inaccessible {
                Err("Could not open the gamepad. Close other controller apps, reconnect and retry.".into())
            } else {
                Err("Gamepad not found. Check the connection and controller number.".into())
            };
        }
        // Drain queued events too, even on a noisy stick. Only current levels drive playback.
        events.poll_iter().take(128).for_each(drop);
        if pad.as_ref().is_some_and(|p| !p.attached()) {
            gesture.sample(settings, now, None, identify);
            pad = None;
        }
        if pad.is_none() {
            let slot = settings["controller"].as_u64().unwrap_or(1).clamp(1, 8) as usize;
            if let Some(i) =
                (0..controllers.num_joysticks()?).filter(|&i| controllers.is_game_controller(i)).nth(slot - 1)
            {
                match controllers.open(i) {
                    Ok(device) => {
                        // Some backends first report neutral before the initial state arrives.
                        std::thread::sleep(Duration::from_millis(35));
                        events.pump_events();
                        controllers.update();
                        pad = Some(device);
                        seen = true;
                    }
                    Err(_) => inaccessible = true,
                }
            }
        }
        if let Some(key) = gesture.sample(settings, now, pad.as_ref().map(levels).as_ref(), identify) {
            return Ok(Some(key));
        }
        if !wait_for_sample(if pad.is_some() { 12 } else { 100 }) {
            return Ok(None);
        }
    }
}

#[cfg(test)]
mod tests;
