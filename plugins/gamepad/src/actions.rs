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

pub fn keys(action: &str, settings: &Value) -> VecDeque<Value> {
    if matches!(action, "Shortcut 1" | "Shortcut 2") {
        let slot = if action == "Shortcut 1" { "shortcut-1" } else { "shortcut-2" };
        return settings[slot].as_str().and_then(shortcut).unwrap_or_default();
    }
    let mut keys = VecDeque::new();
    let key = match action {
        "Enter" => "enter",
        "Escape" => "escape",
        "Tab" | "Previous tab" => "tab",
        "Left" => "left",
        "Right" => "right",
        "Up" | "Move up" => "up",
        "Down" | "Move down" => "down",
        "Home" => "home",
        "Bottom" => "end",
        "Page up" => "pageup",
        "Page down" => "pagedown",
        "Mark" | "Range" => "v",
        "Queue" => "a",
        "Play next" => "i",
        "Play selection" | "Add to playlist" => "p",
        "Rename" => "r",
        "Remove" => "delete",
        "Undo" => "u",
        "New playlist" => {
            keys.push_back(json!({"key":","}));
            "n"
        }
        "Playlists" => {
            keys.push_back(json!({"key":"g"}));
            "s"
        }
        "Filter" => "/",
        "Settings" => ",",
        "Search" => "f",
        "Palette" => "p",
        "Backspace" => "backspace",
        _ => return keys,
    };
    let mut params = json!({});
    if matches!(action, "Search" | "Settings" | "Palette") {
        params[if cfg!(target_os = "macos") { "platform" } else { "alt" }] = json!(true);
    }
    if matches!(action, "Previous tab" | "Move up" | "Move down" | "Range" | "Add to playlist" | "Search" | "Palette") {
        params["shift"] = json!(true);
    }
    params["key"] = json!(key);
    keys.push_back(params);
    keys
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
