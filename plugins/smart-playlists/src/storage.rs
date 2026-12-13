use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub struct Storage {
    dir: PathBuf,
    _lock: File,
}

impl Storage {
    pub fn open(path: &str) -> io::Result<Self> {
        let root = Path::new(path);
        if !root.is_absolute() || !root.is_dir() {
            return Err(io::Error::other(
                "Set Data folder to an existing absolute directory in Smart Playlists settings.",
            ));
        }
        let dir = root.join("smart-playlists-v1");
        if !dir.exists() {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            if let Err(e) = builder.create(&dir)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(e);
            }
        }
        if !dir.symlink_metadata()?.is_dir() {
            return Err(io::Error::other("Invalid data directory."));
        }
        let lock = File::options().create(true).append(true).open(dir.join("lock"))?;
        lock.lock()?;
        Ok(Self { dir, _lock: lock })
    }
    pub fn read<T: DeserializeOwned + Default>(&self, key: &str) -> io::Result<T> {
        match fs::read(self.dir.join(key)) {
            Ok(data) => Ok(serde_json::from_slice(&data)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self, key: &str, value: &impl Serialize) -> io::Result<()> {
        let tmp = self.dir.join(format!("{key}.{}.tmp", std::process::id()));
        let mut file = File::create_new(&tmp)?;
        file.write_all(&serde_json::to_vec(value)?)?;
        file.sync_all()?;
        fs::rename(tmp, self.dir.join(key))
    }
}
