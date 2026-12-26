use sdl2::controller::{Axis, Button, GameController};
use sdl2::event::Event;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Instant;

pub const POLL_MS: u64 = 20;
const SCROLL_DELAY: u64 = 210;
const INITIAL_INTERVAL: u64 = 60;
const FAST_INTERVAL: u64 = 25;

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

pub struct Device {
    #[cfg(feature = "virtual-controller")]
    fixture: fixture::Fixture,
    pad: Option<GameController>,
    controllers: sdl2::GameControllerSubsystem,
    events: sdl2::EventPump,
    slot: usize,
    opened: Instant,
    pub layout: &'static str,
}

impl Device {
    pub fn new(_context: &Value) -> Result<Self, String> {
        let sdl = sdl2::init()?;
        // The plugin has no SDL video loop to dispatch Windows Raw Input and hotplug messages.
        #[cfg(windows)]
        sdl2::hint::set("SDL_JOYSTICK_THREAD", "1");
        Ok(Self {
            pad: None,
            controllers: sdl.game_controller()?,
            events: sdl.event_pump()?,
            slot: 0,
            opened: Instant::now(),
            layout: "xbox",
            #[cfg(feature = "virtual-controller")]
            fixture: fixture::Fixture::new(_context)?,
        })
    }

    fn poll_tap(&mut self) -> Option<&'static str> {
        let selected = self.pad.as_ref().map(GameController::instance_id);
        let mut buttons = self.events.poll_iter().filter_map(|event| match event {
            Event::ControllerButtonDown { which, button, .. } if Some(which) == selected => Some((button, true)),
            Event::ControllerButtonUp { which, button, .. } if Some(which) == selected => Some((button, false)),
            _ => None,
        });
        // Drain this SDL poll cycle even if focus is blocked. Only an isolated
        // press and release can be recovered without guessing a chord.
        match (buttons.next()?, buttons.next()?, buttons.count()) {
            ((down, true), (up, false), 0) if down == up => {
                BUTTONS.iter().find(|(_, button)| *button == down).map(|&(key, _)| key)
            }
            _ => None,
        }
    }

    pub fn read(&mut self, settings: &Value) -> Result<Option<Levels>, String> {
        #[cfg(feature = "virtual-controller")]
        self.fixture.update()?;
        let tap = self.poll_tap();
        let slot = settings["controller"].as_u64().unwrap_or(1).clamp(1, 8) as usize;
        if slot != self.slot || self.pad.as_ref().is_some_and(|p| !p.attached()) {
            self.pad = None;
            self.slot = slot;
        }
        let Some(pad) = self.pad.as_ref() else {
            #[cfg(feature = "virtual-controller")]
            let index = self.fixture.index().filter(|_| slot == 1);
            #[cfg(not(feature = "virtual-controller"))]
            let index = (0..self.controllers.num_joysticks()?)
                .filter(|&i| self.controllers.is_game_controller(i))
                .nth(slot - 1);
            if let Some(i) = index {
                use sdl2::sys::SDL_GameControllerType::*;
                // SAFETY: SDL is initialized and i is the selected joystick index.
                self.layout = match unsafe { sdl2::sys::SDL_GameControllerTypeForIndex(i as i32) } {
                    SDL_CONTROLLER_TYPE_PS3 | SDL_CONTROLLER_TYPE_PS4 | SDL_CONTROLLER_TYPE_PS5 => "ps",
                    _ => "xbox",
                };
                self.pad = self.controllers.open(i).ok();
                self.opened = Instant::now();
            }
            return Ok(None);
        };
        if self.opened.elapsed().as_millis() < 35 {
            return Ok(None);
        }
        let mut sample = levels(pad);
        let threshold = settings["threshold"].as_u64().unwrap_or(55);
        if let Some(key) = tap
            && sample.values().all(|&level| u64::from(level) < threshold)
        {
            sample.insert(key.into(), 100);
        }
        Ok(Some(sample))
    }

    pub fn connected(&self) -> bool {
        self.pad.is_some()
    }
}

#[derive(Default)]
pub struct Gesture {
    pub(super) ready: bool,
    back: bool,
    chord: bool,
    held: Option<&'static str>,
    pending: Option<String>,
    action: String,
    next: u64,
    repeat_start: u64,
}

pub fn controls() -> impl Iterator<Item = &'static str> {
    BUTTONS.iter().map(|b| b.0).chain(AXES.iter().map(|a| a.0))
}

impl Gesture {
    fn scrolling(&self) -> bool {
        matches!(self.action.as_str(), "Left" | "Right" | "Up" | "Down" | "Page up" | "Page down")
    }

    // A held control owns the gesture until release. A diagonal must pass through neutral.
    pub fn sample(&mut self, s: &Value, now: u64, levels: &Levels, typing: bool, identify: bool) -> Option<String> {
        let threshold = s["threshold"].as_u64().unwrap_or(55);
        let value = |k: &str| u64::from(*levels.get(k).unwrap_or(&0));
        let pressed = |k: &str| value(k) >= threshold;
        let released = |k: &str| value(k) * 4 < threshold * 3;
        let back = pressed("back") && !typing && !identify;
        if !self.ready {
            // A reconnect or a focus change can catch an axis between its two thresholds.
            self.ready = controls().all(released);
            if self.ready {
                self.back = false;
                self.chord = false;
            }
            return None;
        }
        if back != self.back {
            // A late modifier must not turn a held input into a second action.
            if back && self.held.is_some() {
                *self = Self::default();
                return None;
            }
            let tap = self.back && !self.chord;
            self.back = back;
            self.chord = self.held.is_some();
            self.held = None;
            self.pending = None;
            if !back {
                self.ready = controls().all(released);
                return tap.then(|| s["back"].as_str().unwrap_or("Off").to_string());
            }
        }
        let binding = |k: &str| if back { format!("with-{k}") } else { k.to_owned() };
        let active = |k: &str| {
            (k != "back" || typing || identify)
                && (identify
                    || typing
                    || s[binding(k)] != "Off"
                    || (!back && s[format!("hold-{k}")].as_str().is_some_and(|v| v != "Off")))
        };
        if let Some(key) = self.held {
            if released(key) {
                self.held = None;
                self.ready = controls().all(|k| !active(k) || released(k));
                return self.pending.take().map(|_| self.action.clone());
            }
            if now < self.next {
                return None;
            }
            if let Some(hold) = self.pending.take() {
                self.action = hold.clone();
                self.next = u64::MAX;
                return Some(hold);
            }
            if self.scrolling() {
                // Keep sub-frame timing across polls, but never replay a backlog after a stall.
                let elapsed = now - self.repeat_start;
                let interval = INITIAL_INTERVAL.saturating_sub(elapsed / 20).max(FAST_INTERVAL);
                self.next = self.next.max(now.saturating_sub(POLL_MS - 1)) + interval;
                return Some(self.action.clone());
            }
            let skip = matches!(self.action.as_str(), "Next" | "Previous");
            if (skip && s["repeat"] == true)
                || matches!(self.action.as_str(), "Volume up" | "Volume down" | "Seek forward" | "Seek back")
            {
                self.next = now + s["interval"].as_u64().unwrap_or(130).max(if skip { 350 } else { 70 });
                return Some(self.action.clone());
            }
            return None;
        }
        // A disabled combination still consumes Back, so it cannot trigger its tap action.
        self.chord |= back && controls().any(|k| k != "back" && pressed(k));
        // Prefer buttons over a simultaneous stick deflection.
        let key = controls().filter(|k| pressed(k) && active(k)).min_by_key(|k| std::cmp::Reverse(value(k)))?;
        self.held = Some(key);
        self.next = now + s["hold"].as_u64().unwrap_or(480);
        if typing || identify {
            self.action = key.into();
            return Some(self.action.clone());
        }
        self.action = s[binding(key)].as_str().unwrap_or("Off").into();
        if !back {
            self.pending = s[format!("hold-{key}")].as_str().filter(|a| *a != "Off").map(str::to_owned);
        }
        if self.pending.is_none() && self.scrolling() {
            self.repeat_start = now + SCROLL_DELAY;
            self.next = self.repeat_start;
        }
        self.pending.is_none().then(|| self.action.clone())
    }
}

#[cfg(feature = "virtual-controller")]
mod fixture;
#[cfg(test)]
mod tests;
