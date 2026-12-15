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
            assert_eq!(spec["kind"]["options"], m["settings"]["a"]["kind"]["options"], "{key}");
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
fn view_and_window_controls_are_distinct_from_focus_and_lyrics() {
    let s = defaults();
    assert_eq!(
        sequence(
            &s,
            &[
                (0, ""),
                (10, "back lb"),
                (30, "back"),
                (50, "back rb"),
                (70, "back"),
                (90, "back start"),
                (700, "back start"),
                (800, "")
            ]
        ),
        ["Previous view", "Next view", "Full screen"]
    );
    let keys = |action| actions::keys(action, &s).into_iter().collect::<Vec<_>>();
    assert_eq!(keys("Previous view"), [json!({"key":"g"}), json!({"key":"t","shift":true})]);
    assert_eq!(keys("Next view"), [json!({"key":"g"}), json!({"key":"t"})]);
    assert_eq!(keys("Previous tab"), [json!({"key":"tab","shift":true})]);
    assert_eq!(keys("Tab"), [json!({"key":"tab"})]);
    assert_eq!(keys("Full-screen lyrics"), [json!({"key":"f"})]);
    if cfg!(target_os = "macos") {
        assert_eq!(keys("Full screen"), [json!({"key":"f","control":true,"platform":true})]);
    } else {
        assert_eq!(keys("Full screen"), [json!({"key":"f11"})]);
    }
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
fn an_axis_in_the_release_band_cannot_arm_a_new_session() {
    let s = defaults();
    let mut g = Gesture::default();
    for (ms, level) in [(0, 50), (100, 60), (600, 100), (700, 42), (800, 55), (900, 41)] {
        assert!(g.sample(&s, ms, &press("r-down", level), false, false).is_none());
    }
    assert_eq!(g.sample(&s, 950, &press("r-down", 55), false, false).as_deref(), Some("Volume down"));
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
    let field = json!({"editing":true,"focus_id":42});
    c.focus(&field, &s);
    c.sample(&s, 0, &Levels::new(), false);
    let first = c.sample(&s, 100, &press("up", 100), false).unwrap();
    assert_eq!(first["$call"]["method"], "input.text");
    assert_eq!(first["$call"]["params"], json!({"focus_id":42,"text":"a"}));
    c.text_result(&json!({"accepted":true,"replace_id":31}));
    c.focus(&field, &s);
    c.sample(&s, 130, &Levels::new(), false);
    let next = c.sample(&s, 160, &press("up", 100), false).unwrap();
    assert_eq!(next["$call"]["params"], json!({"focus_id":42,"text":"b","replace_id":31}));
    c.text_result(&json!({"accepted":false}));
    assert!(c.keys.is_empty());
    c.focus(&field, &s);
    assert!(c.sample(&s, 200, &press("up", 100), false).is_none());
    c.sample(&s, 230, &Levels::new(), false);
    let fresh = c.sample(&s, 260, &press("up", 100), false).unwrap();
    assert_eq!(fresh["$call"]["params"], first["$call"]["params"]);
    let mut k = actions::Keyboard::new(&s);
    k.press("lt", 0, &s);
    k.press("rt", 2, &s);
    assert_eq!(k.press("a", 10, &s).unwrap(), json!({"text":"Р"}));
    k.replace_id = Some(8);
    assert_eq!(k.press("a", 25, &s).unwrap(), json!({"text":"С","replace_id":8}));
    k.replace_id = Some(9);
    assert_eq!(k.press("a", 900, &s).unwrap(), json!({"text":"Р"}));
}

#[test]
fn field_changes_reset_held_controls_and_navigation_override() {
    let s = defaults();
    let mut c = Controls::default();
    let mut sample = |id, key| {
        c.focus(&json!({"editing":id != 0,"focus_id":id}), &s);
        c.sample(&s, 100, &press(key, 100), false).map(|v| v["$call"]["params"].clone())
    };
    sample(1, "");
    assert_eq!(sample(1, "rb").unwrap(), json!({"focus_id":1,"text":" "}));
    assert!(sample(2, "rb").is_none());
    sample(2, "");
    sample(2, "ls");
    sample(2, "");
    assert_eq!(sample(2, "up").unwrap(), json!({"key":"up"}));
    sample(3, "");
    assert_eq!(sample(3, "up").unwrap(), json!({"focus_id":3,"text":"a"}));
    assert!(sample(0, "up").is_none());
    sample(0, "");
    assert_eq!(sample(0, "up").unwrap(), json!({"key":"up"}));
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
    assert_eq!(c.sample(&s, 50, &Levels::new(), false).unwrap()["$call"]["params"], json!({"key":"g"}));
    c.focus(&json!({"editing":true,"focus_id":5}), &s);
    assert!(c.sample(&s, 75, &Levels::new(), false).is_none());
    assert!(c.keys.is_empty());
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
    // Keep SDL initialization on a single test thread.
    #[cfg(not(feature = "virtual-controller"))]
    check_controller_selection();
}

#[cfg(not(feature = "virtual-controller"))]
fn check_controller_selection() {
    use sdl2::sys;
    let mut device = Device::new(&Value::Null).unwrap();
    let existing =
        (0..device.controllers.num_joysticks().unwrap()).filter(|&i| device.controllers.is_game_controller(i)).count();
    if existing > 6 {
        return; // Both test controllers must fit in the eight selectable slots.
    }
    let first = json!({"controller":existing + 1});
    let second = json!({"controller":existing + 2});
    // SAFETY: attach process-local devices and detach in reverse order to keep indices valid.
    unsafe {
        let attach = || {
            let i = sys::SDL_JoystickAttachVirtual(sys::SDL_JoystickType::SDL_JOYSTICK_TYPE_GAMECONTROLLER, 6, 15, 0);
            assert!(i >= 0);
            i
        };
        let a = attach();
        let b = attach();
        assert!(device.read(&first).unwrap().is_none());
        let first_id = device.pad.as_ref().unwrap().instance_id();
        assert!(device.read(&second).unwrap().is_none());
        let second_id = device.pad.as_ref().unwrap().instance_id();
        assert_ne!(first_id, second_id);
        assert_eq!(sys::SDL_JoystickDetachVirtual(b), 0);
        assert!(device.read(&second).unwrap().is_none());
        assert!(!device.connected());
        let replacement = attach();
        assert!(device.read(&second).unwrap().is_none());
        let new_id = device.pad.as_ref().unwrap().instance_id();
        assert_ne!(new_id, second_id);
        assert_ne!(new_id, first_id);
        assert!(device.read(&first).unwrap().is_none());
        assert_eq!(device.pad.as_ref().unwrap().instance_id(), first_id);
        assert_eq!(sys::SDL_JoystickDetachVirtual(replacement), 0);
        assert_eq!(sys::SDL_JoystickDetachVirtual(a), 0);
    }
}
