use super::{GamEvent, SessionActor};
use crate::{
    crypto::{self, Cipher, Received},
    protocol::{ClientMessage, Content, MAX_MESSAGE, PeerMessage, signal_text},
    transport::PeerEvent,
};
use anyhow::{Context, Result, bail, ensure};
use rust_i18n::t;
use std::time::Instant;

impl SessionActor {
    pub(super) async fn send_packet(&self, to: &str, packet: PeerMessage) -> Result<()> {
        self.peers
            .get(to)
            .with_context(|| t!("gam.session.peer_recovering"))?
            .send(&serde_json::to_vec(&packet)?)
            .await
    }

    pub(super) async fn broadcast(&mut self, content: &Content) -> Result<Vec<u8>> {
        let bytes = self.cipher.encrypt(&serde_json::to_vec(content)?)?;
        let packet = serde_json::to_vec(&PeerMessage::Encrypted {
            bytes: crypto::encode(&bytes),
            proof: String::new(),
        })?;
        for id in self.cipher.members() {
            if id != self.identity.id
                && let Some(peer) = self.peers.get(&id)
            {
                let _ = peer.send(&packet).await;
            }
        }
        Ok(bytes)
    }

    pub(super) async fn process_peer_event(&mut self, event: PeerEvent) {
        if let Err(error) = self.handle_peer_event(event).await {
            let _ = self.events.try_send(GamEvent::Error(error.to_string()));
        }
    }

    async fn handle_peer_event(&mut self, event: PeerEvent) -> Result<()> {
        match event {
            PeerEvent::Description {
                id,
                generation,
                data,
            } => {
                if self
                    .peers
                    .get(&id)
                    .is_some_and(|peer| peer.generation == generation)
                {
                    let signature = self.identity.signer.sign_text(&signal_text(
                        &self.invitation.group,
                        &self.identity.id,
                        &id,
                        &data,
                    ))?;
                    self.send_control(ClientMessage::Signal {
                        to: id,
                        data,
                        signature,
                    })
                    .await?;
                }
            }
            PeerEvent::Open {
                id,
                generation,
                channel,
            } => {
                if let Some(peer) = self.peers.get_mut(&id)
                    && peer.generation == generation
                {
                    peer.channel = Some(channel);
                }
                if !self.cipher.ready() && id == self.view.host {
                    self.send_packet(
                        &id,
                        PeerMessage::Package {
                            bytes: crypto::encode(&self.cipher.key_package()?),
                        },
                    )
                    .await?;
                }
            }
            PeerEvent::Frame {
                id,
                generation,
                bytes,
            } => {
                if self
                    .peers
                    .get(&id)
                    .is_some_and(|peer| peer.generation == generation)
                {
                    if id == self.view.host || id == self.view.candidate {
                        self.last_host = Instant::now();
                    }
                    self.handle_packet(id, &bytes).await?;
                }
            }
            PeerEvent::Closed { id, generation } => {
                if self
                    .peers
                    .get(&id)
                    .is_some_and(|peer| peer.generation == generation)
                    && let Some(peer) = self.peers.remove(&id)
                {
                    peer.close().await;
                }
            }
        }
        Ok(())
    }

    async fn handle_packet(&mut self, from: String, bytes: &[u8]) -> Result<()> {
        ensure!(
            bytes.len() <= MAX_MESSAGE,
            "{}",
            t!("gam.session.message_too_large")
        );
        match serde_json::from_slice(bytes)? {
            PeerMessage::Package { bytes } => {
                ensure!(
                    self.is_host() && self.view.pending.iter().any(|peer| peer.id == from),
                    "{}",
                    t!("gam.session.join_not_allowed")
                );
                if !self.packages.iter().any(|(id, _)| id == &from)
                    && self
                        .barrier
                        .as_ref()
                        .and_then(|barrier| barrier.peer.as_ref())
                        != Some(&from)
                {
                    self.packages.push_back((from, crypto::decode(&bytes)?));
                }
            }
            PeerMessage::Welcome { bytes } => {
                ensure!(
                    from == self.view.host && !self.cipher.ready(),
                    "{}",
                    t!("gam.session.join_sender_mismatch")
                );
                self.cipher.join(&crypto::decode(&bytes)?)?;
                self.broadcast(&Content::KeyReady {
                    epoch: self.cipher.epoch(),
                })
                .await?;
            }
            PeerMessage::Commit { bytes } => {
                ensure!(
                    from == self.view.host || from == self.view.candidate,
                    "{}",
                    t!("gam.session.no_key_update_permission")
                );
                ensure!(
                    matches!(
                        self.cipher.receive(&crypto::decode(&bytes)?, &from)?,
                        Received::Membership
                    ),
                    "{}",
                    t!("gam.session.invalid_key_update_format")
                );
                self.broadcast(&Content::KeyReady {
                    epoch: self.cipher.epoch(),
                })
                .await?;
            }
            PeerMessage::Encrypted {
                bytes: encoded,
                proof,
            } => {
                if !self.cipher.ready() {
                    ensure!(
                        self.waiting_frames.len() < 16,
                        "{}",
                        t!("gam.session.too_many_join_messages")
                    );
                    self.waiting_frames.push_back((from, bytes.to_vec()));
                    return Ok(());
                }
                let encrypted = crypto::decode(&encoded)?;
                let epoch = Cipher::message_epoch(&encrypted)?;
                if epoch < self.cipher.epoch() {
                    return Ok(());
                }
                if epoch > self.cipher.epoch() {
                    ensure!(
                        self.waiting_frames.len() < 32,
                        "{}",
                        t!("gam.session.processing_key_update")
                    );
                    self.waiting_frames.push_back((from, bytes.to_vec()));
                    return Ok(());
                }
                let digest = crypto::digest(&encrypted);
                let Received::Application { sender, bytes } =
                    self.cipher.receive(&encrypted, &from)?
                else {
                    bail!("{}", t!("gam.session.invalid_shared_message"));
                };
                self.handle_content(sender, serde_json::from_slice(&bytes)?, digest, proof)
                    .await?;
            }
        }
        Ok(())
    }

    pub(super) async fn drain_waiting_frames(&mut self) {
        let waiting = if self.cipher.ready() {
            self.waiting_frames.len()
        } else {
            0
        };
        for _ in 0..waiting {
            if let Some((from, bytes)) = self.waiting_frames.pop_front() {
                let _ = self.handle_packet(from, &bytes).await;
            }
        }
    }
}
