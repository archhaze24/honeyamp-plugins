use super::{Value, json};
use crate::service::Player;
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

const EXIT: &str = "HoneyampMusic stopped responding. Check the signed app in Applications.";

pub struct Pipe {
    child: Child,
    input: Option<ChildStdin>,
    replies: Receiver<Value>,
}

impl Pipe {
    pub fn launch() -> Result<Self, String> {
        if !cfg!(target_os = "macos") {
            return Err("MusicKit playback requires macOS 14 or later.".into());
        }
        let mut command = Command::new("/Applications/HoneyampMusic.app/Contents/MacOS/HoneyampMusic");
        Self::spawn(&mut command)
    }

    pub(super) fn spawn(command: &mut Command) -> Result<Self, String> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Install the signed HoneyampMusic.app in Applications.")?;
        let input = child.stdin.take();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (tx, replies) = mpsc::sync_channel(1);
        let pipe = Self { child, input, replies };
        thread::Builder::new()
            .spawn(move || {
                loop {
                    let mut line = Vec::new();
                    if output.by_ref().take(16384).read_until(b'\n', &mut line).is_err() || !line.ends_with(b"\n") {
                        break;
                    }
                    let Ok(reply) = serde_json::from_slice(&line) else { break };
                    if tx.send(reply).is_err() {
                        break;
                    }
                }
            })
            .map_err(|_| EXIT)?;
        Ok(pipe)
    }
}

impl Player for Pipe {
    fn send(&mut self, command: Value) -> Result<(), String> {
        let line = format!("{command}\n");
        self.input.as_mut().ok_or(EXIT)?.write_all(line.as_bytes()).map_err(|_| EXIT.into())
    }

    fn receive(&mut self) -> Result<Option<Value>, String> {
        match self.replies.try_recv() {
            Ok(reply) => Ok(Some(reply)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(EXIT.into()),
        }
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        // EOF also stops the app if the plugin dies before it can send stop.
        let _ = self.send(json!({"command":"stop"}));
        self.input.take();
        let deadline = Instant::now() + Duration::from_millis(80);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(4));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
