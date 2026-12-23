//! Controller for isolated GUI tests only. No system input devices are created.
use super::*;
use sdl2::sys;
use std::path::PathBuf;

pub struct Fixture {
    file: PathBuf,
    index: Option<i32>,
    joystick: *mut sys::SDL_Joystick,
}

impl Fixture {
    pub fn index(&self) -> Option<u32> {
        self.index.map(|i| i as u32)
    }

    pub fn new(context: &Value) -> Result<Self, String> {
        Ok(Self {
            file: PathBuf::from(context["data_dir"].as_str().ok_or("Missing test directory")?).join("virtual.json"),
            index: None,
            joystick: std::ptr::null_mut(),
        })
    }

    pub fn update(&mut self) -> Result<(), String> {
        let data = std::fs::read(&self.file).unwrap_or_default();
        let Ok(levels) = serde_json::from_slice::<Levels>(&data) else {
            self.disconnect();
            return Ok(());
        };
        // SAFETY: this test driver owns its SDL reference until disconnect, on the SDL thread.
        unsafe {
            if self.index.is_none() {
                let index =
                    sys::SDL_JoystickAttachVirtual(sys::SDL_JoystickType::SDL_JOYSTICK_TYPE_GAMECONTROLLER, 6, 15, 0);
                if index < 0 {
                    return Err(sdl2::get_error());
                }
                self.index = Some(index);
                self.joystick = sys::SDL_JoystickOpen(index);
                if self.joystick.is_null() {
                    return Err(sdl2::get_error());
                }
            }
            for &(name, button) in BUTTONS {
                sys::SDL_JoystickSetVirtualButton(
                    self.joystick,
                    button as i32,
                    u8::from(levels.get(name).copied().unwrap_or(0) > 0),
                );
            }
            for axis in [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY, Axis::TriggerLeft, Axis::TriggerRight] {
                let v = AXES
                    .iter()
                    .filter(|a| a.1 == axis)
                    .map(|(name, _, sign)| i32::from(levels.get(*name).copied().unwrap_or(0).min(100)) * sign)
                    .sum::<i32>();
                let value = if matches!(axis, Axis::TriggerLeft | Axis::TriggerRight) {
                    v * 65535 / 100 - 32768
                } else {
                    v * 32767 / 100
                };
                sys::SDL_JoystickSetVirtualAxis(self.joystick, axis as i32, value as i16);
            }
        }
        Ok(())
    }

    fn disconnect(&mut self) {
        if let Some(index) = self.index.take() {
            // SAFETY: close our own handle once and detach the process-local joystick.
            unsafe {
                if !self.joystick.is_null() {
                    sys::SDL_JoystickClose(self.joystick);
                }
                sys::SDL_JoystickDetachVirtual(index);
            }
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.disconnect()
    }
}
