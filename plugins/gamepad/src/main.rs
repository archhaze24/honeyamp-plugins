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
    fn focus(&mut self, context: &Value, settings: &Value) {
        let field = context["focus_id"].as_u64().filter(|id| *id != 0 && context["editing"] == true);
        if self.field != field {
            *self = Self { field, keyboard: field.map(|_| Keyboard::new(settings)), ..Self::default() };
        }
    }

    fn next_key(&mut self) -> Option<Value> {
        self.keys.pop_front().map(|params| call("input.key", params, json!("key")))
    }

    fn sample(&mut self, s: &Value, now: u64, levels: &Levels, identify: bool) -> Option<Value> {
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
            if self.field.is_some() {
                self.keyboard = Some(Keyboard::new(s));
                return None;
            }
            self.keys = actions::keys("Search", s);
        } else if action == "End" {
            return Some(json!({"message":"Gamepad stopped."}));
        } else if let Some(command) = actions::transport(&action, s) {
            return Some(call("playback.command", json!({"command":command}), json!("transport")));
        } else {
            self.keys = actions::keys(&action, s);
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

    fn accepted(&mut self, accepted: bool) -> Option<Value> {
        if !accepted {
            *self = Self::default();
        }
        self.next_key()
    }
}

struct Service {
    _lock: File,
    device: Device,
    controls: Controls,
    identify: bool,
    settings: Value,
    start: Instant,
    refresh: u64,
    status: Option<(bool, bool, bool)>,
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
            start: Instant::now(),
            refresh: 0,
            status: None,
        })
    }

    fn idle(&mut self, focused: bool) -> Value {
        let connected = self.device.connected();
        let typing = self.controls.keyboard.is_some();
        let delay = if !connected {
            250
        } else if !focused {
            100
        } else {
            20
        };
        let mut reply = json!({"next_ms":delay});
        let status = (connected, focused, typing);
        if self.status != Some(status) {
            self.status = Some(status);
            let message = if !connected {
                "Waiting for a controller"
            } else if !focused {
                "Waiting for focus"
            } else if self.identify {
                "Press a control"
            } else if typing {
                "Typing. Click a stick to navigate."
            } else {
                "Listening"
            };
            let mode = if typing { 2 } else { u8::from(connected) };
            reply["progress"] = json!({"done":mode,"message":message});
        }
        reply
    }

    fn tick(&mut self, context: &Value) -> Result<Value, String> {
        let focused = context["focused"] == true;
        let now = self.start.elapsed().as_millis() as u64;
        if self.identify && now >= 10000 {
            let message = if self.device.connected() {
                "No input. Release controls and try again."
            } else {
                "No controller found. Check the connection and controller number."
            };
            return Ok(json!({"message":message}));
        }
        if !focused {
            self.controls = Controls::default();
        }
        if now >= self.refresh {
            self.refresh = now + 1000;
            return Ok(call(
                "settings.get",
                json!({}),
                json!({"focused":focused,"editing":context["editing"],"focus_id":context["focus_id"]}),
            ));
        }
        if let Some(levels) = self.device.read(&self.settings)? {
            if focused && !self.identify {
                self.controls.focus(context, &self.settings);
            }
            if focused && let Some(reply) = self.controls.sample(&self.settings, now, &levels, self.identify) {
                return Ok(reply);
            }
        } else {
            self.controls = Controls::default();
        }
        Ok(self.idle(focused))
    }

    fn resume(&mut self, p: &Value) -> Result<Value, String> {
        let state = &p["state"];
        if state["focused"].is_boolean() {
            if !p["result"].is_object() {
                return Err("Could not read gamepad settings.".into());
            }
            if self.settings != p["result"] {
                self.controls = Controls::default();
                self.settings = p["result"].clone();
            }
            return self.tick(state);
        }
        if state == "text" {
            self.controls.text_result(&p["result"]);
        }
        if state == "key"
            && let Some(next) = self.controls.accepted(p["result"]["accepted"] == true)
        {
            return Ok(next);
        }
        if p.get("error").is_some() {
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
