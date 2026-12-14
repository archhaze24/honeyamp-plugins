use super::*;
use crate::{Controls, actions};
use serde_json::json;

fn defaults() -> Value {
    let manifest: Value = serde_json::from_str(include_str!("../../plugin.json")).unwrap();
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    let mut s = json!({});
    for (key, spec) in manifest["settings"].as_object().unwrap() {
        s[key] = spec["default"].clone();
    }
    s
}

fn press(key: &str, level: u8) -> Levels {
    Levels::from([(key.to_owned(), level)])
}

#[test]
fn assignments_cover_every_control_and_offer_only_implemented_actions() {
    let s = defaults();
    let m: Value = serde_json::from_str(include_str!("../../plugin.json")).unwrap();
    for key in controls() {
        assert!(s[key].is_string());
        if key != "back" {
            assert!(s[format!("with-{key}")].is_string())
        }
        let mut g = Gesture::default();
        g.sample(&s, 0, &Levels::new(), false, true);
        assert_eq!(g.sample(&s, 10, &press(key, 100), false, true).as_deref(), Some(key));
    }
    for (key, spec) in m["settings"].as_object().unwrap() {
        if key == "alphabet" {
            continue;
        }
        if let Some(options) = spec["kind"]["options"].as_array() {
            for name in options.iter().map(|v| v.as_str().unwrap()) {
                assert!(
                    matches!(name, "Type" | "End" | "Off")
                        || actions::transport(name, &s).is_some()
                        || !actions::keys(name, &s).is_empty(),
                    "{name}"
                );
            }
        }
    }
}

fn sequence(s: &Value, frames: &[(u64, &str)]) -> Vec<String> {
    let mut g = Gesture::default();
    let mut out = vec![];
    for &(ms, chord) in frames {
        let levels = chord.split_whitespace().map(|k| (k.into(), 100)).collect();
        if let Some(action) = g.sample(s, ms, &levels, false, false) {
            out.push(action)
        }
    }
    out
}

#[test]
fn taps_holds_and_combinations_do_not_leak_into_each_other() {
    let s = defaults();
    assert_eq!(
        sequence(&s, &[(0, ""), (10, "a"), (50, ""), (60, "a"), (540, "a"), (950, "a"), (999, "")]),
        ["Enter", "Play selection"]
    );
    assert_eq!(
        sequence(
            &s,
            &[
                (0, ""),
                (1, "back"),
                (40, "back a"),
                (75, "back"),
                (100, "back x"),
                (150, "x"),
                (200, ""),
                (240, "back"),
                (270, "")
            ]
        ),
        ["Mark", "Queue", "Palette"]
    );
    assert!(sequence(&s, &[(0, "x"), (500, "x"), (600, ""), (700, "a")]).is_empty());
    assert_eq!(
        sequence(&s, &[(0, ""), (10, "r-down"), (25, "r-down back"), (40, "back"), (60, ""), (80, "x")]),
        ["Volume down", "Toggle"]
    );
    let mut disabled = s;
    disabled["with-x"] = json!("Off");
    assert!(sequence(&disabled, &[(0, ""), (10, "back x"), (25, "back"), (40, "")]).is_empty());
}

#[test]
fn hysteresis_requires_release_and_repeat_never_catches_up() {
    let mut g = Gesture::default();
    let s = defaults();
    for (ms, level, fire) in [
        (0, 0, false),
        (10, 54, false),
        (20, 55, true),
        (499, 45, false),
        (500, 45, true),
        (610, 55, false),
        (630, 100, true),
        (660, 41, false),
        (680, 55, true),
        (2000, 80, true),
        (2001, 80, false),
    ] {
        assert_eq!(g.sample(&s, ms, &press("r-right", level), false, false).is_some(), fire, "at {ms}");
    }
}

#[test]
fn skips_are_opt_in_and_toggles_never_repeat() {
    let mut s = defaults();
    let frames = [(0, ""), (1, "rb"), (481, "rb"), (680, "rb"), (831, "rb"), (940, ""), (990, "x"), (2000, "x")];
    assert_eq!(sequence(&s, &frames), ["Next", "Toggle"]);
    s["repeat"] = json!(true);
    assert_eq!(sequence(&s, &frames), ["Next", "Next", "Next", "Toggle"]);
}

#[test]
fn text_cycles_only_until_timeout_and_rejection_drops_the_replacement() {
    let s = defaults();
    let mut c = Controls::default();
    let mut sample = |ms, key| c.sample(&s, ms, &press(key, 100), false);
    sample(0, "");
    sample(10, "ls");
    sample(50, "");
    assert_eq!(sample(100, "up").unwrap()["$call"]["params"], json!({"text":"a"}));
    sample(130, "");
    assert_eq!(sample(160, "up").unwrap()["$call"]["params"], json!({"key":"backspace"}));
    assert!(c.accepted(false).is_none());
    assert!(c.keyboard.is_none());
    assert!(c.sample(&s, 200, &press("up", 100), false).is_none());
    let mut k = actions::Keyboard::new(&s);
    k.press("lt", 0, &s);
    k.press("rt", 2, &s);
    assert_eq!(k.press("a", 10, &s)[0], json!({"text":"Р"}));
    assert_eq!(k.press("a", 25, &s)[1], json!({"text":"С"}));
    assert_eq!(k.press("a", 900, &s)[0], json!({"text":"Р"}));
}

#[test]
fn shortcut_boundaries_and_acceptance() {
    let mut s = defaults();
    s["with-a"] = json!("Shortcut 1");
    s["shortcut-1"] = json!("ctrl+shift+enter g q");
    let mut c = Controls::default();
    c.sample(&s, 0, &Levels::new(), false);
    let params = c.sample(&s, 25, &Levels::from([("back".into(), 100), ("a".into(), 100)]), false).unwrap();
    assert_eq!(params["$call"]["params"], json!({"key":"enter","control":true,"shift":true}));
    assert_eq!(c.accepted(true).unwrap()["$call"]["params"], json!({"key":"g"}));
    assert!(c.accepted(false).is_none());
    assert!(c.accepted(true).is_none());
    for bad in ["g bogus+q", "a b c d e", "shift+"] {
        s["shortcut-1"] = json!(bad);
        assert!(actions::keys("Shortcut 1", &s).is_empty());
    }
}

#[test]
fn simulation_cannot_send_keys_or_repeat_a_held_control_after_reconnect() {
    let s = defaults();
    for frames in [
        json!([{"ms":0,"levels":{}},{"ms":1,"levels":{"x":0}},{"ms":10,"levels":null},{"ms":20,"levels":{"x":100}}]),
        json!([{"ms":0,"levels":{}},{"ms":30,"levels":{"right":100}}]),
    ] {
        assert_eq!(crate::simulate(&s, frames).unwrap(), json!({"sent":null}));
    }
    assert!(crate::simulate(&s, json!([{"ms":4000}])).is_err());
    assert!(crate::simulate(&s, json!([{"ms":55},{"ms":10}])).is_err());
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
