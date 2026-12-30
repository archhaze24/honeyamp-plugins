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
    if key.is_empty() { Levels::new() } else { Levels::from([(key.to_owned(), level)]) }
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
            &[(0, ""), (10, "lb"), (30, ""), (50, "rb"), (70, ""), (90, "back start"), (700, "back start"), (800, "")]
        ),
        ["Previous view", "Next view", "Settings"]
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
    let mut s = defaults();
    s["hold-a"] = json!("Play selection");
    s["with-a"] = json!("Mark");
    s["with-x"] = json!("Queue");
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
        ["Mark", "Queue", "Tab"]
    );
    assert!(sequence(&s, &[(0, "x"), (500, "x"), (600, ""), (700, "a")]).is_empty());
    assert_eq!(
        sequence(&s, &[(0, ""), (10, "down"), (25, "down back"), (40, "back"), (60, ""), (80, "x")]),
        ["Down", "Toggle"]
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
        assert!(g.sample(&s, ms, &press("l-down", level), false, false).is_none());
    }
    assert_eq!(g.sample(&s, 950, &press("l-down", 55), false, false).as_deref(), Some("Down"));
}

#[test]
fn hysteresis_requires_release_and_repeat_never_catches_up() {
    let mut g = Gesture::default();
    let mut s = defaults();
    s["r-right"] = json!("Seek forward");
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
    let frames = [(0, ""), (1, "rt"), (481, "rt"), (680, "rt"), (831, "rt"), (940, ""), (990, "x"), (2000, "x")];
    assert_eq!(sequence(&s, &frames), ["Next", "Toggle"]);
    s["repeat"] = json!(true);
    assert_eq!(sequence(&s, &frames), ["Next", "Next", "Next", "Toggle"]);
}

#[test]
fn text_cycles_only_until_timeout_and_rejection_drops_the_replacement() {
    let mut s = defaults();
    s["ls"] = json!("Type");
    let mut c = Controls::default();
    let field = json!({"editing":true,"focus_id":42});
    c.focus(&field);
    c.sample(&s, 0, &Levels::new(), false);
    c.sample(&s, 20, &press("ls", 100), false);
    c.sample(&s, 40, &Levels::new(), false);
    let first = c.sample(&s, 100, &press("up", 100), false).unwrap();
    assert_eq!(first["$call"]["method"], "input.text");
    assert_eq!(first["$call"]["params"], json!({"focus_id":42,"text":"a"}));
    c.text_result(&json!({"accepted":true,"replace_id":31}));
    c.focus(&field);
    c.sample(&s, 130, &Levels::new(), false);
    let next = c.sample(&s, 160, &press("up", 100), false).unwrap();
    assert_eq!(next["$call"]["params"], json!({"focus_id":42,"text":"b","replace_id":31}));
    c.text_result(&json!({"accepted":false}));
    assert!(c.keys.is_empty());
    c.focus(&field);
    assert!(c.sample(&s, 200, &press("up", 100), false).is_none());
    c.sample(&s, 230, &Levels::new(), false);
    c.sample(&s, 240, &press("ls", 100), false);
    c.sample(&s, 250, &Levels::new(), false);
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
fn typing_requires_explicit_activation_for_each_field() {
    let mut s = defaults();
    s["ls"] = json!("Type");
    let mut c = Controls::default();
    let mut sample = |id, key| {
        c.focus(&json!({"editing":id != 0,"focus_id":id}));
        c.sample(&s, 100, &press(key, 100), false).map(|v| v["$call"]["params"].clone())
    };
    sample(0, "");
    assert!(sample(0, "ls").is_none());
    for key in ["rb", "lb", "start", "y"] {
        sample(1, "");
        assert!(sample(1, key).is_none());
    }
    sample(1, "");
    assert_eq!(sample(1, "up").unwrap(), json!({"key":"up"}));
    sample(1, "");
    sample(1, "ls");
    sample(1, "");
    assert_eq!(sample(1, "up").unwrap(), json!({"focus_id":1,"text":"a"}));
    assert!(sample(2, "up").is_none());
    sample(2, "");
    assert_eq!(sample(2, "up").unwrap(), json!({"key":"up"}));
}

#[test]
fn scrolling_accelerates_at_the_service_poll_rate_and_stops_on_release() {
    let s = defaults();
    for key in ["up", "l-up", "r-up"] {
        let mut g = Gesture::default();
        g.sample(&s, 0, &Levels::new(), false, false);
        let fired: Vec<_> =
            (0..=2000).step_by(20).filter(|&ms| g.sample(&s, ms, &press(key, 100), false, false).is_some()).collect();
        assert_eq!(&fired[..3], &[0, 220, 280]);
        assert_eq!(fired.iter().filter(|&&ms| ms > 1000).count(), 40);
        assert!(g.sample(&s, 4000, &press(key, 100), false, false).is_some());
        assert!(g.sample(&s, 4001, &press(key, 100), false, false).is_none());
        assert!(g.sample(&s, 4020, &Levels::new(), false, false).is_none());
        assert!(g.sample(&s, 4040, &press(key, 100), false, false).is_some());
        assert!(g.sample(&s, 4249, &press(key, 100), false, false).is_none());
    }
}

#[test]
fn rapid_bumper_taps_switch_views_without_waiting_for_an_extra_poll() {
    let s = defaults();
    let mut c = Controls::default();
    let keys: Vec<_> = ["", "rb", "", "lb", ""]
        .iter()
        .enumerate()
        .filter_map(|(i, key)| c.sample(&s, i as u64 * POLL_MS, &press(key, 100), false))
        .map(|v| v["$call"]["params"].clone())
        .collect();
    assert_eq!(keys, [json!({"key":"g"}), json!({"key":"t"}), json!({"key":"g"}), json!({"key":"t","shift":true})]);
}

#[test]
fn start_plays_groups_and_rename_never_requests_a_random_album() {
    let mut settings = defaults();
    settings["y"] = json!("Rename");
    for (button, key) in [("start", json!({"key":"enter","shift":true})), ("y", json!({"key":"f2"}))] {
        let mut controls = Controls::default();
        controls.sample(&settings, 0, &Levels::new(), false);
        let sent = controls.sample(&settings, 25, &press(button, 100), false).unwrap();
        assert_eq!(sent["$call"]["params"], key);
        controls.focus(&json!({"editing":true,"focus_id":42}));
        controls.sample(&settings, 50, &Levels::new(), false);
        assert!(controls.sample(&settings, 75, &press(button, 100), false).is_none());
        assert!(controls.sample(&settings, 100, &Levels::new(), false).is_none());
    }
    let hints = actions::hints(&settings, "xbox");
    assert_eq!(hints["shift+enter"], "start");
    assert_eq!(hints["f2"], "y");
    assert!(hints["r"].is_null());
    assert!(hints["editing"]["shift+enter"].is_null());
    assert!(hints["editing"]["f2"].is_null());
}

#[test]
fn a_field_can_use_a_later_binding_when_the_first_one_is_blocked() {
    let mut s = defaults();
    s["lb"] = json!("Shortcut 1");
    s["shortcut-1"] = json!("shift+enter");
    s["rb"] = json!("Shortcut 2");
    s["shortcut-2"] = json!("alt+f10 shift+w");
    let hints = actions::hints(&s, "xbox");
    assert_eq!(hints["shift+enter"], "start");
    assert_eq!(hints["editing"]["shift+enter"], "lb");
    assert_eq!(hints["alt+f10 shift+w"], "rb");
    assert!(hints["editing"]["alt+f10 shift+w"].is_null());
    assert!(hints["editing"]["space"].is_null());
    assert_eq!(hints["editing"]["up"], "up");
    assert_eq!(hints["editing"]["play-pause"], "x");

    let mut controls = Controls::default();
    controls.focus(&json!({"editing":true,"focus_id":42}));
    controls.sample(&s, 0, &Levels::new(), false);
    let send = controls.sample(&s, 25, &press("lb", 100), false).unwrap();
    assert_eq!(send["$call"]["params"], json!({"key":"enter","shift":true}));
    controls.sample(&s, 50, &Levels::new(), false);
    assert!(controls.sample(&s, 75, &press("rb", 100), false).is_none());
    assert!(controls.keys.is_empty());
}

#[test]
fn older_players_receive_only_the_current_buttons() {
    let hints = actions::hints(&defaults(), "ps");
    let field = actions::active_hints(&hints, &json!({"editing":true}));
    let grid = actions::active_hints(&hints, &json!({"editing":false}));
    for map in [&grid, &field] {
        assert!(map.get("editing").is_none());
        assert_eq!(map["layout"], "ps");
        assert_eq!(map["enter"], "a");
    }
    assert!(field.get("shift+enter").is_none());
    assert_eq!(grid["shift+enter"], "start");
    assert_eq!(actions::active_hints(&hints, &json!({"controller_field_hints":true})), hints);
}

#[test]
fn hints_follow_remaps_and_prefer_direct_buttons() {
    let mut s = defaults();
    let hints = actions::hints(&s, "ps");
    assert_eq!(hints["layout"], "ps");
    assert_eq!(hints["g shift+t"], "lb");
    assert_eq!(hints["up"], "up");
    assert_eq!(hints["f"], "y");
    assert_eq!(hints["home"], "r-left");
    assert_eq!(hints["volume +5"], "with-r-up");
    s["r-left"] = json!("Off");
    s["hold-a"] = json!("Full-screen lyrics");
    s["y"] = json!("Shortcut 1");
    s["shortcut-1"] = json!("shift+ctrl+y");
    let remapped = actions::hints(&s, "xbox");
    assert_eq!(remapped["home"], "with-left");
    assert_eq!(remapped["f"], "hold-a");
    assert_eq!(remapped["ctrl+shift+y"], "y");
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
    c.focus(&json!({"editing":true,"focus_id":5}));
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
    // Let Device initialize SDL first so the Windows test exercises its startup settings.
    #[cfg(not(feature = "virtual-controller"))]
    check_controller_selection();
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

#[cfg(not(feature = "virtual-controller"))]
fn check_controller_selection() {
    use sdl2::sys;
    let mut device = Device::new(&Value::Null).unwrap();
    #[cfg(windows)]
    assert_eq!(sdl2::hint::get("SDL_JOYSTICK_THREAD").as_deref(), Some("1"));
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
        device.opened -= std::time::Duration::from_millis(50);
        let controllers = device.controllers.clone();
        let other = controllers.open(replacement as u32).unwrap();
        let tap = |id, button: Button| {
            let joy = sys::SDL_JoystickFromInstanceID(id as i32);
            assert!(!joy.is_null());
            for state in [1, 0] {
                assert_eq!(sys::SDL_JoystickSetVirtualButton(joy, button as i32, state), 0);
                controllers.update();
            }
        };
        // A busy second device must not defer a tap into a later poll with a different focus.
        for _ in 0..130 {
            tap(other.instance_id(), Button::A);
        }
        tap(first_id, Button::X);
        assert_eq!(device.read(&first).unwrap().unwrap(), press("x", 100));
        assert!(device.read(&first).unwrap().unwrap().is_empty());
        // Two separate taps must not become a Back combination.
        tap(first_id, Button::Back);
        tap(first_id, Button::X);
        assert!(device.read(&first).unwrap().unwrap().is_empty());
        assert_eq!(sys::SDL_JoystickDetachVirtual(replacement), 0);
        assert_eq!(sys::SDL_JoystickDetachVirtual(a), 0);
    }
}
