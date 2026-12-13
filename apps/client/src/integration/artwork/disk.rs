use super::{MAX_BYTES, Picture, http::Policy};
use anyhow::{Context, Result, ensure};
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Serialize, Deserialize)]
struct Metadata {
    policy: Policy,
    checksum: String,
    decoded_size: u64,
}

struct Entry {
    path: PathBuf,
    size: u64,
    used: SystemTime,
}

#[derive(Default)]
pub(super) struct Disk {
    root: Option<PathBuf>,
    entries: HashMap<String, Entry>,
    pub size: u64,
}

fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .with_context(|| t!("integration.artwork.invalid_cache_path"))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.persist(path)?;
    Ok(())
}

fn regular_file(path: &Path) -> Result<fs::Metadata> {
    let info = path.symlink_metadata()?;
    ensure!(
        info.is_file(),
        "{}",
        t!("integration.artwork.invalid_cache_file")
    );
    Ok(info)
}

impl Disk {
    pub fn open(root: Option<PathBuf>) -> Self {
        let mut disk = Self {
            root,
            ..Self::default()
        };
        let Some(dir) = &disk.root else { return disk };
        for group in fs::read_dir(dir).into_iter().flatten().flatten() {
            let prefix = group.file_name().to_string_lossy().into_owned();
            if prefix.len() != 2 || !group.file_type().is_ok_and(|f| f.is_dir()) {
                continue;
            }
            for item in fs::read_dir(group.path()).into_iter().flatten().flatten() {
                let path = item.path();
                let Some(key) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if key.len() != 64
                    || !key.starts_with(&prefix)
                    || !key.bytes().all(|c| c.is_ascii_hexdigit())
                    || !matches!(
                        path.extension().and_then(|s| s.to_str()),
                        Some("jpg" | "png")
                    )
                {
                    continue;
                }
                let Ok(info) = regular_file(&path) else {
                    continue;
                };
                let sidecar = path.with_extension("json");
                let Ok(meta) = regular_file(&sidecar) else {
                    let _ = fs::remove_file(&path);
                    continue;
                };
                let size = info.len() + meta.len();
                let used = info.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                disk.size += size;
                disk.entries
                    .insert(key.to_owned(), Entry { path, size, used });
            }
        }
        disk
    }

    pub fn lookup(&mut self, url: &str) -> Option<PathBuf> {
        let key = hash(url.as_bytes());
        let entry = self.entries.get_mut(&key)?;
        entry.used = SystemTime::now();
        Some(entry.path.clone())
    }

    pub fn remove_url(&mut self, url: &str) {
        let key = hash(url.as_bytes());
        let _ = self.remove(&key);
    }

    #[cfg(test)]
    pub fn load(&mut self, url: &str) -> Option<Picture> {
        let path = self.lookup(url)?;
        match read_cached_picture(&path) {
            Ok(picture) => Some(picture),
            Err(_) => {
                self.remove_url(url);
                None
            }
        }
    }

    pub fn save(&mut self, url: &str, picture: &Picture, limit: u64) -> Result<()> {
        let key = hash(url.as_bytes());
        self.remove(&key)?;
        if picture.policy.no_store || limit == 0 {
            return Ok(());
        }
        let Some(root) = &self.root else {
            return Ok(());
        };
        let directory = root.join(&key[..2]);
        fs::create_dir_all(&directory)?;
        ensure!(
            directory.symlink_metadata()?.is_dir(),
            "{}",
            t!("integration.artwork.invalid_cache_path")
        );
        let path = directory
            .join(&key)
            .with_extension(if picture.png { "png" } else { "jpg" });
        let meta = serde_json::to_vec(&Metadata {
            policy: picture.policy.clone(),
            checksum: hash(&picture.bytes),
            decoded_size: picture.decoded_size,
        })?;
        let size = (picture.bytes.len() + meta.len()) as u64;
        if size > limit {
            return Ok(());
        }
        write(&path, &picture.bytes)?;
        if let Err(error) = write(&path.with_extension("json"), &meta) {
            let _ = fs::remove_file(&path);
            return Err(error);
        }
        self.entries.insert(
            key,
            Entry {
                path,
                size,
                used: SystemTime::now(),
            },
        );
        self.size += size;
        self.trim(limit)
    }

    fn remove(&mut self, key: &str) -> Result<()> {
        let Some(entry) = self.entries.get(key) else {
            return Ok(());
        };
        for file in [entry.path.with_extension("json"), entry.path.clone()] {
            if let Err(error) = fs::remove_file(file)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                return Err(error.into());
            }
        }
        self.size -= entry.size;
        self.entries.remove(key);
        Ok(())
    }

    pub fn trim(&mut self, limit: u64) -> Result<()> {
        if self.size <= limit {
            return Ok(());
        }
        let mut oldest: Vec<_> = self
            .entries
            .iter()
            .map(|(key, e)| (e.used, key.clone()))
            .collect();
        oldest.sort_unstable();
        for (_, key) in oldest {
            if self.size <= limit {
                break;
            }
            self.remove(&key)?;
        }
        Ok(())
    }
}

pub(super) fn read_cached_picture(path: &Path) -> Result<Picture> {
    let metadata = path.with_extension("json");
    ensure!(
        regular_file(&metadata)?.len() <= 16384 && regular_file(path)?.len() <= MAX_BYTES,
        "{}",
        t!("integration.artwork.cache_limit_exceeded")
    );
    let meta: Metadata = serde_json::from_slice(&fs::read(metadata)?)?;
    let mut file = File::open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    ensure!(
        !meta.policy.no_store && hash(&bytes) == meta.checksum,
        "{}",
        t!("integration.artwork.cache_corrupted")
    );
    let _ = file.set_modified(SystemTime::now());
    Picture::decode(bytes, meta.policy)
}
