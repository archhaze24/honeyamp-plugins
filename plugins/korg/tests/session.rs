//! Exercise the real session protocol and the worker's lifetime without a player.
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

struct Guest {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl Guest {
    fn new() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_honeyamp-korg"))
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self { child, output }
    }

    fn send(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"api":1,"method":method,"params":params});
        writeln!(self.child.stdin.as_mut().unwrap(), "{request}").unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert!(reply.get("error").is_none(), "{reply}");
        reply["result"].clone()
    }

    fn start(&mut self, action: &str, root: &Path, selection: Value, binary: &Path) -> Value {
        self.start_with_cd(action, root, selection, binary, false)
    }

    fn start_with_cd(&mut self, action: &str, root: &Path, selection: Value, binary: &Path, cd: bool) -> Value {
        let context = json!({"data_dir":root,"selection":selection,"network_allowed":true});
        let v = self.send("action.run", json!({"action":action,"context":context}));
        assert_eq!(v["$call"]["method"], "settings.get");
        let settings = json!({"binary":binary,"home":root,"source":root.join("source"),
            "destination":root.join("dest"),"lyrics":"","online":action=="lyrics","full":false,"jobs":1,"bitrate":160,
            "cd-quality":cd});
        self.send("resume", json!({"state":v["$call"]["state"],"result":settings}))
    }

    fn finish(&mut self, action: &str, mut reply: Value) -> Value {
        let start = Instant::now();
        while let Some(ms) = reply["next_ms"].as_u64() {
            assert!(start.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(ms));
            reply = self.send("action.tick", json!({"action":action,"context":{"network_allowed":true}}));
        }
        reply
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        self.child.stdin.take();
        self.child.wait().unwrap();
    }
}

#[test]
fn existing_lyrics_skip_external_requests_across_discs() {
    let tmp = tempfile::tempdir().unwrap();
    let mut tracks = vec![];
    for disc in ["CD1", "CD2"] {
        let dir = tmp.path().join(disc);
        fs::create_dir(&dir).unwrap();
        let path = dir.join("01.flac");
        fs::write(&path, []).unwrap();
        fs::write(path.with_extension("lrc"), "notes").unwrap();
        tracks.push(json!({"path":path}));
    }
    let mut guest = Guest::new();
    let first = guest.start("lyrics", tmp.path(), json!({"kind":"album","tracks":tracks}), &tmp.path().join("missing"));
    let last = guest.finish("lyrics", first);
    assert_eq!(last["message"], "Lyrics: 0 saved, 2 kept, 0 unavailable");
    assert_eq!(last["rescan"], false);
}

#[test]
#[ignore = "set KORG_TEST_BIN to a machine-v1 executable with run --cd-quality and install ffmpeg and opusenc"]
fn cd_quality_previews_and_converts_an_already_imported_album() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let binary = fs::canonicalize(std::env::var_os("KORG_TEST_BIN").unwrap()).unwrap();
    fs::create_dir_all(root.join("source/Album")).unwrap();
    fs::create_dir(root.join("dest")).unwrap();
    let track = root.join("source/Album/1.flac");
    let output = root.join("dest/Album/1.opus");
    assert!(
        Command::new("ffmpeg")
            .args(["-nostdin", "-loglevel", "error", "-f", "lavfi", "-i", "sine=duration=2:sample_rate=48000"])
            .arg(&track)
            .status()
            .unwrap()
            .success()
    );
    let original = fs::read(&track).unwrap();
    let job = |action: &str, cd| {
        let mut guest = Guest::new();
        let start = guest.start_with_cd(action, root, Value::Null, &binary, cd);
        guest.finish(action, start)
    };
    assert_eq!(job("run", false)["rescan"], true);
    let opus = fs::read(&output).unwrap();
    // A zero album count does not stop korg copying changed sidecars.
    let source_booklet = root.join("source/Album/booklet.pdf");
    let dest_booklet = root.join("dest/Album/booklet.pdf");
    fs::write(&source_booklet, b"source").unwrap();
    fs::write(&dest_booklet, b"destination").unwrap();
    let preview = job("preview", false);
    assert!(preview["message"].as_str().unwrap().contains("Albums: 0"), "{preview}");
    assert_eq!(fs::read(&dest_booklet).unwrap(), b"destination");
    assert_eq!(job("run", false)["rescan"], true);
    assert_eq!(fs::read(&dest_booklet).unwrap(), b"source");
    assert_eq!(fs::read(&source_booklet).unwrap(), b"source");
    assert_eq!(fs::read(&track).unwrap(), original);
    let preview = job("preview", true);
    let message = preview["message"].as_str().unwrap();
    assert!(message.contains("Source FLACs to convert: 1"), "{preview}");
    assert!(message.contains("Albums: 0"), "{preview}");
    assert_eq!(fs::read(&track).unwrap(), original);
    let done = job("run", true);
    assert_eq!(done["rescan"], true);
    assert!(done["message"].as_str().unwrap().contains("Source FLACs replaced: 1"), "{done}");
    assert_ne!(fs::read(&track).unwrap(), original);
    assert_eq!(fs::read(&output).unwrap(), opus);
    let again = job("preview", true);
    assert!(again["message"].as_str().unwrap().contains("Source FLACs to convert: 0"), "{again}");
}

#[test]
#[ignore = "set KORG_TEST_BIN to a machine-v1 executable and install ffmpeg and opusenc"]
fn session_loss_stops_korg_and_next_import_resumes() {
    interrupted_import(false);
}

#[cfg(unix)]
#[test]
#[ignore = "set KORG_TEST_BIN to a machine-v1 executable and install ffmpeg and opusenc"]
fn worker_loss_allows_cancellation_and_resume_from_a_new_session() {
    interrupted_import(true);
}

fn interrupted_import(lose_worker: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let album = root.join("source/Album");
    fs::create_dir_all(&album).unwrap();
    fs::create_dir(root.join("dest")).unwrap();
    let binary = fs::canonicalize(std::env::var_os("KORG_TEST_BIN").unwrap()).unwrap();
    let track = album.join("1.flac");
    assert!(
        Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=120",
                "-metadata",
                "title=Tone",
                "-metadata",
                "album=Album",
                "-metadata",
                "artist=Fixture"
            ])
            .arg(&track)
            .status()
            .unwrap()
            .success()
    );
    for i in 2..=6 {
        fs::copy(&track, album.join(format!("{i}.flac"))).unwrap();
    }
    let mut guest = Guest::new();
    let preview = guest.start("preview", root, Value::Null, &binary);
    assert_eq!(guest.finish("preview", preview)["rescan"], false);
    assert!(!root.join("dest/Album").exists());
    drop(guest);
    let mut guest = Guest::new();
    let first = guest.start("run", root, Value::Null, &binary);
    assert!(first["next_ms"].is_u64());
    let start = Instant::now();
    let wait = || {
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
    };
    let encoded = root.join("dest/Album/1.opus");
    while !encoded.exists() {
        wait();
    }
    let status = || serde_json::from_slice::<Value>(&fs::read(root.join("job.json")).unwrap()).unwrap();
    if lose_worker {
        let worker = status()["worker"].as_u64().unwrap();
        assert!(Command::new("kill").args(["-KILL", &worker.to_string()]).status().unwrap().success());
        drop(guest);
        let mut next = Guest::new();
        let action = |name| json!({"action":name,"context":{"data_dir":root}});
        while !next.send("action.run", action("status"))["message"].as_str().unwrap().contains("still running") {
            wait();
        }
        let result = next.send("action.run", action("cancel"));
        assert!(result["message"].as_str().unwrap().contains("requested"));
        let lock = fs::File::open(root.join("machine/job.lock")).unwrap();
        while lock.try_lock().is_err() {
            wait();
        }
        let snapshot: Value = serde_json::from_slice(&fs::read(root.join("machine/status.json")).unwrap()).unwrap();
        assert_eq!(snapshot["status"], "cancelled");
    } else {
        guest.child.kill().unwrap();
        drop(guest);
        while status()["progress"].is_object() {
            wait();
        }
        assert!(status()["result"]["error"].as_str().unwrap().contains("Cancelled"));
    }
    assert!(root.join("dest/Album/.korg-incomplete").is_file());
    let mtime = encoded.metadata().unwrap().modified().unwrap();
    let mut guest = Guest::new();
    let first = guest.start("run", root, Value::Null, &binary);
    assert_eq!(guest.finish("run", first)["rescan"], true);
    assert_eq!(mtime, encoded.metadata().unwrap().modified().unwrap());
    assert!(root.join("dest/Album/6.opus").is_file());
    assert!(!root.join("dest/Album/.korg-incomplete").exists());
    drop(guest);
    let mut guest = Guest::new();
    let repeat = guest.start("run", root, Value::Null, &binary);
    assert_eq!(guest.finish("run", repeat)["rescan"], true);
    assert_eq!(mtime, encoded.metadata().unwrap().modified().unwrap());
    assert_eq!(fs::read_dir(root.join("dest/Album")).unwrap().count(), 6);
}
