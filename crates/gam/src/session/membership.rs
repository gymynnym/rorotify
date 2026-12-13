use super::{MembershipBarrier, SessionActor};
use crate::{
    crypto,
    protocol::{ClientMessage, Content, IceServer, Peer, PeerMessage, Receipt, Recovery, View},
    state::{Action, Profile, SharedState},
    transport::PeerConnectionState,
};
use anyhow::{Context, Result, ensure};
use rust_i18n::t;
use std::{collections::BTreeSet, time::Instant};

impl MembershipBarrier {
    pub(super) fn defer_profile(&mut self, sender: &str, request: String, profile: Profile) {
        if self.admission && self.peer.as_deref() == Some(sender) && profile.id == sender {
            self.early_profile = Some((request, profile));
        }
    }

    fn take_admitted_profile(&mut self, members: &[Peer]) -> Option<(String, String, Action)> {
        let (_, profile) = self.early_profile.as_ref()?;
        if !members.iter().any(|member| member.id == profile.id) {
            return None;
        }
        let (request, profile) = self.early_profile.take()?;
        Some((profile.id.clone(), request, Action::SetProfile { profile }))
    }
}

impl SessionActor {
    pub(super) async fn update_view(&mut self, view: View, ice: Vec<IceServer>) -> Result<()> {
        ensure!(
            view.group == self.invitation.group && view.members.len() + view.pending.len() <= 5,
            "{}",
            t!("gam.session.invalid_member_list")
        );
        ensure!(
            view.peer(&self.identity.id).is_some(),
            "{}",
            t!("gam.session.membership_ended")
        );
        let was_member = self
            .view
            .members
            .iter()
            .any(|peer| peer.id == self.identity.id);
        let changed = view.version != self.view.version || view.epoch != self.view.epoch;
        self.view = view;
        if !was_member
            && self
                .view
                .members
                .iter()
                .any(|peer| peer.id == self.identity.id)
        {
            self.last_host = Instant::now();
        }
        self.ice = ice;
        let is_host = self.is_host();
        if let Some(barrier) = &mut self.barrier {
            if is_host && let Some(request) = barrier.take_admitted_profile(&self.view.members) {
                self.requests.push_back(request);
            }
            let finished = match &barrier.peer {
                Some(id) => !self.view.pending.iter().any(|peer| peer.id == *id),
                None => is_host && barrier.bootstrap,
            };
            if finished {
                self.barrier = None;
            }
        }
        self.recover_missing_commit().await?;
        if changed {
            self.pending_digest = None;
            self.prepared
                .retain(|digest, _| digest == &self.view.committed.digest);
            self.barrier = None;
        }
        self.packages
            .retain(|(id, _)| self.view.pending.iter().any(|peer| &peer.id == id));
        let ids: Vec<_> = self
            .view
            .members
            .iter()
            .chain(&self.view.pending)
            .map(|peer| peer.id.clone())
            .collect();
        let removed: Vec<_> = self
            .peers
            .keys()
            .filter(|id| !ids.contains(id))
            .cloned()
            .collect();
        for id in removed {
            if let Some(peer) = self.peers.remove(&id) {
                peer.close().await;
            }
        }
        for id in ids {
            if id != self.identity.id && self.identity.id < id && !self.peers.contains_key(&id) {
                let peer = PeerConnectionState::create(
                    id.clone(),
                    crypto::identifier(),
                    &self.ice,
                    self.options.relay_only,
                    self.peer_tx.clone(),
                )
                .await?;
                peer.offer().await?;
                self.peers.insert(id, peer);
            }
        }
        self.publish();
        Ok(())
    }

    pub(super) async fn receive_bootstrap(
        &mut self,
        from: String,
        mut state: SharedState,
        receipt: Receipt,
        recovery: Option<Box<Recovery>>,
    ) -> Result<()> {
        ensure!(
            from == self.view.host,
            "{}",
            t!("gam.session.initial_host_mismatch")
        );
        state.validate(&self.view.ids())?;
        if receipt.revision > 0 {
            let recovery =
                recovery.with_context(|| t!("gam.session.initial_recovery_sig_required"))?;
            self.verify_recovery(&receipt, &recovery)?;
            ensure!(
                serde_json::to_vec(&recovery.state)? == serde_json::to_vec(&state)?,
                "{}",
                t!("gam.session.initial_commit_mismatch")
            );
            self.checkpoint = Some(*recovery);
        }
        if receipt.revision >= self.receipt.revision {
            self.state = state;
            self.playback_sample = (
                self.state.queue.current().map(|entry| entry.id),
                self.state.position_ms,
                self.state.playing,
                Instant::now(),
            );
            self.receipt = receipt;
            self.publish();
        }
        if !self
            .view
            .members
            .iter()
            .any(|peer| peer.id == self.identity.id)
        {
            self.broadcast(&Content::BootstrapReady).await?;
        }

        Ok(())
    }

    pub(super) async fn admit_participant(&mut self, from: String) -> Result<()> {
        if self.is_host()
            && self
                .barrier
                .as_ref()
                .and_then(|barrier| barrier.peer.as_ref())
                == Some(&from)
            && self
                .barrier
                .as_ref()
                .is_some_and(|barrier| barrier.bootstrap && !barrier.admission)
        {
            self.send_control(ClientMessage::Admit { id: from }).await?;
            if let Some(barrier) = &mut self.barrier {
                barrier.admission = true;
            }
        }

        Ok(())
    }

    pub(super) async fn publish_profile(&mut self) -> Result<()> {
        let local_member = self
            .view
            .members
            .iter()
            .any(|peer| peer.id == self.identity.id);
        if local_member && !self.profile_sent {
            self.profile_sent = true;
            self.broadcast(&Content::Request {
                id: crypto::identifier(),
                action: Action::SetProfile {
                    profile: self.profile.clone(),
                },
            })
            .await?;
        }

        Ok(())
    }

    pub(super) async fn advance_barrier(&mut self) -> Result<()> {
        if let Some(barrier) = &self.barrier {
            let mut expected = self.view.ids();
            if let Some(peer) = &barrier.peer {
                expected.push(peer.clone());
            }
            let ready = expected.iter().all(|id| barrier.ready.contains(id));
            if ready && !barrier.bootstrap {
                if barrier.peer.is_some() {
                    self.broadcast(&Content::Bootstrap {
                        state: Box::new(self.state.clone()),
                        receipt: self.receipt.clone(),
                        recovery: self.checkpoint.clone().map(Box::new),
                    })
                    .await?;
                    if let Some(barrier) = &mut self.barrier {
                        barrier.bootstrap = true;
                    }
                } else if self.view.candidate == self.identity.id {
                    self.send_control(ClientMessage::Ready {
                        revision: self.receipt.revision,
                        digest: self.receipt.digest.clone(),
                    })
                    .await?;
                    if let Some(barrier) = &mut self.barrier {
                        barrier.bootstrap = true;
                    }
                } else {
                    self.barrier = None;
                }
            }
        }
        Ok(())
    }

    pub(super) async fn remove_departed_members(&mut self, departed: &[String]) -> Result<()> {
        if let Some(bytes) = self.cipher.remove(departed)? {
            let peers = self.view.ids();
            for id in peers {
                if id != self.identity.id {
                    let _ = self
                        .send_packet(
                            &id,
                            PeerMessage::Commit {
                                bytes: crypto::encode(&bytes),
                            },
                        )
                        .await;
                }
            }
            self.barrier = Some(MembershipBarrier {
                peer: None,
                epoch: self.cipher.epoch(),
                ready: BTreeSet::from([self.identity.id.clone()]),
                bootstrap: false,
                admission: false,
                early_profile: None,
            });
        }

        Ok(())
    }

    pub(super) async fn welcome_participant(&mut self, id: String, package: Vec<u8>) -> Result<()> {
        if let Some(peer) = self.view.pending.iter().find(|peer| peer.id == id).cloned() {
            let (commit, welcome) = self.cipher.add(&package, &id, &peer.key)?;
            for member in self.view.ids() {
                if member != self.identity.id {
                    self.send_packet(
                        &member,
                        PeerMessage::Commit {
                            bytes: crypto::encode(&commit),
                        },
                    )
                    .await?;
                }
            }
            self.send_packet(
                &id,
                PeerMessage::Welcome {
                    bytes: crypto::encode(&welcome),
                },
            )
            .await?;
            self.barrier = Some(MembershipBarrier {
                peer: Some(id),
                epoch: self.cipher.epoch(),
                ready: BTreeSet::from([self.identity.id.clone()]),
                bootstrap: false,
                admission: false,
                early_profile: None,
            });
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_profile_requires_admission_and_matching_sender() {
        let mut barrier = MembershipBarrier {
            peer: Some("joining".into()),
            epoch: 1,
            ready: BTreeSet::new(),
            bootstrap: true,
            admission: false,
            early_profile: None,
        };
        let profile = Profile {
            id: "joining".into(),
            username: "Member".into(),
            avatar: None,
        };
        let member = Peer {
            id: profile.id.clone(),
            key: String::new(),
            rank: 2,
        };
        barrier.defer_profile("joining", "premature".into(), profile.clone());
        assert!(barrier.early_profile.is_none());
        barrier.admission = true;
        barrier.defer_profile("other", "spoofed".into(), profile.clone());
        assert!(barrier.early_profile.is_none());
        barrier.defer_profile("joining", "valid".into(), profile.clone());
        assert!(barrier.take_admitted_profile(&[]).is_none());
        let members = [member];
        let (sender, request, action) = barrier.take_admitted_profile(&members).unwrap();
        assert_eq!(sender, profile.id);
        assert_eq!(request, "valid");
        assert!(matches!(action, Action::SetProfile { profile: value } if value == profile));
        assert!(barrier.take_admitted_profile(&members).is_none());
    }
}
