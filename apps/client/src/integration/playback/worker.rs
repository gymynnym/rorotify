use crate::config::AudioQuality;
use std::{
    sync::{Arc, Mutex},
    thread,
};

use async_channel::{Receiver, RecvError, Sender, WeakSender};

use super::{PlaybackEvent, PlaybackRequest, runtime::run};

pub struct PlaybackConnection {
    commands: Sender<PlaybackRequest>,
    worker: Option<Worker>,
}

struct Worker {
    quality: Arc<Mutex<AudioQuality>>,
    volume: Arc<Mutex<u8>>,
    events: WeakSender<PlaybackEvent>,
    handle: thread::JoinHandle<()>,
}

pub struct PlaybackEvents {
    receiver: Receiver<PlaybackEvent>,
    pending: Option<PlaybackEvent>,
}

impl PlaybackEvents {
    pub async fn recv(&mut self) -> Result<PlaybackEvent, RecvError> {
        if let Some(event) = self.pending.take() {
            return Ok(event);
        }
        let event = self.receiver.recv().await?;
        Ok(self.latest_state(event))
    }

    fn latest_state(&mut self, mut event: PlaybackEvent) -> PlaybackEvent {
        if matches!(event, PlaybackEvent::State(_)) {
            for _ in 0..self.receiver.len() {
                match self.receiver.try_recv() {
                    Ok(next @ PlaybackEvent::State(_)) => event = next,
                    Ok(next) => {
                        self.pending = Some(next);
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
        event
    }
}

impl PlaybackConnection {
    #[cfg(test)]
    pub(crate) fn fixture() -> (Self, Receiver<PlaybackRequest>) {
        let (commands, receiver) = async_channel::bounded(16);
        (
            Self {
                commands,
                worker: None,
            },
            receiver,
        )
    }
    pub fn set_audio_quality(&self, quality: AudioQuality) {
        if let Some(worker) = &self.worker {
            *worker.quality.lock().unwrap() = quality;
        }
    }

    pub fn set_volume(&self, volume: u8) {
        if let Some(worker) = &self.worker {
            *worker.volume.lock().unwrap() = volume.min(100);
        }
    }

    pub fn start(quality: AudioQuality, volume: u8) -> (Self, PlaybackEvents) {
        let quality = Arc::new(Mutex::new(quality));
        let runtime_quality = Arc::clone(&quality);
        let volume = Arc::new(Mutex::new(volume.min(100)));
        let runtime_volume = Arc::clone(&volume);
        let (commands, receiver) = async_channel::bounded(16);
        let (events, updates) = async_channel::bounded(64);
        let shutdown = events.downgrade();
        let handle = thread::spawn(move || {
            if let Err(error) = run(receiver, &events, runtime_quality, runtime_volume) {
                let _ = events.send_blocking(PlaybackEvent::Error(error.to_string()));
            }
        });
        (
            Self {
                commands,
                worker: Some(Worker {
                    quality,
                    volume,
                    events: shutdown,
                    handle,
                }),
            },
            PlaybackEvents {
                receiver: updates,
                pending: None,
            },
        )
    }

    pub fn install_soloist(
        &self,
        staged: crate::integration::soloist::install::PreparedInstall,
    ) -> Receiver<anyhow::Result<()>> {
        let (result, receiver) = async_channel::bounded(1);
        self.send(PlaybackRequest {
            id: 0,
            command: super::PlaybackCommand::InstallSoloist {
                staged: staged.into(),
                result,
            },
        });
        receiver
    }

    pub fn send(&self, request: PlaybackRequest) -> bool {
        if self.commands.try_send(request).is_err() {
            return false;
        }
        if let Some(worker) = &self.worker {
            worker.handle.thread().unpark();
        }
        true
    }

    pub fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            if let Some(events) = worker.events.upgrade() {
                events.close();
            }
            self.commands.close();
            worker.handle.thread().unpark();
            let _ = worker.handle.join();
        }
    }
}

impl Drop for PlaybackConnection {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rorotify_core::PlaybackState;

    #[test]
    fn consecutive_states_coalesce_without_crossing_a_command_result() {
        let (sender, receiver) = async_channel::bounded(8);
        let mut events = PlaybackEvents {
            receiver,
            pending: None,
        };
        let state = |position_ms| {
            PlaybackEvent::State(PlaybackState {
                position_ms,
                ..Default::default()
            })
        };
        sender.try_send(state(2)).unwrap();
        sender.try_send(state(3)).unwrap();
        sender.try_send(PlaybackEvent::CommandFinished(7)).unwrap();
        sender.try_send(state(4)).unwrap();
        assert!(
            matches!(events.latest_state(state(1)), PlaybackEvent::State(s) if s.position_ms == 3)
        );
        assert!(matches!(
            events.pending,
            Some(PlaybackEvent::CommandFinished(7))
        ));
        assert!(
            matches!(events.receiver.try_recv(), Ok(PlaybackEvent::State(s)) if s.position_ms == 4)
        );
    }

    #[test]
    fn shutdown_releases_a_worker_waiting_for_the_ui() {
        let (commands, _requests) = async_channel::bounded(1);
        let (sender, receiver) = async_channel::bounded(1);
        sender.try_send(PlaybackEvent::CommandFinished(1)).unwrap();
        let events = sender.downgrade();
        let handle = thread::spawn(move || {
            assert!(
                sender
                    .send_blocking(PlaybackEvent::CommandFinished(2))
                    .is_err()
            );
        });
        let mut connection = PlaybackConnection {
            commands,
            worker: Some(Worker {
                quality: Default::default(),
                volume: Arc::new(Mutex::new(crate::config::Playback::DEFAULT_VOLUME)),
                events,
                handle,
            }),
        };
        connection.shutdown();
        assert!(receiver.is_closed());
        assert!(matches!(
            receiver.try_recv(),
            Ok(PlaybackEvent::CommandFinished(1))
        ));
    }
}
