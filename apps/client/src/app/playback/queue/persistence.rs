use anyhow::{Context, Result};
use rorotify_core::Queue;
use rust_i18n::t;
use std::{fs, io::Write, path::Path};
use tempfile::Builder;

pub(in crate::app::playback) fn load(path: &Path) -> Result<Queue> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let empty = Queue::default();
            if let Some(existing) = create_default(&empty, path)? {
                existing
            } else {
                return Ok(empty);
            }
        }
        Err(error) => return Err(error).with_context(|| t!("playback.queue.read_file_failed")),
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut queue: Queue =
        toml::from_str(text).with_context(|| t!("playback.queue.invalid_stored_format"))?;
    queue.restore()?;
    Ok(queue)
}

fn create_default(queue: &Queue, path: &Path) -> Result<Option<String>> {
    let text = toml::to_string_pretty(queue)?;
    let parent = path
        .parent()
        .with_context(|| t!("playback.queue.invalid_save_path"))?;
    fs::create_dir_all(parent).with_context(|| t!("playback.queue.save_failed"))?;
    let mut file = Builder::new()
        .prefix(".queue-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .with_context(|| t!("playback.queue.save_failed"))?;
    file.write_all(text.as_bytes())
        .and_then(|_| file.as_file().sync_all())
        .with_context(|| t!("playback.queue.save_failed"))?;
    match file.persist_noclobber(path) {
        Ok(_) => Ok(None),
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
            let existing =
                fs::read_to_string(path).with_context(|| t!("playback.queue.read_file_failed"))?;
            Ok(Some(existing))
        }
        Err(error) => Err(error.error).with_context(|| t!("playback.queue.save_failed")),
    }
}

pub(in crate::app::playback) fn save(queue: &Queue, path: &Path) -> Result<()> {
    queue.validate()?;
    let text = toml::to_string_pretty(queue)?;
    let parent = path
        .parent()
        .with_context(|| t!("playback.queue.invalid_save_path"))?;
    fs::create_dir_all(parent).with_context(|| t!("playback.queue.save_failed"))?;
    let mut file = Builder::new()
        .prefix(".queue-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .with_context(|| t!("playback.queue.save_failed"))?;
    file.write_all(text.as_bytes())
        .and_then(|_| file.as_file().sync_all())
        .with_context(|| t!("playback.queue.save_failed"))?;
    file.persist(path)
        .map_err(|error| error.error)
        .with_context(|| t!("playback.queue.save_failed"))?;
    Ok(())
}
