use super::{GamEvent, PreparedProposal, SessionActor};
use crate::{
    crypto,
    protocol::{ClientMessage, Content, PeerMessage, Receipt, Recovery, Vote},
};
use anyhow::{Context, Result, ensure};
use rust_i18n::t;
use std::{collections::BTreeMap, time::Instant};

impl SessionActor {
    pub(super) fn apply_commit(&mut self, receipt: Receipt) -> Result<()> {
        if receipt.revision == 0 {
            return Ok(());
        }
        crypto::verify(
            &self.server_key,
            &receipt.text(&self.invitation.group),
            &receipt.signature,
        )?;
        if receipt.revision <= self.receipt.revision {
            return Ok(());
        }
        let prepared = self
            .prepared
            .remove(&receipt.digest)
            .with_context(|| t!("gam.session.recovery_required"))?;
        ensure!(
            prepared.revision == receipt.revision && prepared.request == receipt.request,
            "{}",
            t!("gam.session.commit_log_mismatch")
        );
        self.checkpoint = Some(prepared.recovery);
        self.state = prepared.state;
        self.playback_sample = (
            self.state.queue.current().map(|entry| entry.id),
            self.state.position_ms,
            self.state.playing,
            Instant::now(),
        );
        self.observed = None;
        self.receipt = receipt;
        self.view.committed = self.receipt.clone();
        self.pending_digest = None;
        self.prepared.clear();
        self.publish();
        let position = self.state.position_ms;
        let item = self.state.queue.current().map(|e| e.id);
        let _ = self.events.try_send(GamEvent::Position {
            item,
            position_ms: position,
            playing: self.state.playing,
        });
        Ok(())
    }

    pub(super) async fn receive_proposal(
        &mut self,
        from: String,
        mut recovery: Recovery,
    ) -> Result<()> {
        let Recovery {
            version,
            epoch,
            revision,
            ..
        } = recovery;
        ensure!(
            from == self.view.host
                && version == self.view.version
                && epoch == self.view.epoch
                && revision == self.view.committed.revision + 1,
            "{}",
            t!("gam.session.candidate_version_mismatch")
        );
        recovery.state.validate(&self.view.ids())?;

        let digest = recovery.digest.clone();
        crypto::verify(
            &self
                .view
                .peer(&from)
                .with_context(|| t!("gam.session.host_not_found"))?
                .key,
            &recovery.text(&self.invitation.group)?,
            &recovery.proof,
        )?;
        ensure!(
            self.prepared.len() < 2 || self.prepared.contains_key(&digest),
            "{}",
            t!("gam.session.too_many_candidates")
        );
        self.prepared.insert(
            digest.clone(),
            PreparedProposal {
                state: recovery.state.clone(),
                revision,
                request: recovery.request.clone(),
                digest: digest.clone(),
                recovery,
                votes: BTreeMap::new(),
                sent: false,
            },
        );
        let signature = self
            .identity
            .signer
            .sign_text(&self.view.ack_text(revision, &digest))?;
        self.broadcast(&Content::Ack {
            version,
            epoch,
            revision,
            digest,
            signature,
        })
        .await?;

        Ok(())
    }

    pub(super) fn record_vote(
        &mut self,
        from: String,
        version: u64,
        epoch: u64,
        revision: u64,
        digest: String,
        signature: String,
    ) -> Result<()> {
        if self.is_host()
            && version == self.view.version
            && epoch == self.view.epoch
            && let Some(peer) = self.view.peer(&from)
        {
            crypto::verify(
                &peer.key,
                &self.view.ack_text(revision, &digest),
                &signature,
            )?;
            if let Some(proposal) = self.prepared.get_mut(&digest)
                && proposal.revision == revision
            {
                proposal.votes.insert(from, signature);
            }
        }

        Ok(())
    }

    pub(super) async fn confirm_proposal(&mut self, digest: String) -> Result<()> {
        let proposal = self
            .prepared
            .get(&digest)
            .with_context(|| t!("gam.session.no_candidate"))?;
        if !proposal.sent
            && self
                .view
                .members
                .iter()
                .all(|member| proposal.votes.contains_key(&member.id))
        {
            let message = ClientMessage::Confirm {
                version: self.view.version,
                epoch: self.view.epoch,
                revision: proposal.revision,
                digest: proposal.digest.clone(),
                request: proposal.request.clone(),
                votes: proposal
                    .votes
                    .iter()
                    .map(|(id, signature)| Vote {
                        id: id.clone(),
                        signature: signature.clone(),
                    })
                    .collect(),
            };
            self.send_control(message).await?;
            if let Some(proposal) = self.prepared.get_mut(&digest) {
                proposal.sent = true;
            }
        }

        Ok(())
    }

    pub(super) async fn propose_next_request(&mut self) -> Result<()> {
        if let Some((actor, request, action)) = self.requests.pop_front() {
            let mut state = self.state.clone();
            state.position_ms = self.current_position().0;
            let ids = self.view.ids();
            state.profiles.retain(|id, _| ids.contains(id));
            state.permissions.retain(|id, _| ids.contains(id));
            for id in &ids {
                state
                    .permissions
                    .entry(id.clone())
                    .or_insert(state.default_permissions);
            }
            match state.apply(&actor, &self.view.host, &request, &action) {
                Ok(()) => {
                    state.validate(&ids)?;
                    let revision = self.receipt.revision + 1;
                    let content = Content::Prepare {
                        version: self.view.version,
                        epoch: self.view.epoch,
                        revision,
                        request: request.clone(),
                        state: state.clone(),
                    };
                    let bytes = self.cipher.encrypt(&serde_json::to_vec(&content)?)?;
                    let digest = crypto::digest(&bytes);
                    let mut recovery = Recovery {
                        version: self.view.version,
                        epoch: self.view.epoch,
                        revision,
                        request: request.clone(),
                        digest: digest.clone(),
                        state: state.clone(),
                        proof: String::new(),
                    };
                    recovery.proof = self
                        .identity
                        .signer
                        .sign_text(&recovery.text(&self.invitation.group)?)?;
                    let packet = serde_json::to_vec(&PeerMessage::Encrypted {
                        bytes: crypto::encode(&bytes),
                        proof: recovery.proof.clone(),
                    })?;
                    for id in self.view.ids() {
                        if id != self.identity.id {
                            self.peers
                                .get(&id)
                                .with_context(|| t!("gam.session.connection_recovering"))?
                                .send(&packet)
                                .await?;
                        }
                    }
                    let vote = self
                        .identity
                        .signer
                        .sign_text(&self.view.ack_text(revision, &digest))?;
                    self.prepared.insert(
                        digest.clone(),
                        PreparedProposal {
                            state,
                            revision,
                            request,
                            digest: digest.clone(),
                            recovery,
                            votes: BTreeMap::from([(self.identity.id.clone(), vote)]),
                            sent: false,
                        },
                    );
                    self.pending_digest = Some(digest);
                }
                Err(error) => {
                    if actor == self.identity.id {
                        let _ = self.events.try_send(GamEvent::Error(error.to_string()));
                    } else {
                        self.broadcast(&Content::Reject {
                            to: actor,
                            request,
                            message: error.to_string(),
                        })
                        .await?;
                    }
                }
            }
        }
        Ok(())
    }
}
