mod input;

use honeyamp_plugin_sdk::{Request, Value, export};
use input::{Gesture, Levels};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    ms: u64,
    levels: Option<Levels>,
}

#[derive(Serialize, Deserialize)]
struct Session {
    started: u64,
    settings: Value,
    gesture: Gesture,
    count: u8,
    last: String,
}

fn clock() -> Result<u64, String> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis() as u64)
}

fn call(method: &str, state: Value) -> Value {
    json!({"$call":{"method":method,"params":{},"state":state}})
}

fn message(text: &str) -> Value {
    json!({"message":text})
}

fn playback(action: &str, state: Value) -> Result<Value, String> {
    let method = match action {
        "Toggle" => "playback.toggle",
        "Play" => "playback.play",
        "Pause" => "playback.pause",
        "Next" => "playback.next",
        "Previous" => "playback.previous",
        _ => return Err("Unknown gamepad assignment".into()),
    };
    Ok(call(method, state))
}

impl Session {
    fn listen(mut self, identify: bool) -> Result<Value, String> {
        // Each host call starts a new process. Never restart the four-second clock on resume.
        let elapsed = clock()?.checked_sub(self.started).ok_or("Clock changed during gamepad session")?;
        if self.count < 10
            && elapsed < 4000
            && let Some(key) = input::listen(&self.settings, &mut self.gesture, elapsed, identify)?
        {
            let action = self.settings[&key].as_str().ok_or("Missing gamepad assignment")?.to_owned();
            if identify {
                let manifest: Value =
                    serde_json::from_str(include_str!("../plugin.json")).map_err(|e| e.to_string())?;
                let label = manifest["settings"][&key]["label"].as_str().unwrap_or(&key);
                return Ok(message(&format!("{label} → {action}")));
            }
            if action == "End" {
                return Ok(message("Stopped listening."));
            }
            self.count += 1;
            self.last = action.clone();
            return playback(&action, json!({"session":self}));
        }
        Ok(if self.count == 0 {
            message("No input. Release the controls and try again.")
        } else {
            message(&format!("Session finished. Commands sent: {}. Last: {}.", self.count, self.last))
        })
    }
}

// Exercise a single gesture through the installed settings and broker without a device.
fn simulate(settings: &Value, frames: Value) -> Result<Value, String> {
    let frames: Vec<Frame> = serde_json::from_value(frames).map_err(|e| e.to_string())?;
    if frames.len() > 400 || frames.windows(2).any(|p| p[0].ms > p[1].ms) || frames.iter().any(|f| f.ms >= 4000) {
        return Err("Expected up to 400 ordered samples within four seconds".into());
    }
    let mut gesture = Gesture::default();
    for frame in frames {
        if let Some(key) = gesture.sample(settings, frame.ms, frame.levels.as_ref(), false) {
            let action = settings[key].as_str().ok_or("Missing gamepad assignment")?;
            if action != "End" {
                return playback(action, json!({"sent":action}));
            }
            break;
        }
    }
    Ok(json!({"sent":null}))
}

fn handle(request: Request) -> Result<Value, String> {
    let params = request.params;
    match request.method.as_str() {
        "action.run" if matches!(params["action"].as_str(), Some("listen" | "identify")) => {
            Ok(call("settings.get", json!({"action":params["action"]})))
        }
        "simulate" => Ok(call("settings.get", json!({"frames":params["frames"]}))),
        "resume" => {
            let state = &params["state"];
            if let Some(frames) = state.get("frames") {
                return simulate(&params["result"], frames.clone());
            }
            if let Some(sent) = state["sent"].as_str() {
                return Ok(json!({"sent":sent}));
            }
            if let Some(session) = state.get("session") {
                let session: Session = serde_json::from_value(session.clone()).map_err(|e| e.to_string())?;
                return session.listen(false);
            }
            if matches!(state["action"].as_str(), Some("listen" | "identify")) {
                return Session {
                    started: clock()?,
                    settings: params["result"].clone(),
                    gesture: Gesture::default(),
                    count: 0,
                    last: String::new(),
                }
                .listen(state["action"] == "identify");
            }
            Err("Unknown gamepad session".into())
        }
        _ => Err("Unknown gamepad method".into()),
    }
}

export!(handle);
