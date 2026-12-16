use crate::config::AudioQuality;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

const KEYS: [&str; 3] = [
    "audio.play_bitrate_enumeration",
    "audio.play_bitrate_non_metered_enumeration",
    "audio.play_bitrate_non_metered_migrated",
];
const BACKUP: &str = "rorotify-audio-quality.json";

type Values = [Option<String>; KEYS.len()];

#[derive(Serialize, Deserialize)]
struct Override {
    original: Values,
    applied: AudioQuality,
}

fn values(quality: AudioQuality) -> Values {
    let tier = match quality {
        AudioQuality::SpotifyDefault => return Default::default(),
        AudioQuality::Normal => "2",
        AudioQuality::High => "3",
        AudioQuality::VeryHigh => "4",
        AudioQuality::Lossless => "5",
    };
    [Some(tier.into()), Some(tier.into()), Some("true".into())]
}

fn profile(quality: AudioQuality) -> &'static str {
    match quality {
        AudioQuality::SpotifyDefault => "spotify",
        AudioQuality::Normal => "normal",
        AudioQuality::High => "high",
        AudioQuality::VeryHigh => "very_high",
        AudioQuality::Lossless => "lossless",
    }
}

pub(super) fn cache_directory(root: &Path, quality: AudioQuality) -> PathBuf {
    if quality == AudioQuality::SpotifyDefault {
        root.to_owned()
    } else {
        root.join("audio-quality").join(profile(quality))
    }
}

fn select_cache_index(state: &Path, quality: AudioQuality) -> io::Result<()> {
    // Soloist looks up cached tracks under the data directory even with a separate --cache-dir.
    let indexes = state.join("rorotify-audio-indexes");
    let active = indexes.join("active.json");
    reject_link(&indexes)?;
    reject_link(&active)?;
    let current = match fs::read(&active) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => AudioQuality::SpotifyDefault,
        Err(e) => return Err(e),
    };
    let cache = state.join("cache");
    let storage = cache.join("Storage");
    let index = storage.join("index.dat");
    let saved = indexes.join(profile(quality));
    for path in [&cache, &storage, &index, &saved] {
        reject_link(path)?;
    }
    if current != quality {
        fs::create_dir_all(&indexes)?;
        if index.is_file() {
            let previous = indexes.join(profile(current));
            if previous.try_exists()? {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            fs::rename(&index, previous)?;
        }
        replace(&active, &serde_json::to_vec(&quality)?)?;
    }
    if !index.try_exists()? && saved.is_file() {
        fs::create_dir_all(storage)?;
        fs::rename(saved, index)?;
    }
    Ok(())
}

struct FileLock(fs::File);

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub(super) fn apply(state: &Path, quality: AudioQuality) -> io::Result<()> {
    let settings = state.join("settings");
    reject_link(&settings)?;
    let mut directories = vec![settings.clone()];
    let users = settings.join("Users");
    if users.try_exists()? {
        reject_link(&users)?;
        for entry in fs::read_dir(users)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                directories.push(entry.path());
            }
        }
    }
    if quality == AudioQuality::SpotifyDefault
        && !state.join("rorotify-audio-indexes").try_exists()?
        && !directories.iter().any(|dir| dir.join(BACKUP).is_file())
    {
        return Ok(());
    }
    let lock_path = state.join(".lock");
    reject_link(&lock_path)?;
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)?;
    lock.try_lock()?;
    let _lock = FileLock(lock);
    select_cache_index(state, quality)?;
    fs::create_dir_all(&settings)?;
    for directory in directories {
        apply_to_file(&directory, quality)?;
    }
    Ok(())
}

fn reject_link(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_symlink() => Err(io::ErrorKind::InvalidInput.into()),
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn apply_to_file(dir: &Path, quality: AudioQuality) -> io::Result<()> {
    let prefs = dir.join("prefs");
    let backup = dir.join(BACKUP);
    reject_link(&backup)?;
    let previous: Option<Override> = match fs::read(&backup) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if quality == AudioQuality::SpotifyDefault && previous.is_none() {
        return Ok(());
    }
    reject_link(&prefs)?;
    let content = match fs::read_to_string(&prefs) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut original: Values = Default::default();
    for line in content.lines() {
        if let Some((i, value)) = preference(line) {
            original[i] = Some(value.to_owned());
        }
    }
    if let Some(saved) = &previous {
        let applied = values(saved.applied);
        for (i, value) in original.iter_mut().enumerate() {
            if value.is_none() || *value == applied[i] {
                *value = saved.original[i].clone();
            }
        }
    }
    let desired = if quality == AudioQuality::SpotifyDefault {
        original
    } else {
        if previous
            .as_ref()
            .is_none_or(|saved| saved.applied != quality || saved.original != original)
        {
            let saved = Override {
                original,
                applied: quality,
            };
            replace(&backup, &serde_json::to_vec(&saved)?)?;
        }
        values(quality)
    };
    let updated = rewrite(&content, desired)?;
    if updated != content {
        replace(&prefs, updated.as_bytes())?;
    }
    if quality == AudioQuality::SpotifyDefault {
        fs::remove_file(backup)?;
    }
    Ok(())
}

fn preference(line: &str) -> Option<(usize, &str)> {
    let (key, value) = line.split_once('=')?;
    let i = KEYS.iter().position(|&name| name == key)?;
    Some((i, value))
}

fn rewrite(content: &str, mut desired: Values) -> io::Result<String> {
    if desired.iter().flatten().any(|v| v.contains(['\r', '\n'])) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut output = String::new();
    for line in content.split_inclusive('\n') {
        if let Some((i, _)) = preference(line) {
            if let Some(value) = desired[i].take() {
                output.push_str(KEYS[i]);
                output.push('=');
                output.push_str(&value);
                if line.ends_with('\n') {
                    output.push_str(newline);
                }
            }
        } else {
            output.push_str(line);
        }
    }
    for (key, value) in KEYS.into_iter().zip(desired) {
        if let Some(value) = value {
            if !output.is_empty() && !output.ends_with('\n') {
                output.push_str(newline);
            }
            output.push_str(key);
            output.push('=');
            output.push_str(&value);
            output.push_str(newline);
        }
    }
    Ok(output)
}

fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
