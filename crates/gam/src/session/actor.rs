use super::{GamCommand, GamEvent, SessionActor};
use crate::{
    crypto,
    protocol::{ClientMessage, Content, Recovery},
    state::Action,
};
use anyhow::{Result, bail, ensure};
use futures_util::StreamExt;
use rust_i18n::t;
use std::time::Duration;

impl SessionActor {
    pub(super) async fn run_loop(&mut self) -> Result<()> {
        self.update_view(self.view.clone(), self.ice.clone())
            .await?;
        let mut timer = tokio::time::interval(Duration::from_secs(1));
        loop {
            tokio::select! {
                frame = self.socket.next() => self.handle_control_frame(frame).await?,
                Ok(event) = self.peer_rx.recv() => self.process_peer_event(event).await,
                command = self.commands.recv() => match command {
                    Ok(GamCommand::Leave) | Err(_) => return Ok(()),
                    Ok(GamCommand::Request(action)) => self.submit_request(action).await,
                    Ok(GamCommand::Transfer(id)) => self.send_control(ClientMessage::Transfer { id }).await?,
                    Ok(GamCommand::Observe { item, position_ms, playing }) => {
                        self.observe_playback(item, position_ms, playing);
                    }
                },
                _ = timer.tick() => self.tick().await?,
            }
            self.advance().await?;
        }
    }

    async fn submit_request(&mut self, action: Action) {
        let id = crypto::identifier();
        if self.is_host() {
            self.requests
                .push_back((self.identity.id.clone(), id, action));
        } else if self.cipher.ready() {
            let _ = self.broadcast(&Content::Request { id, action }).await;
        }
    }

    pub(super) async fn handle_content(
        &mut self,
        from: String,
        content: Content,
        digest: String,
        proof: String,
    ) -> Result<()> {
        match content {
            Content::Bootstrap {
                state,
                receipt,
                recovery,
            } => {
                self.receive_bootstrap(from, *state, receipt, recovery)
                    .await?;
            }
            Content::Recover { revision, digest } => self.send_recovery(revision, digest).await?,
            Content::Recovered { receipt, recovery } => self.restore_commit(receipt, *recovery)?,
            Content::KeyReady { epoch } => {
                if let Some(barrier) = &mut self.barrier
                    && barrier.epoch == epoch
                {
                    barrier.ready.insert(from);
                }
            }

            Content::BootstrapReady => self.admit_participant(from).await?,
            Content::Request { id, action } => {
                if self.is_host() && self.view.members.iter().any(|peer| peer.id == from) {
                    ensure!(
                        self.requests.len() < 32,
                        "{}",
                        t!("gam.session.processing_requests")
                    );
                    self.requests.push_back((from, id, action));
                } else if self.is_host()
                    && let Some(barrier) = &mut self.barrier
                    && let Action::SetProfile { profile } = action
                {
                    barrier.defer_profile(&from, id, profile);
                }
            }

            Content::Prepare {
                version,
                epoch,
                revision,
                request,
                state,
            } => {
                let recovery = Recovery {
                    version,
                    epoch,
                    revision,
                    request,
                    digest,
                    state,
                    proof,
                };
                self.receive_proposal(from, recovery).await?;
            }
            Content::Ack {
                version,
                epoch,
                revision,
                digest,
                signature,
            } => {
                self.record_vote(from, version, epoch, revision, digest, signature)?;
            }
            Content::Clock { nonce, sent_ms } => self.reply_to_clock(from, nonce, sent_ms).await?,
            Content::ClockReply {
                to,
                nonce,
                sent_ms,
                host_ms,
            } => {
                self.update_clock(from, to, nonce, sent_ms, host_ms);
            }
            Content::Position {
                epoch,
                revision,
                item,
                position_ms,
                playing,
                host_ms,
            } => {
                if from == self.view.host
                    && epoch == self.view.epoch
                    && revision == self.receipt.revision
                {
                    self.update_position(item, position_ms, playing, host_ms);
                }
            }
            Content::Reject {
                to,
                request: _,
                message,
            } => {
                if to == self.identity.id {
                    let _ = self.events.try_send(GamEvent::Error(message));
                }
            }
        }
        Ok(())
    }

    async fn advance(&mut self) -> Result<()> {
        self.drain_waiting_frames().await;
        if !self.cipher.ready() {
            return Ok(());
        }
        self.publish_profile().await?;
        if !self.is_host() && self.view.candidate != self.identity.id {
            return Ok(());
        }
        if self.receipt.revision != self.view.committed.revision {
            return Ok(());
        }

        if self.barrier.is_some() {
            return self.advance_barrier().await;
        }
        let members = self.view.ids();
        let departed: Vec<_> = self
            .cipher
            .members()
            .into_iter()
            .filter(|id| !members.contains(id))
            .collect();
        if !departed.is_empty() {
            return self.remove_departed_members(&departed).await;
        }
        if self.view.candidate == self.identity.id {
            self.send_control(ClientMessage::Ready {
                revision: self.receipt.revision,
                digest: self.receipt.digest.clone(),
            })
            .await?;
            return Ok(());
        }

        if let Some(digest) = self.pending_digest.clone() {
            return self.confirm_proposal(digest).await;
        }
        let connected = self.view.members.iter().all(|member| {
            member.id == self.identity.id
                || self
                    .peers
                    .get(&member.id)
                    .is_some_and(|peer| peer.channel.is_some())
        });
        if !connected {
            return Ok(());
        }
        if let Some((id, package)) = self.packages.pop_front() {
            return self.welcome_participant(id, package).await;
        }
        self.propose_next_request().await
    }

    async fn tick(&mut self) -> Result<()> {
        self.send_control(ClientMessage::Heartbeat).await?;
        if self.last_control.elapsed() >= Duration::from_secs(15) {
            bail!("{}", t!("gam.session.control_expired"));
        }
        let joined = self.view.join_complete(&self.identity.id, &self.state);
        if !joined && self.started.elapsed() >= Duration::from_secs(30) {
            bail!("{}", t!("gam.session.join_timeout"));
        }
        let monitor_host = joined && !self.is_host() && !self.view.host.is_empty();
        if monitor_host && self.last_host.elapsed() >= Duration::from_secs(15) {
            bail!("{}", t!("gam.session.p2p_expired"));
        }
        let reconnecting = monitor_host && self.last_host.elapsed() >= Duration::from_secs(3);
        if reconnecting != self.reconnecting {
            self.reconnecting = reconnecting;
            let _ = self.events.try_send(GamEvent::Status(if reconnecting {
                t!("gam.session.status_reconnecting").into_owned()
            } else {
                t!("gam.session.status_connected").into_owned()
            }));
        }
        let stalled: Vec<_> = self
            .peers
            .iter()
            .filter(|(_, peer)| peer.stalled())
            .map(|(id, _)| id.clone())
            .collect();
        for id in stalled {
            if let Some(peer) = self.peers.remove(&id) {
                peer.close().await;
            }
        }
        self.update_view(self.view.clone(), self.ice.clone())
            .await?;

        self.synchronize_playback().await
    }
}
