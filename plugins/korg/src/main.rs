use honeyamp_plugin_sdk::{Request, Value, run_session};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

mod job;
#[cfg(test)]
mod tests;

#[derive(Deserialize, Serialize)]
struct Settings {
    binary: String,
    home: String,
    source: String,
    destination: String,
    lyrics: String,
    online: bool,
    full: bool,
    #[serde(default, rename = "cd-quality")]
    cd_quality: bool,
    bitrate: u16,
    jobs: u8,
}

fn path(home: &Path, raw: &str, name: &str) -> Result<PathBuf, String> {
    let p = raw.strip_prefix("~/").map_or_else(|| PathBuf::from(raw), |s| home.join(s));
    if !p.is_absolute() || p.components().any(|c| c == std::path::Component::ParentDir) {
        return Err(format!("Set {name} in the korg plugin settings. Use an absolute path or start it with ~/"));
    }
    Ok(p)
}

impl Settings {
    fn home(&self) -> Result<PathBuf, String> {
        if self.home.is_empty() {
            return std::env::home_dir()
                .filter(|p| p.is_absolute())
                .ok_or("Set Home folder in the korg plugin settings.".into());
        }
        let home = PathBuf::from(&self.home);
        if !home.is_absolute() || !home.is_dir() {
            return Err("Choose an existing absolute Home folder.".into());
        }
        Ok(home)
    }

    fn command(&self, home: &Path, dir: &Path, action: &str, track: &Value) -> Result<Command, String> {
        // The manifest is shared by all platforms. Only adapt the Cargo default.
        let executable =
            if cfg!(windows) && self.binary == "~/.cargo/bin/korg" { "~/.cargo/bin/korg.exe" } else { &self.binary };
        let binary = path(home, executable, "korg executable")?;
        if !binary.is_file() {
            return Err("korg executable missing. Check the path in the korg plugin settings.".into());
        }
        let mut cmd = Command::new(&binary);
        cmd.env_clear().env("HOME", home).env("TMPDIR", dir);
        #[cfg(windows)]
        {
            let root = std::env::var_os("SystemRoot").ok_or("Missing SystemRoot.")?;
            let tools = binary.parent().ok_or("Missing korg folder.")?;
            let paths = std::env::join_paths([tools, &Path::new(&root).join("System32")])
                .map_err(|_| "Invalid korg folder.")?;
            cmd.env("SystemRoot", root).env("PATH", paths).env("TEMP", dir).env("TMP", dir).env("USERPROFILE", home);
        }
        #[cfg(not(windows))]
        cmd.env("PATH", "/opt/homebrew/bin:/usr/local/bin:/home/linuxbrew/.linuxbrew/bin:/usr/bin:/bin");
        cmd.arg("--machine-v1").arg(dir);
        match action {
            "doctor" => {
                cmd.arg("doctor");
            }
            "preview" | "run" => {
                let source = path(home, &self.source, "Source folder")?;
                let dest = path(home, &self.destination, "Destination folder")?;
                if !source.is_dir() || !dest.is_dir() {
                    return Err("Choose existing source and destination folders.".into());
                }
                if self.cd_quality {
                    let skip = if self.full { "lyrics" } else { "covers,lyrics,gain" };
                    cmd.args(["run", "--cd-quality", "--skip", skip]);
                } else if self.full {
                    cmd.args(["run", "--skip", "lyrics"]);
                } else {
                    cmd.arg("encode");
                }
                cmd.arg("--source")
                    .arg(source)
                    .arg("--dest")
                    .arg(dest)
                    .arg("--bitrate")
                    .arg(self.bitrate.to_string())
                    .arg("--jobs")
                    .arg(self.jobs.to_string());
                if action == "preview" {
                    cmd.arg("--dry-run");
                }
            }
            "track" | "album" | "lyrics" => {
                if !self.online {
                    return Err("Turn on 'Allow korg lyrics requests' in the korg plugin settings.".into());
                }
                if track["source"] != "local" {
                    return Err("Play a local track first.".into());
                }
                cmd.arg("fetch").arg("--root");
                if action == "lyrics" {
                    let file = Path::new(track["path"].as_str().ok_or("Missing selected file.")?);
                    cmd.arg(file.parent().ok_or("Missing track folder.")?).arg("--file").arg(file);
                } else {
                    let root = if self.lyrics.is_empty() { &self.destination } else { &self.lyrics };
                    let root = path(home, root, "Lyrics folder")?;
                    if !root.is_dir() {
                        return Err("Choose an existing Lyrics folder.".into());
                    }
                    cmd.arg(root);
                }
                for key in ["title", "artist", "album"] {
                    let tag = track[key]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(|| format!("Missing {key} tag."))?;
                    cmd.arg(format!("--{key}={tag}"));
                }
                let ms = track["duration_ms"].as_u64().filter(|n| *n > 0).ok_or("Missing track duration.")?;
                cmd.arg(format!("--duration-ms={ms}"));
                if action == "album" {
                    cmd.arg("--whole-album");
                }
            }
            _ => return Err("Unknown korg action.".into()),
        }
        Ok(cmd)
    }
}

#[derive(Default)]
struct Session {
    job: Option<job::Client>,
}

impl Session {
    fn handle(&mut self, request: Request) -> Result<Value, String> {
        let p = request.params;
        if matches!(request.method.as_str(), "action.run" | "action.tick")
            && matches!(p["action"].as_str(), Some("track" | "album" | "lyrics"))
            && p["context"]["network_allowed"] != true
        {
            self.job.take();
            return Err("Turn on network access in honeyamp before fetching lyrics.".into());
        }
        match request.method.as_str() {
            "action.run" => {
                let action = p["action"].as_str().ok_or("Missing action.")?;
                let dir = p["context"]["data_dir"]
                    .as_str()
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .ok_or("korg needs a player profile folder.")?;
                if matches!(action, "status" | "cancel") {
                    return job::inspect(&dir, action == "cancel");
                }
                let mut state = json!({"action":action,"dir":dir});
                match action {
                    "track" | "album" => {
                        return Ok(json!({"$call":{"method":"player.state","params":{},"state":state}}));
                    }
                    "lyrics" => state["selection"] = p["context"]["selection"].clone(),
                    "run" | "preview" | "doctor" => {}
                    _ => return Err("Unknown korg action.".into()),
                }
                Ok(settings(state))
            }
            "resume" => {
                let mut state = p["state"].clone();
                if matches!(state["action"].as_str(), Some("track" | "album")) && state.get("track").is_none() {
                    if !p["result"]["external"].is_null() {
                        return Err("Play a local track first.".into());
                    }
                    state["track"] = p["result"]["current"].clone();
                    return Ok(settings(state));
                }
                state["config"] = p["result"].clone();
                self.job = Some(job::Client::start(serde_json::from_value(state).map_err(|e| e.to_string())?)?);
                self.tick()
            }
            "action.tick" => self.tick(),
            "action.cancel" => {
                self.job.take();
                Ok(json!({}))
            }
            _ => Err("Use a korg action.".into()),
        }
    }

    fn tick(&mut self) -> Result<Value, String> {
        self.job.as_mut().ok_or("No active korg job.")?.tick()
    }
}

fn settings(state: Value) -> Value {
    json!({"$call":{"method":"settings.get","params":{},"state":state}})
}

fn main() -> std::io::Result<()> {
    if std::env::args_os().nth(1).is_some_and(|s| s == "--worker") {
        return job::worker();
    }
    let mut session = Session::default();
    run_session(move |r| session.handle(r))
}
