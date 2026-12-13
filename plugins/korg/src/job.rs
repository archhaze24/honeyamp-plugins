//! Native actions are short-lived. Korg owns the job lock and publishes atomic snapshots.
use serde::Deserialize;
use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct Snapshot {
    version: u8,
    pid: u32,
    id: String,
    status: String,
    message: String,
    plan: String,
    warning: String,
    error: String,
}

fn read(dir: &Path) -> Result<Option<Snapshot>, String> {
    let bytes = match fs::read(dir.join("status.json")) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let s: Snapshot = serde_json::from_slice(&bytes).map_err(|_| "Invalid Korg status.")?;
    if s.version != 1 || s.id.is_empty() || !matches!(s.status.as_str(), "running" | "done" | "failed" | "cancelled") {
        return Err("Unsupported Korg status.".into());
    }
    Ok(Some(s))
}

fn busy(dir: &Path) -> Result<bool, String> {
    let file = match File::options().write(true).open(dir.join("job.lock")) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.to_string()),
    };
    match file.try_lock() {
        Ok(()) => Ok(false),
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(e) => Err(e.to_string()),
    }
}

fn describe(s: Snapshot) -> String {
    let label = match s.status.as_str() {
        "running" => "Running",
        "cancelled" => "Cancelled",
        "done" => "Done",
        _ => "Failed",
    };
    let mut parts = vec![label.to_owned(), s.error, s.plan, s.message, s.warning];
    parts.retain(|p| !p.is_empty());
    parts.join(" · ").chars().filter(|c| !c.is_control()).take(180).collect()
}

pub fn inspect(dir: &Path, cancel: bool) -> Result<String, String> {
    let Some(s) = read(dir)? else {
        return Ok("No Korg jobs yet.".into());
    };
    if s.status == "running" {
        if !busy(dir)? {
            // The final snapshot can have replaced the running one between reads.
            if let Some(last) = read(dir)?
                && (last.status != "running" || last.id != s.id)
            {
                return Ok(describe(last));
            }
            return Err("Korg stopped without a result. Check the folders before restarting.".into());
        }
        let marker = dir.join("cancel");
        if cancel {
            let tmp = dir.join(format!("cancel-{}", std::process::id()));
            use std::io::Write;
            let mut file = File::create_new(&tmp).map_err(|e| e.to_string())?;
            file.write_all(s.id.as_bytes()).map_err(|e| e.to_string())?;
            drop(file);
            fs::rename(tmp, &marker).map_err(|e| e.to_string())?;
        }
        if cancel || fs::read_to_string(marker).is_ok_and(|id| id == s.id) {
            return Ok("Cancellation requested. Check Korg progress after the current operation.".into());
        }
    }
    Ok(describe(s))
}

pub fn start(dir: &Path, mut cmd: Command) -> Result<String, String> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    if let Err(e) = builder.create(dir)
        && e.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(e.to_string());
    }
    if dir.is_symlink() || !dir.is_dir() {
        return Err("Expected a private Korg job directory.".into());
    }
    if busy(dir)? {
        return Err("Korg is busy. Use Show Korg progress or Cancel Korg job.".into());
    }
    // A previous interrupted or incompatible job must not prevent recovery.
    let old = read(dir).ok().flatten().map(|s| s.id);
    // No inherited protocol pipes. The OS releases the lock even after a crash.
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Cannot start Korg: {e}"))?;
    let start = Instant::now();
    loop {
        let exit = child.try_wait().map_err(|e| e.to_string())?;
        if let Ok(Some(s)) = read(dir)
            && s.pid == child.id()
            && Some(&s.id) != old.as_ref()
        {
            if s.status != "running" {
                return Ok(describe(s));
            }
            if exit.is_some() {
                return Err("Korg exited without a result.".into());
            }
            if start.elapsed() >= Duration::from_millis(250) {
                return Ok(format!("{} · Use Show Korg progress.", describe(s)));
            }
        } else if exit.is_some() {
            return Err("Korg could not start. Check --machine-v1 support and running jobs.".into());
        }
        if start.elapsed() >= Duration::from_secs(2) {
            return Err("Still waiting for Korg. Check progress before restarting.".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
