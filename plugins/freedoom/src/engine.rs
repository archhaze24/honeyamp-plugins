use std::{
    ffi::{CString, c_char},
    fs::{self, File},
    io::Read,
    sync::atomic::{AtomicBool, Ordering},
};

use sha2::{Digest, Sha256};
use tempfile::TempDir;

use super::{Frame, Session};

const WAD_BYTES: u64 = 28_787_752;
const SHA256: &str = "487d63ebd8a5aacbeac9a1ddf7c1ff9404440779264e4b362b4710e9b2aa34c9";
static ACTIVE: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn game_open(dir: *const c_char, path: *const c_char, fps: *mut f64, rate: *mut f64) -> bool;
    fn game_step(keys: u16, frame: *mut u16, length: usize, pcm: *mut i16, limit: usize) -> i32;
    fn game_close();
}

pub(super) struct Game {
    _temp: TempDir,
    _dir: CString,
    _path: CString,
    fps: f64,
    rate: f64,
    frame: Vec<u16>,
    pcm: Vec<i16>,
    frames: usize,
    audio_frames: usize,
    peak: u16,
    first: Option<Vec<u16>>,
    changed: bool,
}

fn prepare(path: &str) -> Result<TempDir, String> {
    let invalid = "Choose freedoom2.wad from Ubuntu package freedoom 0.13.0-3.";
    let meta = fs::metadata(path).map_err(|e| format!("Cannot read Freedoom data. {e}"))?;
    if !meta.is_file() || meta.len() != WAD_BYTES {
        return Err(invalid.into());
    }
    let mut bytes = Vec::with_capacity(WAD_BYTES as usize);
    File::open(path).and_then(|f| f.take(WAD_BYTES + 1).read_to_end(&mut bytes)).map_err(|e| e.to_string())?;
    if format!("{:x}", Sha256::digest(&bytes)) != SHA256 {
        return Err(invalid.into());
    }
    // Keep auto-loaded files, engine settings and saves away from the original.
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    fs::write(temp.path().join("freedoom2.wad"), bytes).map_err(|e| e.to_string())?;
    Ok(temp)
}

impl Game {
    pub(super) fn open(path: &str) -> Result<Self, String> {
        let temp = prepare(path)?;
        let dir = CString::new(temp.path().as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
        let path = CString::new(temp.path().join("freedoom2.wad").as_os_str().as_encoded_bytes())
            .map_err(|e| e.to_string())?;
        // Claim the process-global core before constructing a value that runs game_close.
        if ACTIVE.swap(true, Ordering::AcqRel) {
            return Err("Freedoom is already running.".into());
        }
        let (mut fps, mut rate) = (0., 0.);
        // SAFETY: the two C strings stay alive until game_close. libretro is synchronous.
        if !unsafe { game_open(dir.as_ptr(), path.as_ptr(), &mut fps, &mut rate) } {
            ACTIVE.store(false, Ordering::Release);
            return Err("PrBoom could not load Freedoom.".into());
        }
        let game = Self {
            _temp: temp,
            _dir: dir,
            _path: path,
            fps,
            rate,
            frame: vec![0; 320 * 200],
            pcm: vec![0; 8192],
            frames: 0,
            audio_frames: 0,
            peak: 0,
            first: None,
            changed: false,
        };
        if fps != 60.0 || rate != 44100.0 {
            return Err(format!(
                "PrBoom reported {fps} fps and {rate} Hz. Rebuild with the engine in the README for 60 fps and 44100 Hz."
            ));
        }
        // The native host may kill a cancelled job without running destructors.
        // The loaded core keeps its own open file on Linux.
        #[cfg(target_os = "linux")]
        fs::remove_file(game._temp.path().join("freedoom2.wad")).map_err(|e| e.to_string())?;
        Ok(game)
    }
}

impl Session for Game {
    fn step(&mut self, buttons: u16) -> Result<Option<Frame<'_>>, String> {
        // SAFETY: bridge.c checks both slice lengths and borrows only during retro_run.
        let n = unsafe {
            game_step(buttons, self.frame.as_mut_ptr(), self.frame.len(), self.pcm.as_mut_ptr(), self.pcm.len())
        };
        if n == -2 {
            return Ok(None);
        }
        if n != 735 * 2 {
            return Err("PrBoom returned an invalid frame.".into());
        }
        let pcm = &self.pcm[..n as usize];
        self.peak = self.peak.max(pcm.iter().map(|x| x.unsigned_abs()).max().unwrap_or_default());
        self.audio_frames += pcm.len() / 2;
        self.frames += 1;
        self.changed |= self.first.get_or_insert_with(|| self.frame.clone()) != &self.frame;
        Ok(Some(Frame { pixels: &self.frame, samples: pcm }))
    }

    fn report(&self) -> Result<String, String> {
        if self.peak == 0 || !self.changed {
            return Err("PrBoom produced silent audio or a still image.".into());
        }
        Ok(format!(
            "Freedoom test passed. {} frames at 320x200, {} fps. {} stereo frames at {} Hz.",
            self.frames, self.fps, self.audio_frames, self.rate
        ))
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        // SAFETY: this is the only active core and no callback is running.
        unsafe { game_close() };
        ACTIVE.store(false, Ordering::Release);
    }
}

#[test]
fn reject_wrong_data_before_loading() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let path = file.path().to_str().unwrap();
    assert!(prepare(path).is_err());
    file.as_file().set_len(WAD_BYTES).unwrap();
    assert!(prepare(path).is_err());
}

#[test]
#[ignore = "requires FREEDOOM_WAD"]
fn menu_changes_the_frame() {
    let path = std::env::var("FREEDOOM_WAD").unwrap();
    let capture = |buttons| {
        let mut game = Game::open(&path).unwrap();
        for _ in 0..10 {
            game.step(0).unwrap();
        }
        let before = game.frame.clone();
        for i in 0..18 {
            game.step(if i < 3 { buttons } else { 0 }).unwrap();
        }
        (before, game.frame.clone())
    };
    let idle = capture(0);
    let menu = capture(1 << 3);
    assert!(idle.0 == menu.0);
    assert!(idle.1 != menu.1);
}
