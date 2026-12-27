//! The player may kill a busy session without sending action.cancel. A small
//! supervisor watches the session pipe, asks korg to stop on EOF and reaps it.
use super::Settings;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize)]
pub struct Task {
    action: String,
    dir: PathBuf,
    config: Settings,
    #[serde(default)]
    selection: Value,
    #[serde(default)]
    track: Value,
}

pub struct Client {
    child: Child,
    dir: PathBuf,
}

fn pending(progress: Value) -> Value {
    json!({"progress":progress,"next_ms":120})
}

fn spawn_background(command: &mut Command) -> io::Result<Child> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.stderr(Stdio::null()).spawn()
}

impl Client {
    pub fn start(task: Task) -> Result<Self, String> {
        let mut line = serde_json::to_vec(&task).map_err(|e| e.to_string())?;
        line.push(b'\n');
        let mut worker = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        let mut child = spawn_background(worker.arg("--worker").stdin(Stdio::piped()).stdout(Stdio::piped()))
            .map_err(|e| format!("Cannot start korg worker: {e}"))?;
        child.stdin.as_mut().unwrap().write_all(&line).map_err(|e| e.to_string())?;
        Ok(Self { child, dir: task.dir })
    }

    pub fn tick(&mut self) -> Result<Value, String> {
        if self.child.try_wait().map_err(|e| e.to_string())?.is_some() {
            let result: Value = serde_json::from_reader(self.child.stdout.take().ok_or("Worker already finished.")?)
                .map_err(|_| "korg worker stopped unexpectedly. Check the folders before restarting.")?;
            if let Some(error) = result["error"].as_str() {
                return Err(error.to_owned());
            }
            return Ok(result);
        }
        let view = latest(&self.dir).unwrap_or_default();
        if view["worker"] == self.child.id() && view["progress"].is_object() {
            Ok(pending(view["progress"].clone()))
        } else {
            Ok(pending(json!({"message":"Starting korg"})))
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.child.stdin.take();
        // Keep the host's 150 ms cancellation deadline even during an encode.
        let _ = self.child.try_wait();
    }
}

fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(bytes)?;
    tmp.persist(path)?;
    Ok(())
}

fn latest(dir: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(dir.join("job.json")).ok()?).ok()
}

fn lock(dir: &Path) -> Result<Option<File>, String> {
    try_lock(&dir.join("worker.lock"))
}

fn try_lock(path: &Path) -> Result<Option<File>, String> {
    let f = File::options().create(true).write(true).truncate(false).open(path).map_err(|e| e.to_string())?;
    match f.try_lock() {
        Ok(()) => Ok(Some(f)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

// The worker can die while korg still owns the machine directory. Do not
// overwrite its job record or send a cancellation to a stale snapshot.
fn machine_busy(dir: &Path) -> Result<bool, String> {
    let path = dir.join("machine/job.lock");
    Ok(path.try_exists().map_err(|e| e.to_string())? && try_lock(&path)?.is_none())
}

pub fn inspect(dir: &Path, cancel: bool) -> Result<Value, String> {
    let idle = lock(dir)?;
    if idle.is_some() && machine_busy(dir)? {
        let machine = dir.join("machine");
        let retry = "korg is busy. Run :plugin honeyamp.korg status in the player again before retrying.";
        let snapshot = read_status(&machine).ok_or(retry)?;
        if snapshot["version"] != 1 || snapshot["status"] != "running" {
            return Err(retry.into());
        }
        if cancel {
            let id = snapshot["id"].as_str().filter(|s| !s.is_empty()).ok_or(retry)?;
            atomic(&machine.join("cancel"), id.as_bytes()).map_err(|e| e.to_string())?;
            return Ok(json!({"message":"Cancellation requested."}));
        }
        return Ok(json!({"message":"korg is still running. Wait or use :plugin honeyamp.korg cancel."}));
    }
    let Some(view) = latest(dir) else {
        return Ok(json!({"message":"No korg jobs yet."}));
    };
    if view["progress"].is_object() {
        if idle.is_some() {
            // Only recover a terminal snapshot observed by this import. A
            // previous job may have left status.json in the same profile.
            if let Some(id) = view["import"].as_str()
                && let Some(s) = read_status(&dir.join("machine"))
                && s["version"] == 1
                && s["id"] == id
            {
                match s["status"].as_str() {
                    Some("cancelled") => {
                        return Err("Cancelled. Resume in the player with :plugin honeyamp.korg run.".into());
                    }
                    Some("failed") => {
                        if let Some(error) = s["error"].as_str().filter(|e| !e.is_empty()) {
                            return Err(clean(error, 180));
                        }
                    }
                    Some("done") => {
                        let result = if view["replace_source"] == true {
                            replaced_message(&s)
                        } else {
                            "Import finished".to_owned()
                        };
                        return Ok(json!({"message":format!("{result}. Run :rescan-library in the player.")}));
                    }
                    _ => {}
                }
            }
            return Err("korg stopped without a result. Check the folders before restarting.".into());
        }
        if cancel {
            let id = view["id"].as_str().ok_or("Invalid job ID.")?;
            atomic(&dir.join("stop"), id.as_bytes()).map_err(|e| e.to_string())?;
            return Ok(json!({"message":"Cancellation requested. korg will finish the current operation."}));
        }
        return Ok(json!({"message":view["progress"]["message"]}));
    }
    if let Some(error) = view["result"]["error"].as_str() {
        return Err(error.into());
    }
    // A status request must never repeat an earlier rescan.
    Ok(json!({"message":view["result"]["message"].as_str().ok_or("Missing korg result.")?}))
}

static CLOSED: AtomicBool = AtomicBool::new(false);

pub fn worker() -> io::Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let task: Task = serde_json::from_str(&line)?;
    std::thread::spawn(|| {
        let _ = io::stdin().read(&mut [0]);
        CLOSED.store(true, Ordering::Release);
    });
    let result = supervise(task).unwrap_or_else(|e| json!({"error":clean(&e,180)}));
    serde_json::to_writer(io::stdout(), &result)?;
    Ok(())
}

fn clean(s: &str, len: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(len).collect()
}

fn supervise(task: Task) -> Result<Value, String> {
    let _guard = lock(&task.dir)?.ok_or("korg is busy. Check progress or cancel the current job.")?;
    if machine_busy(&task.dir)? {
        return Err("korg is still running. Wait or use :plugin honeyamp.korg cancel.".into());
    }
    let run = Run {
        task: &task,
        id: format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()
        ),
    };
    run.progress("Starting korg", 0, None, None)?;
    let result = run.execute().unwrap_or_else(|e| json!({"error":clean(&e,180)}));
    run.publish(json!({"result":result}))?;
    Ok(result)
}

fn read_status(dir: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(dir.join("status.json")).ok()?).ok()
}

struct Run<'a> {
    task: &'a Task,
    id: String,
}

impl Run<'_> {
    fn publish(&self, mut view: Value) -> Result<(), String> {
        view["worker"] = json!(std::process::id());
        view["id"] = json!(self.id);
        atomic(&self.task.dir.join("job.json"), view.to_string().as_bytes()).map_err(|e| e.to_string())
    }

    fn progress(&self, message: &str, done: u64, total: Option<u64>, import: Option<&str>) -> Result<(), String> {
        self.publish(json!({
            "progress":{"message":clean(message,64),"done":done,"total":total},
            "import":import,
            "replace_source":self.task.action == "run" && self.task.config.cd_quality
        }))
    }

    fn stopping(&self) -> bool {
        CLOSED.load(Ordering::Acquire) || fs::read_to_string(self.task.dir.join("stop")).is_ok_and(|s| s == self.id)
    }

    fn execute(&self) -> Result<Value, String> {
        let t = self.task;
        let home = t.config.home()?;
        let dir = t.dir.join("machine");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        if t.action == "lyrics" {
            if !t.config.online {
                return Err("Turn on 'Allow korg lyrics requests' in the korg plugin settings.".into());
            }
            let paths = selected(&t.selection)?;
            let mut saved = 0;
            let mut kept = 0;
            let mut missing = 0;
            let total = paths.len() as u64;
            for (i, path) in paths.iter().enumerate() {
                if self.stopping() {
                    return Err("Cancelled.".into());
                }
                self.progress(&format!("Lyrics {}/{total}", i + 1), i as u64, Some(total), None)?;
                // Avoid starting korg for each track that already has lyrics.
                if path.with_extension("lrc").symlink_metadata().is_ok() {
                    kept += 1;
                    continue;
                }
                let tags = tags(path)?;
                let cmd = t.config.command(&home, &dir, "lyrics", &tags)?;
                let s = self.invoke(&dir, cmd)?;
                if s["fetch"]["track"].as_str().map(Path::new) != Some(path.as_path()) {
                    return Err("korg reported a different file. Check the korg version.".into());
                }
                match s["fetch"]["outcome"].as_str() {
                    Some("saved") => saved += 1,
                    Some("kept") => kept += 1,
                    Some("unavailable") => missing += 1,
                    _ => return Err("Unexpected korg lyrics result.".into()),
                }
            }
            return Ok(
                json!({"message":format!("Lyrics: {saved} saved, {kept} kept, {missing} unavailable"),"rescan":saved>0}),
            );
        }
        let cmd = t.config.command(&home, &dir, &t.action, &t.track)?;
        let s = self.invoke(&dir, cmd)?;
        let message = result_message(&s, &t.action, t.config.cd_quality)?;
        let rescan = t.action == "run" || s["fetch"]["saved"].as_u64().unwrap_or(0) > 0;
        Ok(json!({"message":message,"rescan":rescan}))
    }

    fn invoke(&self, dir: &Path, mut cmd: Command) -> Result<Value, String> {
        if self.stopping() {
            return Err("Cancelled.".into());
        }
        let old = read_status(dir).unwrap_or_default()["id"].take();
        let mut child = spawn_background(cmd.stdin(Stdio::null()).stdout(Stdio::null()))
            .map_err(|e| format!("Cannot start korg: {e}"))?;
        let mut last = Value::Null;
        let started = Instant::now();
        let mut initialized = false;
        let mut cancelled = false;
        loop {
            let exit = child.try_wait().map_err(|e| e.to_string())?;
            let s = read_status(dir).unwrap_or_default();
            if s["version"] == 1
                && s["pid"] == child.id()
                && s["id"] != old
                && let Some(id) = s["id"].as_str()
            {
                initialized = true;
                if let Some(code) = exit {
                    return match s["status"].as_str() {
                        Some("done") if code.success() => Ok(s),
                        Some("cancelled") if self.task.action == "run" => {
                            Err("Cancelled. Resume in the player with :plugin honeyamp.korg run.".into())
                        }
                        Some("cancelled") => Err("Cancelled. Run the action again to continue.".into()),
                        _ => Err(s["error"]
                            .as_str()
                            .filter(|e| !e.is_empty())
                            .unwrap_or("korg stopped without a result.")
                            .into()),
                    };
                }
                let import = (self.task.action == "run").then_some(id);
                if !cancelled && self.stopping() {
                    cancelled = atomic(&dir.join("cancel"), id.as_bytes()).is_ok();
                    if cancelled {
                        let _ = self.progress("Waiting for korg to stop", 0, None, import);
                    }
                }
                if !cancelled && s != last && self.task.action != "lyrics" {
                    let (msg, done, total) = progress(&s, self.task.config.full && self.task.action == "run");
                    // Continue supervising even if the profile fills up.
                    let _ = self.progress(msg, done, total, import);
                    last = s;
                }
            } else if exit.is_some() {
                if self.task.config.cd_quality && matches!(self.task.action.as_str(), "preview" | "run") {
                    return Err("No result. Check running jobs and look for --cd-quality in korg run --help.".into());
                }
                return Err("No new korg result. Check --machine-v1, fetch --file and running jobs.".into());
            } else if !initialized && started.elapsed() > Duration::from_secs(10) {
                // Machine v1 writes its first snapshot before touching music.
                let _ = child.kill();
                let _ = child.wait();
                return Err("korg did not start machine mode within 10 seconds.".into());
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

fn replaced_message(s: &Value) -> String {
    match s["cd_flacs"].as_u64() {
        Some(n) => format!("Source FLACs replaced: {n}"),
        None => "Number of replaced source FLACs unavailable".to_owned(),
    }
}

fn result_message(s: &Value, action: &str, cd_quality: bool) -> Result<String, String> {
    let mut parts = Vec::new();
    let count;
    if cd_quality && matches!(action, "preview" | "run") {
        count = if action == "preview" {
            let n = s["cd_flacs"].as_u64().ok_or("Missing source FLAC count. Check korg run --cd-quality support.")?;
            format!("Source FLACs to convert: {n}")
        } else {
            // invoke only returns a completed job. A cancelled conversion can have a partial count.
            replaced_message(s)
        };
        parts.push(count.as_str());
    }
    for key in ["plan", "message", "warning"] {
        if let Some(text) = s[key].as_str()
            && !text.is_empty()
            && !parts.contains(&text)
        {
            parts.push(text);
        }
    }
    Ok(clean(&parts.join(" · "), 180))
}

// Machine v1 has no numeric counters for encode progress. The text is
// optional presentation data only. It never decides success or cancellation.
fn progress(snapshot: &Value, full: bool) -> (&str, u64, Option<u64>) {
    let msg = snapshot["message"].as_str().unwrap_or("Working");
    // Count each of the two library scans as one more operation. korg
    // reports their start but has no per-file ReplayGain counters.
    if full && snapshot["event"] == "info" && msg.starts_with("rsgain easy ") {
        let tracks = snapshot["plan"]
            .as_str()
            .and_then(|s| s.rsplit_once("Tracks: "))
            .and_then(|(_, n)| n.parse::<u64>().ok())
            .unwrap_or_default();
        let dest = msg.contains(" -p opus ");
        let label = if dest { "ReplayGain for destination" } else { "ReplayGain for source" };
        return (label, tracks.saturating_add(u64::from(dest)), Some(tracks.saturating_add(2)));
    }
    let (done, total) = fraction(msg).unwrap_or((0, None));
    (msg, done, total.map(|n| n.saturating_add(if full { 2 } else { 0 })))
}

fn fraction(message: &str) -> Option<(u64, Option<u64>)> {
    let value = message
        .strip_prefix("Encoding ")
        .or_else(|| message.strip_prefix("Copying "))
        .or_else(|| message.strip_prefix("Scanning "))?;
    let (done, total) = value.split_once('/')?;
    let (done, total) = (done.parse().ok()?, total.parse().ok()?);
    (total > 0 && done <= total).then_some((done, Some(total)))
}

fn selected(selection: &Value) -> Result<Vec<PathBuf>, String> {
    let tracks = selection["tracks"].as_array().filter(|v| !v.is_empty()).ok_or("Select a local track or album.")?;
    match selection["kind"].as_str() {
        Some("track") if tracks.len() == 1 => {}
        Some("album") => {}
        _ => return Err("Select one local track or album.".into()),
    }
    let mut files = std::collections::BTreeSet::new();
    for t in tracks {
        let path = Path::new(t["path"].as_str().ok_or("Missing local path.")?);
        if !path.is_absolute()
            || !path.is_file()
            || path.is_symlink()
            || path.file_name().unwrap_or_default().to_string_lossy().starts_with('.')
        {
            return Err("Select a visible local audio file. Symbolic links are unsupported.".into());
        }
        let ext = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        if !matches!(ext.as_str(), "mp3" | "flac" | "opus") {
            return Err("korg supports FLAC, MP3 and Opus lyrics.".into());
        }
        files.insert(path.canonicalize().map_err(|e| e.to_string())?);
    }
    Ok(files.into_iter().collect())
}

fn tags(path: &Path) -> Result<Value, String> {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;
    let file = lofty::read_from_path(path).map_err(|_| "Cannot read the selected audio file.")?;
    let tag = file.primary_tag().or_else(|| file.first_tag()).ok_or("Missing track tags.")?;
    Ok(json!({"source":"local","title":tag.title(),"artist":tag.artist(),"album":tag.album(),
        "duration_ms":file.properties().duration().as_millis(),"path":path}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn background_child_uses_pipes_without_a_visible_console() {
        use std::ffi::c_void;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleWindow() -> *mut c_void;
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn IsWindowVisible(window: *mut c_void) -> i32;
        }

        const PARENT: &str = "HONEYAMP_KORG_TEST_PARENT_CONSOLE";
        // SAFETY: GetConsoleWindow returns a borrowed handle or null.
        let window = unsafe { GetConsoleWindow() };
        if let Ok(parent) = std::env::var(PARENT) {
            if !window.is_null() {
                // A terminal can already have a hidden window.
                assert_ne!(format!("{window:p}"), parent);
                // SAFETY: The handle belongs to this process's console.
                assert_eq!(unsafe { IsWindowVisible(window) }, 0);
            }
            let mut input = Vec::new();
            io::stdin().read_to_end(&mut input).unwrap();
            assert_eq!(input, b"task");
            return;
        }

        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", "job::tests::background_child_uses_pipes_without_a_visible_console"])
            .env(PARENT, format!("{window:p}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut child = spawn_background(&mut command).unwrap();
        assert!(child.stderr.is_none());
        child.stdin.take().unwrap().write_all(b"task").unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }

    #[test]
    fn preview_counts_source_flacs_even_without_pending_albums() {
        let mut s = json!({"plan":"Albums: 0 · Tracks: 0", "message":"Done"});
        assert!(result_message(&s, "preview", true).is_err());
        assert_eq!(result_message(&s, "run", false).unwrap(), "Albums: 0 · Tracks: 0 · Done");
        assert!(result_message(&s, "run", true).unwrap().starts_with("Number of replaced source FLACs unavailable"));
        for n in [0, 3] {
            s["cd_flacs"] = json!(n);
            assert_eq!(
                result_message(&s, "run", true).unwrap(),
                format!("Source FLACs replaced: {n} · Albums: 0 · Tracks: 0 · Done")
            );
            assert_eq!(result_message(&s, "doctor", true).unwrap(), "Albums: 0 · Tracks: 0 · Done");
            assert_eq!(
                result_message(&s, "preview", true).unwrap(),
                format!("Source FLACs to convert: {n} · Albums: 0 · Tracks: 0 · Done")
            );
        }
    }

    #[test]
    fn progress_accepts_only_valid_counters() {
        let mut s = json!({"event":"info","message":"rsgain easy -m MAX -S /input","plan":"Albums: 1 · Tracks: 4"});
        assert_eq!(progress(&s, true), ("ReplayGain for source", 4, Some(6)));
        s["message"] = json!("rsgain easy -m MAX -S -p opus /output");
        assert_eq!(progress(&s, true), ("ReplayGain for destination", 5, Some(6)));
        s["message"] = json!("Encoding 2/4");
        assert_eq!(progress(&s, true), ("Encoding 2/4", 2, Some(6)));
        assert_eq!(progress(&s, false), ("Encoding 2/4", 2, Some(4)));
        assert_eq!(fraction("Encoding 3/8"), Some((3, Some(8))));
        assert_eq!(fraction("Copying 0/1"), Some((0, Some(1))));
        for s in ["Scanning 1/0", "Encoding 9/8", "My album 1/4", "Encoding 1/x"] {
            assert!(fraction(s).is_none());
        }
        assert!(clean(&"🎵".repeat(90), 64).len() <= 256);
    }

    #[test]
    fn cancellation_and_results_belong_to_one_run_and_profile() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let dir = a.path();
        let guard = lock(dir).unwrap().unwrap();
        assert!(lock(dir).unwrap().is_none());
        let file = dir.join("job.json");
        atomic(&file, br#"{"id":"first","progress":{"message":"Encoding 2/8"}}"#).unwrap();
        assert!(inspect(dir, true).unwrap()["message"].as_str().unwrap().contains("requested"));
        assert_eq!(fs::read_to_string(dir.join("stop")).unwrap(), "first");
        assert!(!b.path().join("stop").exists());
        drop(guard);
        assert!(inspect(dir, false).is_err());
        atomic(&file, br#"{"result":{"message":"Done","rescan":true}}"#).unwrap();
        assert_eq!(inspect(dir, false).unwrap(), json!({"message":"Done"}));
        atomic(&file, br#"{"result":{"error":"No tags"}}"#).unwrap();
        assert_eq!(inspect(dir, false).unwrap_err(), "No tags");
    }

    #[test]
    fn lost_worker_does_not_hide_or_cancel_a_finished_machine_job() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let machine = dir.join("machine");
        fs::create_dir(&machine).unwrap();
        let guard = try_lock(&machine.join("job.lock")).unwrap().unwrap();
        let status = machine.join("status.json");
        atomic(&status, br#"{"version":1,"id":"old","status":"done"}"#).unwrap();
        assert!(inspect(dir, true).is_err());
        let cancel = machine.join("cancel");
        assert!(!cancel.exists());
        atomic(&status, br#"{"version":1,"id":"current","status":"running"}"#).unwrap();
        assert!(inspect(dir, false).unwrap()["message"].as_str().unwrap().contains("still running"));
        assert!(!cancel.exists());
        assert!(inspect(dir, true).is_ok());
        assert_eq!(fs::read_to_string(&cancel).unwrap(), "current");
        drop(guard);
        fs::remove_file(&cancel).unwrap();
        assert!(inspect(dir, true).is_ok());
        assert!(!cancel.exists());
        atomic(&dir.join("job.json"), br#"{"progress":{},"import":"current"}"#).unwrap();
        atomic(&status, br#"{"version":1,"id":"old","status":"done"}"#).unwrap();
        assert!(inspect(dir, false).is_err());
        atomic(&status, br#"{"version":1,"id":"current","status":"done"}"#).unwrap();
        let result = inspect(dir, false).unwrap();
        assert!(result["message"].as_str().unwrap().contains("rescan-library"));
        assert!(result.get("rescan").is_none());
        atomic(&status, br#"{"version":1,"id":"current","status":"done","cd_flacs":2}"#).unwrap();
        assert_eq!(inspect(dir, false).unwrap(), result);
        atomic(&dir.join("job.json"), br#"{"progress":{},"import":"current","replace_source":true}"#).unwrap();
        let recovered = inspect(dir, false).unwrap();
        assert!(recovered["message"].as_str().unwrap().contains("Source FLACs replaced: 2"));
        assert!(recovered.get("rescan").is_none());
        atomic(&status, br#"{"version":1,"id":"current","status":"cancelled","cd_flacs":2}"#).unwrap();
        assert!(inspect(dir, false).unwrap_err().starts_with("Cancelled"));
    }

    #[test]
    fn selection_is_local_and_deduplicated() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Song.FLAC");
        File::create(&p).unwrap();
        let mut v = json!({"kind":"album","tracks":[{"path":p},{"path":p}]});
        assert_eq!(selected(&v).unwrap(), vec![p.canonicalize().unwrap()]);
        v["kind"] = json!("track");
        assert!(selected(&v).is_err());
        for path in ["relative.flac", "/missing/song.flac", "https://example.org/song.flac"] {
            v["tracks"] = json!([{"path":path}]);
            assert!(selected(&v).is_err());
        }
    }
}
