use super::{path::queue_path, persistence};
use crate::app::Client;
use anyhow::{Context, Result};
use async_channel::{Receiver, Sender};
use gpui::{Context as ViewContext, Task};
use rorotify_core::Queue;
use rust_i18n::t;
use std::{path::PathBuf, thread};

#[derive(Default)]
pub(in crate::app::playback) struct QueueStore {
    pub writer: Option<QueueWriter>,
    pub error: Option<String>,
    _updates: Option<Task<()>>,
}

impl QueueStore {
    pub fn load(cx: &mut ViewContext<Client>) -> (Queue, Self) {
        let mut storage = Self::default();
        let mut queue = Queue::default();
        let result = queue_path().and_then(|path| {
            queue = persistence::load(&path)?;
            QueueWriter::start(path)
        });
        match result {
            Ok((writer, updates)) => {
                storage.writer = Some(writer);
                storage._updates = Some(cx.spawn(async move |client, cx| {
                    while let Ok(error) = updates.recv().await {
                        if client
                            .update(cx, |client, cx| {
                                client.playback.queue_store.error = error;
                                client.notify_playback(cx);
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                }));
            }
            Err(error) => storage.error = Some(error.to_string()),
        }
        (queue, storage)
    }

    pub fn save(&mut self, queue: &Queue) {
        if let Some(writer) = &self.writer
            && let Err(error) = writer.schedule(queue)
        {
            self.error = Some(error.to_string());
        }
    }
}

pub(in crate::app::playback) struct QueueWriter {
    pending: Sender<Queue>,
    worker: Option<thread::JoinHandle<()>>,
}

impl QueueWriter {
    pub(in crate::app::playback) fn start(
        path: PathBuf,
    ) -> Result<(Self, Receiver<Option<String>>)> {
        let (pending, requests) = async_channel::bounded::<Queue>(1);
        let (status, updates) = async_channel::bounded(1);
        let worker = thread::Builder::new()
            .name("queue-storage".into())
            .spawn(move || {
                let mut failed = false;
                while let Ok(queue) = requests.recv_blocking() {
                    let error = persistence::save(&queue, &path)
                        .err()
                        .map(|error| error.to_string());
                    if failed || error.is_some() {
                        failed = error.is_some();
                        let _ = status.force_send(error);
                    }
                }
            })
            .with_context(|| t!("playback.queue.save_failed"))?;
        Ok((
            Self {
                pending,
                worker: Some(worker),
            },
            updates,
        ))
    }

    fn schedule(&self, queue: &Queue) -> Result<()> {
        self.pending
            .force_send(queue.clone())
            .map(|_| ())
            .with_context(|| t!("playback.queue.save_failed"))
    }
}

impl Drop for QueueWriter {
    fn drop(&mut self) {
        self.pending.close();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rorotify_core::{RepeatMode, Track};

    #[test]
    fn shutdown_flushes_the_latest_snapshot_after_rapid_edits() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("queue.toml");
        let (writer, updates) = QueueWriter::start(path.clone()).unwrap();
        let mut queue = Queue::default();
        for n in 0..100 {
            queue
                .push(Track {
                    uri: format!("spotify:track:{n:022}"),
                    ..Default::default()
                })
                .unwrap();
            writer.schedule(&queue).unwrap();
        }
        queue.start();
        queue.set_repeat(RepeatMode::Track);
        writer.schedule(&queue).unwrap();
        queue.clear();
        drop(writer);
        assert!(updates.is_empty());
        let saved = persistence::load(&path).unwrap();
        assert_eq!(saved.visible_ids().len(), 100);
        assert_eq!(saved.repeat(), RepeatMode::Track);
        assert_eq!(saved.current(), queue.current());
    }

    #[test]
    fn failed_save_reports_an_error_and_recovery() {
        let directory = tempfile::tempdir().unwrap();
        let parent = directory.path().join("state");
        std::fs::write(&parent, "blocked").unwrap();
        let path = parent.join("queue.toml");
        let (writer, updates) = QueueWriter::start(path.clone()).unwrap();
        let mut queue = Queue::default();
        writer.schedule(&queue).unwrap();
        assert!(updates.recv_blocking().unwrap().is_some());
        std::fs::remove_file(parent).unwrap();
        queue.set_repeat(RepeatMode::Context);
        writer.schedule(&queue).unwrap();
        drop(writer);
        assert!(updates.try_recv().unwrap().is_none());
        assert_eq!(persistence::load(&path).unwrap(), queue);
    }
}
