mod actions;
mod input;

use actions::Keyboard;
use honeyamp_plugin_sdk::{Request, Value, run_session};
use input::{Device, Gesture, Levels};
use serde::Deserialize;
use serde_json::json;
use std::{collections::VecDeque, fs::File, path::Path, time::Instant};

fn call(method: &str, params: Value, state: Value) -> Value {
    json!({"$call":{"method":method,"params":params,"state":state,"on_error":true}})
}

#[derive(Default)]
struct Controls {
    gesture: Gesture,
    field: Option<u64>,
    keyboard: Option<Keyboard>,
    keys: VecDeque<Value>,
}

impl Controls {
    fn focus(&mut self, context: &Value) {
        let field = context["focus_id"].as_u64().filter(|id| *id != 0 && context["editing"] == true);
        if self.field != field {
            *self = Self { field, ..Self::default() };
        }
    }

    fn next_key(&mut self) -> Option<Value> {
        self.keys.pop_front().map(|params| call("input.key", params, json!("key")))
    }

    fn sample(&mut self, s: &Value, now: u64, levels: &Levels, identify: bool) -> Option<Value> {
        // Check the device and the current field again between shortcut keys.
        if !self.keys.is_empty() {
            // A quick tap can end on the same poll that sends the second key.
            let threshold = s["threshold"].as_u64().unwrap_or(55);
            if levels.values().all(|&level| u64::from(level) < threshold) {
                self.gesture.sample(s, now, levels, false, false);
            }
            return self.next_key();
        }
        let action = self.gesture.sample(s, now, levels, self.keyboard.is_some(), identify)?;
        if identify {
            let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).ok()?;
            let label = manifest["settings"][&action]["label"].as_str().unwrap_or(&action);
            let name = s[&action].as_str().unwrap_or("Off");
            return Some(json!({"message":format!("{label} → {name}")}));
        }
        if let Some(keyboard) = self.keyboard.as_mut() {
            if matches!(action.as_str(), "ls" | "rs") {
                self.keyboard = None;
                return None;
            }
            let mut params = keyboard.press(&action, now, s)?;
            if params.get("text").is_some() {
                params["focus_id"] = json!(self.field?);
                return Some(call("input.text", params, json!("text")));
            }
            return Some(call("input.key", params, json!("key")));
        }
        if action == "Type" {
            self.field?;
            self.keyboard = Some(Keyboard::new(s));
            return None;
        } else if action == "End" {
            return Some(json!({"message":"Gamepad stopped."}));
        } else if let Some(command) = actions::transport(&action, s) {
            return Some(call("playback.command", json!({"command":command}), json!("transport")));
        } else {
            // Shift+Enter would enqueue the search result while typing.
            if self.field.is_some() && matches!(action.as_str(), "Play selection" | "Rename") {
                return None;
            }
            let keys = actions::keys(&action, s);
            // Reject the whole sequence before a printable prefix can reach a field.
            if self.field.is_some()
                && keys.iter().any(|key| {
                    key["control"] != true
                        && key["platform"] != true
                        && key["alt"] != true
                        && key["key"].as_str().is_some_and(|k| k == "space" || k.chars().count() == 1)
                })
            {
                return None;
            }
            self.keys = keys;
        }
        self.next_key()
    }

    fn text_result(&mut self, result: &Value) {
        if result["accepted"] == true
            && let Some(id) = result["replace_id"].as_u64()
            && let Some(keyboard) = &mut self.keyboard
        {
            keyboard.replace_id = Some(id);
        } else {
            *self = Self::default();
        }
    }
}

struct Service {
    _lock: File,
    device: Device,
    controls: Controls,
    identify: bool,
    settings: Value,
    hints: Value,
    start: Instant,
    refresh: u64,
    status: Option<&'static str>,
}

impl Service {
    fn start(p: &Value) -> Result<Self, String> {
        let dir = p["context"]["data_dir"].as_str().ok_or("Missing plugin folder")?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(Path::new(dir).join("controller.lock"))
            .map_err(|e| e.to_string())?;
        lock.try_lock().map_err(|_| "Stop Gamepad or the control check before starting another listener.")?;
        Ok(Self {
            _lock: lock,
            device: Device::new(&p["context"])?,
            controls: Controls::default(),
            identify: p["action"] == "identify",
            settings: Value::Null,
            hints: Value::Null,
            start: Instant::now(),
            refresh: 0,
            status: None,
        })
    }

    fn identify_messages(&self, focused: bool) -> (&'static str, &'static str) {
        if !self.device.connected() {
            ("Waiting for a controller", "No controller found. Check the connection and controller number.")
        } else if !focused {
            ("Waiting for focus", "Return to honeyamp and try again.")
        } else if !self.controls.gesture.ready {
            ("Release all controls and center both sticks", "Release all controls, center both sticks and try again.")
        } else {
            ("Press a control", "No input. Check Controller number and try again.")
        }
    }

    fn idle(&mut self, focused: bool) -> Value {
        let connected = self.device.connected();
        let delay = if !connected {
            250
        } else if !focused {
            100
        } else {
            input::POLL_MS
        };
        let mut reply = json!({"next_ms":delay});
        if self.identify {
            let (message, _) = self.identify_messages(focused);
            if self.status == Some(message) {
                return reply;
            }
            self.status = Some(message);
            reply["progress"] = json!({"done":u8::from(connected),"message":message});
        }
        reply
    }

    fn tick(&mut self, context: &Value) -> Result<Value, String> {
        let now = self.start.elapsed().as_millis() as u64;
        let editing = context["editing"] == true;
        let has_field = context["focus_id"].as_u64().is_some_and(|id| id != 0);
        let focused = context["focused"] == true && context["input_blocked"] != true && editing == has_field;
        if self.identify && now >= 10_000 {
            let (_, message) = self.identify_messages(focused);
            return Ok(json!({"message":message}));
        }
        if !focused {
            self.controls = Controls::default();
        } else if !self.identify {
            self.controls.focus(context);
        }
        if now >= self.refresh {
            self.refresh = now + 1000;
            return Ok(call("settings.get", json!({}), json!({"focused":focused})));
        }
        if let Some(levels) = self.device.read(&self.settings)? {
            if focused && let Some(mut reply) = self.controls.sample(&self.settings, now, &levels, self.identify) {
                if context["controller_hints"] == true
                    && matches!(reply["$call"]["method"].as_str(), Some("input.key" | "playback.command"))
                {
                    if self.hints["layout"] != self.device.layout {
                        self.hints = actions::hints(&self.settings, self.device.layout);
                    }
                    reply["$call"]["params"]["controller"] = self.hints.clone();
                }
                return Ok(reply);
            }
        } else {
            self.controls = Controls::default();
        }
        Ok(self.idle(focused))
    }

    fn resume(&mut self, p: &Value) -> Result<Value, String> {
        let state = &p["state"];
        if let Some(focused) = state["focused"].as_bool() {
            if !p["result"].is_object() {
                return Err("Could not read gamepad settings.".into());
            }
            if self.settings != p["result"] {
                self.controls = Controls::default();
                self.settings = p["result"].clone();
                self.hints = Value::Null;
                // Open the selected device, but never act on input using an old focus snapshot.
                self.device.read(&self.settings)?;
            }
            return Ok(self.idle(focused));
        }
        if state == "text" {
            self.controls.text_result(&p["result"]);
        }
        if p.get("error").is_some() || (state == "key" && p["result"]["accepted"] != true) {
            self.controls = Controls::default();
        }
        Ok(self.idle(true))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    ms: u64,
    levels: Option<Levels>,
}

// The one-shot diagnostic can send one transport request, never UI input.
fn simulate(settings: &Value, frames: Value) -> Result<Value, String> {
    let frames: Vec<Frame> = serde_json::from_value(frames).map_err(|e| e.to_string())?;
    if frames.len() > 400 || frames.windows(2).any(|p| p[0].ms > p[1].ms) || frames.iter().any(|f| f.ms >= 4000) {
        return Err("Expected up to 400 ordered samples within four seconds".into());
    }
    let mut gesture = Gesture::default();
    for frame in frames {
        let Some(levels) = frame.levels else {
            gesture = Gesture::default();
            continue;
        };
        if let Some(action) = gesture.sample(settings, frame.ms, &levels, false, false) {
            if let Some(command) = actions::transport(&action, settings) {
                return Ok(call("playback.command", json!({"command":command}), json!({"sent":action})));
            }
            break;
        }
    }
    Ok(json!({"sent":null}))
}

fn handle(service: &mut Option<Service>, request: Request) -> Result<Value, String> {
    let p = request.params;
    match request.method.as_str() {
        "action.run" if matches!(p["action"].as_str(), Some("listen" | "identify")) => {
            service.insert(Service::start(&p)?).tick(&p["context"])
        }
        "action.tick" => service.as_mut().ok_or("No session")?.tick(&p["context"]),
        "action.cancel" => {
            *service = None;
            Ok(json!({}))
        }
        "simulate" => Ok(call("settings.get", json!({}), json!({"frames":p["frames"]}))),
        "resume" => {
            if let Some(active) = service {
                return active.resume(&p);
            }
            if let Some(frames) = p["state"].get("frames") {
                return simulate(&p["result"], frames.clone());
            }
            if let Some(sent) = p["state"]["sent"].as_str()
                && p.get("error").is_none()
            {
                return Ok(json!({"sent":sent}));
            }
            Err("Gamepad request failed".into())
        }
        _ => Err("Unknown gamepad method".into()),
    }
}

fn main() -> std::io::Result<()> {
    let mut service = None;
    run_session(move |request| handle(&mut service, request))
}
