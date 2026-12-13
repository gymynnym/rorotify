use super::{GamEvent, SessionActor};
use crate::protocol::Content;
use anyhow::Result;
use std::time::{Duration, Instant};

impl SessionActor {
    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub(super) fn current_position(&self) -> (u64, bool) {
        let item = self.state.queue.current().map(|entry| entry.id);
        let sample = self
            .observed
            .as_ref()
            .filter(|(id, _, playing, at)| {
                *id == item
                    && *playing == self.state.playing
                    && at.elapsed() < Duration::from_secs(3)
            })
            .unwrap_or(&self.playback_sample);
        let position = if sample.0 == item {
            sample.1.saturating_add(if sample.2 {
                sample.3.elapsed().as_millis() as u64
            } else {
                0
            })
        } else {
            self.state.position_ms
        };
        (position, self.state.playing)
    }

    pub(super) fn observe_playback(&mut self, item: Option<u64>, position_ms: u64, playing: bool) {
        self.observed = Some((item, position_ms, playing, Instant::now()));
    }

    pub(super) async fn reply_to_clock(
        &mut self,
        from: String,
        nonce: u64,
        sent_ms: u64,
    ) -> Result<()> {
        if self.is_host() {
            self.broadcast(&Content::ClockReply {
                to: from,
                nonce,
                sent_ms,
                host_ms: self.now_ms(),
            })
            .await?;
        }

        Ok(())
    }

    pub(super) fn update_clock(
        &mut self,
        from: String,
        to: String,
        nonce: u64,
        sent_ms: u64,
        host_ms: u64,
    ) {
        if to == self.identity.id
            && from == self.view.host
            && nonce == sent_ms
            && sent_ms <= self.now_ms()
        {
            let rtt = self.now_ms() - sent_ms;
            if rtt <= self.best_rtt {
                self.best_rtt = rtt;
                self.clock_offset = host_ms as i64 - (sent_ms + rtt / 2) as i64;
            }
        }
    }

    pub(super) fn update_position(
        &mut self,
        item: Option<u64>,
        position_ms: u64,
        playing: bool,
        host_ms: u64,
    ) {
        let elapsed = if playing {
            (self.now_ms() as i64 + self.clock_offset - host_ms as i64).max(0) as u64
        } else {
            0
        };
        let position_ms = position_ms.saturating_add(elapsed);
        self.playback_sample = (item, position_ms, playing, Instant::now());
        let _ = self.events.try_send(GamEvent::Position {
            item,
            position_ms,
            playing,
        });
    }

    pub(super) async fn synchronize_playback(&mut self) -> Result<()> {
        if self.cipher.ready() && self.is_host() {
            let item = self.state.queue.current().map(|e| e.id);
            let (position, playing) = self.current_position();
            self.broadcast(&Content::Position {
                epoch: self.view.epoch,
                revision: self.receipt.revision,
                item,
                position_ms: position,
                playing,
                host_ms: self.now_ms(),
            })
            .await?;
        } else if self.cipher.ready() && !self.view.host.is_empty() {
            let sent_ms = self.now_ms();
            self.broadcast(&Content::Clock {
                nonce: sent_ms,
                sent_ms,
            })
            .await?;
        }
        Ok(())
    }
}
