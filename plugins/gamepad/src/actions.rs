use serde_json::{Value, json};
use std::collections::VecDeque;

pub fn transport(action: &str, s: &Value) -> Option<String> {
    let volume = s["volume"].as_u64().unwrap_or(5).clamp(1, 20);
    let seek = s["seek"].as_u64().unwrap_or(10).clamp(1, 90);
    Some(match action {
        "Toggle" => "play-pause".into(),
        "Next" => "next".into(),
        "Previous" => "previous".into(),
        "Play" => "play".into(),
        "Pause" => "pause".into(),
        "Stop" => "stop".into(),
        "Mute" => "mute".into(),
        "Repeat" => "repeat".into(),
        "Shuffle" => "shuffle".into(),
        "Volume up" => format!("volume +{volume}"),
        "Volume down" => format!("volume -{volume}"),
        "Seek forward" => format!("seek +{seek}"),
        "Seek back" => format!("seek -{seek}"),
        _ => return None,
    })
}

// Parse the whole sequence first. An invalid suffix must not run a partial shortcut.
fn shortcut(text: &str) -> Option<VecDeque<Value>> {
    let mut keys = VecDeque::new();
    for token in text.split_whitespace() {
        if keys.len() >= 4 {
            return None;
        }
        let mut parts = token.split('+');
        let key = parts.next_back()?;
        if key.is_empty() || key.chars().any(char::is_control) || key.len() > 64 {
            return None;
        }
        let mut params = json!({"key":key});
        for part in parts {
            let modifier = match part {
                "shift" => "shift",
                "ctrl" => "control",
                "alt" => "alt",
                "cmd" => "platform",
                "app" => {
                    if cfg!(target_os = "macos") {
                        "platform"
                    } else {
                        "alt"
                    }
                }
                _ => return None,
            };
            params[modifier] = json!(true);
        }
        keys.push_back(params);
    }
    Some(keys)
}

fn binding<'a>(action: &str, settings: &'a Value) -> Option<&'a str> {
    Some(match action {
        "Shortcut 1" => settings["shortcut-1"].as_str().unwrap_or_default(),
        "Shortcut 2" => settings["shortcut-2"].as_str().unwrap_or_default(),
        "Full screen" if cfg!(target_os = "macos") => "cmd+ctrl+f",
        "Enter" => "enter",
        "Escape" => "escape",
        "Tab" => "tab",
        "Previous tab" => "shift+tab",
        "Next view" => "g t",
        "Previous view" => "g shift+t",
        "Full screen" => "f11",
        "Albums" => "g a",
        "Artists" => "g r",
        "Years" => "g y",
        "Genres" => "g n",
        "Recently added" => "g d",
        "Recently played" => "g h",
        "Playlists" => "g s",
        "Go to queue" => "g q",
        "Go to lyrics" => "g l",
        "Full-screen lyrics" => "f",
        "Playing track" => "g shift+p",
        "Left panel" => ", h",
        "Queue panel" => ", l",
        "Selection order" => "shift+space",
        "Left" => "left",
        "Right" => "right",
        "Up" => "up",
        "Down" => "down",
        "Move up" => "shift+up",
        "Move down" => "shift+down",
        "Home" => "home",
        "Bottom" => "end",
        "Page up" => "pageup",
        "Page down" => "pagedown",
        "Mark" => "v",
        "Range" => "shift+v",
        "Queue" => "a",
        "Play next" => "i",
        "Play selection" => "shift+enter",
        "Add to playlist" => "shift+p",
        "Rename" => "f2",
        "Remove" => "delete",
        "Undo" => "u",
        "New playlist" => ", n",
        "Filter" => "/",
        "Settings" => "app+,",
        "Search" => "app+shift+f",
        "Palette" => "app+shift+p",
        "Backspace" => "backspace",
        _ => return None,
    })
}

pub fn keys(action: &str, settings: &Value) -> VecDeque<Value> {
    binding(action, settings).and_then(shortcut).unwrap_or_default()
}

/// Check the entire sequence before sending or advertising its first key.
/// An explicit Shift+Enter shortcut can still add a search result to the queue.
pub fn allowed_in_field(action: &str, keys: &VecDeque<Value>) -> bool {
    !matches!(action, "Play selection" | "Rename")
        && !keys.iter().any(|key| {
            key["control"] != true
                && key["platform"] != true
                && key["alt"] != true
                && key["key"].as_str().is_some_and(|k| k == "space" || k.chars().count() == 1)
        })
}

fn hint_name(action: &str, settings: &Value, keys: &VecDeque<Value>) -> Option<String> {
    if !matches!(action, "Shortcut 1" | "Shortcut 2") {
        return binding(action, settings).map(str::to_owned).or_else(|| transport(action, settings));
    }
    // Match the player's modifier order even if the user wrote shift+ctrl instead.
    let mut name = String::new();
    for key in keys {
        if !name.is_empty() {
            name.push(' ');
        }
        for (flag, prefix) in [("platform", "cmd+"), ("control", "ctrl+"), ("alt", "alt+"), ("shift", "shift+")] {
            if key[flag] == true {
                name.push_str(prefix);
            }
        }
        name.push_str(key["key"].as_str()?);
    }
    (!name.is_empty()).then_some(name)
}

pub fn hints(settings: &Value, layout: &str) -> Value {
    let mut hints = json!({"layout":layout, "editing":{}});
    for prefix in ["", "with-", "hold-"] {
        for key in crate::input::controls() {
            let control = format!("{prefix}{key}");
            let Some(action) = settings[&control].as_str() else { continue };
            let keys = keys(action, settings);
            let Some(name) = hint_name(action, settings, &keys) else { continue };
            if hints.get(&name).is_none() {
                hints[&name] = json!(control);
            }
            if hints["editing"].get(&name).is_none() && allowed_in_field(action, &keys) {
                hints["editing"][name] = json!(control);
            }
        }
    }
    hints
}

/// Older players display one set of bindings until the next press.
pub fn active_hints(hints: &Value, context: &Value) -> Value {
    if context["controller_field_hints"] == true {
        return hints.clone();
    }
    if context["editing"] == true {
        let mut editing = hints["editing"].clone();
        editing["layout"] = hints["layout"].clone();
        return editing;
    }
    let mut general = hints.clone();
    if let Some(map) = general.as_object_mut() {
        map.remove("editing");
    }
    general
}

#[derive(Default)]
pub struct Keyboard {
    page: usize,
    upper: bool,
    last: Option<(usize, usize, u64)>,
    pub replace_id: Option<u64>,
}

const GROUPS: [[&str; 8]; 3] = [
    ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"],
    ["абвг", "деёжз", "ийкл", "мноп", "рсту", "фхцч", "шщъы", "ьэюя"],
    ["123", "456", "789", "0.,", "!?-", "_+@", "/():", "'&#"],
];

impl Keyboard {
    pub fn new(s: &Value) -> Self {
        let page = match s["alphabet"].as_str() {
            Some("Cyrillic") => 1,
            Some("Digits") => 2,
            _ => 0,
        };
        Self { page, ..Self::default() }
    }

    pub fn press(&mut self, button: &str, now: u64, settings: &Value) -> Option<Value> {
        let replace_id = self.replace_id.take();
        let last = self.last.take();
        if let Some(index) = ["up", "right", "down", "left", "a", "b", "x", "y"].iter().position(|k| *k == button) {
            let group = GROUPS[self.page][index];
            let mut params = json!({});
            let mut offset = 0;
            if let Some((old, pos, until)) = last
                && index == old
                && now < until
                && let Some(id) = replace_id
            {
                params["replace_id"] = json!(id);
                offset = (pos + 1) % group.chars().count();
            }
            let ch = group.chars().nth(offset).unwrap();
            let text = if self.upper { ch.to_uppercase().to_string() } else { ch.to_string() };
            params["text"] = json!(text);
            self.last = Some((index, offset, now + settings["typing"].as_u64().unwrap_or(750)));
            Some(params)
        } else {
            match button {
                "lt" => self.page = (self.page + 1) % GROUPS.len(),
                "rt" => self.upper = !self.upper,
                "lb" => return Some(json!({"key":"backspace"})),
                "rb" => return Some(json!({"text":" "})),
                "l-left" => return Some(json!({"key":"left"})),
                "l-right" => return Some(json!({"key":"right"})),
                "start" => return Some(json!({"key":"enter"})),
                "back" => return Some(json!({"key":"escape"})),
                _ => {}
            }
            None
        }
    }
}
