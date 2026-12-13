use honeyamp_plugin_sdk::{Request, Value, export};
use serde::Deserialize;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

mod job;
#[cfg(test)]
mod tests;

#[derive(Deserialize)]
struct Settings {
    binary: String,
    home: String,
    source: String,
    destination: String,
    lyrics: String,
    online: bool,
    full: bool,
    bitrate: u16,
    jobs: u8,
}

fn path(home: &Path, raw: &str, name: &str) -> Result<PathBuf, String> {
    let p = raw.strip_prefix("~/").map_or_else(|| PathBuf::from(raw), |s| home.join(s));
    if !p.is_absolute() || p.components().any(|c| c == std::path::Component::ParentDir) {
        return Err(format!("Set {name} in Settings → Korg. Use an absolute path or ~/."));
    }
    Ok(p)
}

impl Settings {
    fn home(&self) -> Result<PathBuf, String> {
        if self.home.is_empty() {
            return std::env::home_dir()
                .filter(|p| p.is_absolute())
                .ok_or("Set Home folder in Settings → Korg.".into());
        }
        let home = PathBuf::from(&self.home);
        if !home.is_absolute() || !home.is_dir() {
            return Err("Choose an existing absolute Home folder.".into());
        }
        Ok(home)
    }

    fn command(&self, home: &Path, dir: &Path, action: &str, track: &Value) -> Result<Command, String> {
        let binary = path(home, &self.binary, "Korg executable")?;
        if !binary.is_file() {
            return Err("Korg executable missing. Check Settings → Korg.".into());
        }
        let mut cmd = Command::new(binary);
        cmd.env_clear()
            .env("HOME", home)
            .env("PATH", "/opt/homebrew/bin:/usr/local/bin:/home/linuxbrew/.linuxbrew/bin:/usr/bin:/bin")
            .env("TMPDIR", dir)
            .arg("--machine-v1")
            .arg(dir);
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
                if self.full {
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
            "track" | "album" => {
                if !self.online {
                    return Err("Enable Allow Korg lyrics requests in Settings → Korg first.".into());
                }
                if track["source"] != "local" {
                    return Err("Play a local track first.".into());
                }
                let root = if self.lyrics.is_empty() { &self.destination } else { &self.lyrics };
                let root = path(home, root, "Lyrics folder")?;
                if !root.is_dir() {
                    return Err("Choose an existing Lyrics folder.".into());
                }
                cmd.arg("fetch").arg("--root").arg(root);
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
            _ => return Err("Unknown Korg action.".into()),
        }
        Ok(cmd)
    }
}

fn settings(action: &str, track: &Value) -> Value {
    json!({"$call":{"method":"settings.get","params":{},"state":{"action":action,"track":track}}})
}

fn handle(request: Request) -> Result<Value, String> {
    let p = request.params;
    match request.method.as_str() {
        "action.run" => match p["action"].as_str() {
            Some("track" | "album") => {
                Ok(json!({"$call":{"method":"player.state","params":{},"state":{"playing":p["action"]}}}))
            }
            Some(action @ ("preview" | "run" | "doctor" | "status" | "cancel")) => Ok(settings(action, &Value::Null)),
            _ => Err("Unknown Korg action.".into()),
        },
        "resume" => {
            let state = &p["state"];
            if let Some(action) = state["playing"].as_str() {
                return Ok(settings(action, &p["result"]["current"]));
            }
            let action = state["action"].as_str().ok_or("Missing action.")?;
            let config: Settings = serde_json::from_value(p["result"].clone()).map_err(|e| e.to_string())?;
            let home = config.home()?;
            let dir = home.join(".honeyamp-korg");
            if dir.is_symlink() {
                return Err("The Korg job directory cannot be a symbolic link.".into());
            }
            let message = match action {
                "status" | "cancel" => job::inspect(&dir, action == "cancel")?,
                _ => job::start(&dir, config.command(&home, &dir, action, &state["track"])?)?,
            };
            Ok(json!({"message":message}))
        }
        _ => Err("Use action.run.".into()),
    }
}

export!(handle);
