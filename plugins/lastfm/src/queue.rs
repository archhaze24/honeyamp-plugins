use crate::{account::fingerprint, listen::Listen};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs::{self, File},
    path::{Path, PathBuf},
};

const ERROR: &str = "Cannot open the Last.fm queue. Check the profile folder.";
const LIMIT: usize = 2000;

pub fn lock(dir: &Path) -> Result<File, String> {
    fs::create_dir_all(dir).map_err(|_| ERROR)?;
    // Windows cannot lock an append-only handle.
    let file =
        File::options().create(true).truncate(false).write(true).open(dir.join("service.lock")).map_err(|_| ERROR)?;
    file.try_lock().map_err(|err| match err {
        fs::TryLockError::WouldBlock => "Stop the Last.fm service first.",
        fs::TryLockError::Error(_) => ERROR,
    })?;
    Ok(file)
}

#[derive(Serialize, Deserialize)]
pub struct Queue {
    #[serde(skip)]
    path: PathBuf,
    owner: String,
    pub pending: VecDeque<Listen>,
    pub ignored: u64,
    // Keep this after acknowledgement. Restarting sharing does not start a new listen.
    #[serde(default)]
    last_play: Option<(String, u64)>,
}

impl Queue {
    pub fn status(dir: &Path) -> Result<String, String> {
        let queue: Self = match File::open(Self::path(dir)) {
            Ok(f) => serde_json::from_reader(f).map_err(|_| ERROR)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok("No pending plays.".into()),
            Err(_) => return Err(ERROR.into()),
        };
        Ok(format!("Pending: {}. Rejected: {}.", queue.pending.len(), queue.ignored))
    }
    fn path(dir: &Path) -> PathBuf {
        dir.join("pending.json")
    }

    pub fn clear(dir: &Path) -> Result<(), String> {
        match fs::remove_file(Self::path(dir)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(ERROR.into()),
        }
    }

    pub fn open(dir: &Path, user: &str) -> Result<Self, String> {
        let path = Self::path(dir);
        let owner = fingerprint(user.to_lowercase().as_bytes());
        let mut queue: Self = match File::open(&path) {
            Ok(f) => serde_json::from_reader(f).map_err(|_| "Damaged Last.fm queue. Back it up or run clear.")?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self { path, owner, pending: VecDeque::new(), ignored: 0, last_play: None });
            }
            Err(_) => return Err(ERROR.into()),
        };
        if queue.owner != owner {
            if !queue.pending.is_empty() {
                return Err("Pending plays belong to another account. Sign back in or run clear.".into());
            }
            queue.owner = owner;
            queue.ignored = 0;
            queue.last_play = None;
        }
        queue.path = path;
        Ok(queue)
    }

    pub fn push(&mut self, session: &str, play_id: u64, listen: Listen) -> Result<bool, String> {
        let play = (session.to_owned(), play_id);
        if self.last_play.as_ref() == Some(&play) {
            return Ok(false);
        }
        if self.pending.len() >= LIMIT {
            return Err("Last.fm queue full. Reconnect or run clear.".into());
        }
        self.pending.push_back(listen);
        self.last_play = Some(play);
        self.save()?;
        Ok(true)
    }

    pub fn finish(&mut self, ignored: bool) -> Result<(), String> {
        self.pending.pop_front();
        self.ignored += u64::from(ignored);
        self.save()
    }

    fn save(&self) -> Result<(), String> {
        let dir = self.path.parent().ok_or(ERROR)?;
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| ERROR)?;
        serde_json::to_writer(&mut file, self).map_err(|_| ERROR)?;
        file.as_file().sync_all().map_err(|_| ERROR)?;
        file.persist(&self.path).map_err(|_| ERROR)?;
        #[cfg(unix)]
        File::open(dir).and_then(|d| d.sync_all()).map_err(|_| ERROR)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_service_can_hold_the_queue_until_it_stops() {
        let dir = tempfile::tempdir().unwrap();
        let lease = lock(dir.path()).unwrap();
        assert_eq!(lock(dir.path()).unwrap_err(), "Stop the Last.fm service first.");
        drop(lease);
        assert!(lock(dir.path()).is_ok());
    }

    fn listen(timestamp: u64) -> Listen {
        Listen {
            track: crate::listen::Track { artist: "A".into(), title: "B".into(), album: None, duration_ms: 60000 },
            timestamp,
        }
    }

    #[test]
    fn survives_restart_in_order_and_isolates_accounts() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let _lock = lock(dir).unwrap();
        assert!(lock(dir).is_err());
        let mut q = Queue::open(dir, "User").unwrap();
        for id in [1, 2] {
            assert!(q.push("player", id, listen(id * 10)).unwrap());
        }
        drop(q);
        assert!(Queue::open(dir, "other").is_err());
        let mut q = Queue::open(dir, "user").unwrap();
        assert_eq!(q.pending[0].timestamp, 10);
        q.finish(true).unwrap();
        let q = Queue::open(dir, "User").unwrap();
        assert_eq!((q.pending[0].timestamp, q.ignored), (20, 1));
        Queue::clear(dir).unwrap();
        assert!(Queue::open(dir, "other").unwrap().pending.is_empty());
    }

    #[test]
    fn restarting_sharing_keeps_the_last_play_even_after_acknowledgement() {
        let dir = tempfile::tempdir().unwrap();
        let open = |user| Queue::open(dir.path(), user).unwrap();
        assert!(open("User").push("first", 1, listen(10)).unwrap());
        let mut q = open("user");
        assert!(!q.push("first", 1, listen(20)).unwrap());
        assert_eq!(q.pending.len(), 1);
        assert_eq!(q.pending[0].timestamp, 10);
        q.finish(false).unwrap();
        let mut q = open("User");
        assert!(!q.push("first", 1, listen(30)).unwrap());
        assert!(q.pending.is_empty());
        assert!(q.push("first", 2, listen(40)).unwrap());
        q.finish(true).unwrap();
        assert!(!open("User").push("first", 2, listen(50)).unwrap());
        assert!(open("other").push("first", 2, listen(60)).unwrap());
    }

    #[test]
    fn old_queue_keeps_its_order_and_a_new_player_can_reuse_play_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = Queue::path(dir.path());
        let old = serde_json::json!({
            "owner":fingerprint(b"user"), "pending":[listen(10)], "ignored":2
        });
        fs::write(path, old.to_string()).unwrap();
        let mut q = Queue::open(dir.path(), "User").unwrap();
        assert!(q.push("first", 1, listen(20)).unwrap());
        let mut q = Queue::open(dir.path(), "user").unwrap();
        assert!(q.push("second", 1, listen(30)).unwrap());
        assert_eq!(q.ignored, 2);
        assert_eq!(q.pending, [listen(10), listen(20), listen(30)]);
    }
}
