use super::*;
use crate::{Request, handle};
use serde_json::json;

fn defaults() -> Value {
    let manifest: Value = serde_json::from_str(include_str!("../../plugin.json")).unwrap();
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    let mut settings = json!({});
    for (key, spec) in manifest["settings"].as_object().unwrap() {
        settings[key] = spec["default"].clone();
    }
    settings
}

fn press(key: &str, value: u8) -> Levels {
    Levels::from([(key.to_owned(), value)])
}

#[test]
fn every_control_has_an_assignment() {
    let settings = defaults();
    let mut keys = std::collections::BTreeSet::new();
    for key in BUTTONS.iter().map(|b| b.0).chain(AXES.iter().map(|a| a.0)) {
        assert!(keys.insert(key));
        assert!(settings[key].is_string());
        let mut gesture = Gesture::default();
        gesture.sample(&settings, 0, Some(&Levels::new()), true);
        assert_eq!(gesture.sample(&settings, 10, Some(&press(key, 100)), true).as_deref(), Some(key));
    }
    assert_eq!(keys.len() + 3, settings.as_object().unwrap().len());
}

#[test]
fn disconnected_and_initially_held_controls_require_neutral() {
    let mut g = Gesture::default();
    let mut s = defaults();
    s["repeat"] = json!(true);
    let held = press("rb", 100);
    assert_eq!(g.sample(&s, 0, Some(&held), false), None);
    assert_eq!(g.sample(&s, 1, Some(&Levels::new()), false), None);
    assert_eq!(g.sample(&s, 2, Some(&held), false).as_deref(), Some("rb"));
    assert_eq!(g.sample(&s, 300, None, false), None);
    assert_eq!(g.sample(&s, 901, Some(&held), false), None);
    assert_eq!(g.sample(&s, 920, Some(&Levels::new()), false), None);
    assert_eq!(g.sample(&s, 930, Some(&held), false).as_deref(), Some("rb"));
}

#[test]
fn axis_hysteresis_repeat_and_broker_round_trip() {
    let mut g = Gesture::default();
    let mut s = defaults();
    s["repeat"] = json!(true);
    for (ms, level, fire) in [
        (0, 0, false),
        (10, 54, false),
        (20, 55, true),
        (619, 49, false),
        (620, 48, true),
        (969, 55, false),
        (970, 100, true),
        (990, 41, false),
        (1000, 55, true),
    ] {
        assert_eq!(g.sample(&s, ms, Some(&press("l-right", level)), false).is_some(), fire, "at {ms}");
        g = serde_json::from_value(json!(g)).unwrap();
    }
}

#[test]
fn chords_do_not_cascade_and_toggle_never_repeats() {
    let mut g = Gesture::default();
    let mut s = defaults();
    s["repeat"] = json!(true);
    g.sample(&s, 0, Some(&press("rt", 100)), false);
    let mut chord = press("a", 100);
    chord.insert("rb".to_owned(), 100);
    assert_eq!(g.sample(&s, 10, Some(&chord), false).as_deref(), Some("a"));
    assert_eq!(g.sample(&s, 900, Some(&chord), false), None);
    assert_eq!(g.sample(&s, 950, Some(&press("rb", 100)), false), None);
}

#[test]
fn replay_uses_settings_and_only_allowed_methods() {
    let mut s = defaults();
    for action in ["Play", "Pause", "Next", "Previous", "Toggle", "Off", "End", "command.run"] {
        s["rt"] = json!(action);
        let params = json!({"frames":[{"ms":0,"levels":{}},{"ms":100,"levels":{"rt":88}}]});
        let first = handle(Request { method: "simulate".into(), params }).unwrap();
        assert_eq!(first["$call"]["method"], "settings.get");
        let params = json!({"state":first["$call"]["state"],"result":s});
        let result = handle(Request { method: "resume".into(), params });
        match action {
            "command.run" => assert!(result.is_err()),
            "Off" | "End" => assert_eq!(result.unwrap(), json!({"sent":null})),
            _ => {
                let call = result.unwrap();
                assert_eq!(call["$call"]["method"], format!("playback.{}", action.to_lowercase()));
                assert_eq!(call["$call"]["params"], json!({}));
            }
        }
    }
}

#[test]
fn bad_time_or_disconnected_input_cannot_trigger_playback() {
    let s = defaults();
    assert!(crate::simulate(&s, json!([{"ms":4000,"levels":{}}])).is_err());
    assert!(crate::simulate(&s, json!([{"ms":12},{"ms":1}])).is_err());
    let frames = json!([{"ms":0,"levels":{}},{"ms":10,"levels":null},{"ms":20,"levels":{"a":100}}]);
    assert_eq!(crate::simulate(&s, frames).unwrap(), json!({"sent":null}));
}

#[test]
fn sdl_virtual_controller_maps_buttons_axes_and_detach() {
    use sdl2::sys;
    let sdl = sdl2::init().unwrap();
    let controllers = sdl.game_controller().unwrap();
    // SDL owns this process-local device. Keep the controller alive while borrowing its joystick.
    unsafe {
        let index = sys::SDL_JoystickAttachVirtual(sys::SDL_JoystickType::SDL_JOYSTICK_TYPE_GAMECONTROLLER, 6, 15, 0);
        assert!(index >= 0);
        let pad = controllers.open(index as u32).unwrap();
        let joy = sys::SDL_JoystickFromInstanceID(pad.instance_id() as i32);
        assert!(!joy.is_null());
        assert_eq!(sys::SDL_JoystickSetVirtualButton(joy, Button::A as i32, 1), 0);
        assert_eq!(sys::SDL_JoystickSetVirtualAxis(joy, Axis::LeftX as i32, i16::MIN), 0);
        controllers.update();
        let values = levels(&pad);
        assert_eq!(values["a"], 100);
        assert_eq!(values["l-left"], 100);
        assert!(!values.contains_key("l-right"));
        assert_eq!(sys::SDL_JoystickDetachVirtual(index), 0);
        assert!(!pad.attached());
    }
}
