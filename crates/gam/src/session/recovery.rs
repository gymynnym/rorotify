use super::SessionActor;
use crate::{
    crypto,
    protocol::{Content, Receipt, Recovery},
};
use anyhow::{Result, ensure};
use rust_i18n::t;

impl SessionActor {
    pub(super) fn verify_recovery(&self, receipt: &Receipt, recovery: &Recovery) -> Result<()> {
        crypto::verify(
            &self.server_key,
            &receipt.text(&self.invitation.group),
            &receipt.signature,
        )?;
        ensure!(
            receipt.version == recovery.version
                && receipt.epoch == recovery.epoch
                && receipt.revision == recovery.revision
                && receipt.request == recovery.request
                && receipt.digest == recovery.digest,
            "{}",
            t!("gam.session.recovery_log_mismatch")
        );
        crypto::verify(
            &receipt.host_key,
            &recovery.text(&self.invitation.group)?,
            &recovery.proof,
        )
    }

    pub(super) async fn recover_missing_commit(&mut self) -> Result<()> {
        if self.cipher.ready() && self.view.committed.revision > self.receipt.revision {
            if self.prepared.contains_key(&self.view.committed.digest) {
                self.apply_commit(self.view.committed.clone())?;
            } else {
                let _ = self
                    .broadcast(&Content::Recover {
                        revision: self.view.committed.revision,
                        digest: self.view.committed.digest.clone(),
                    })
                    .await;
            }
        }

        Ok(())
    }

    pub(super) async fn send_recovery(&mut self, revision: u64, digest: String) -> Result<()> {
        if self.receipt.revision == revision
            && self.receipt.digest == digest
            && let Some(recovery) = self.checkpoint.clone()
        {
            self.broadcast(&Content::Recovered {
                receipt: self.receipt.clone(),
                recovery: Box::new(recovery),
            })
            .await?;
        } else if let Some(prepared) = self.prepared.get(&digest)
            && prepared.revision == revision
        {
            self.broadcast(&Content::Recovered {
                receipt: self.view.committed.clone(),
                recovery: Box::new(prepared.recovery.clone()),
            })
            .await?;
        }

        Ok(())
    }

    pub(super) fn restore_commit(
        &mut self,
        receipt: Receipt,
        mut recovery: Recovery,
    ) -> Result<()> {
        self.verify_recovery(&receipt, &recovery)?;
        if !needs_recovery(&self.view.committed, self.receipt.revision, &receipt)? {
            return Ok(());
        }
        recovery.state.queue.reindex();
        recovery.state.queue.validate()?;
        if self.receipt.revision < receipt.revision {
            self.state = recovery.state.clone();
            self.receipt = receipt;
            self.checkpoint = Some(recovery);
            self.publish();
        }

        Ok(())
    }
}
fn needs_recovery(committed: &Receipt, applied: u64, incoming: &Receipt) -> Result<bool> {
    if incoming.revision <= applied || incoming.revision != committed.revision {
        return Ok(false);
    }
    ensure!(
        incoming.digest == committed.digest,
        "{}",
        t!("gam.session.recovery_version_mismatch")
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_accepts_only_unapplied_current_receipts() {
        let committed = Receipt {
            revision: 3,
            digest: "committed".into(),
            ..Default::default()
        };
        assert!(needs_recovery(&committed, 2, &committed).unwrap());
        assert!(!needs_recovery(&committed, 3, &committed).unwrap());
        for revision in [2, 4] {
            let delayed = Receipt {
                revision,
                ..committed.clone()
            };
            assert!(!needs_recovery(&committed, 1, &delayed).unwrap());
        }
        let conflicting = Receipt {
            digest: "conflicting".into(),
            ..committed.clone()
        };
        assert!(needs_recovery(&committed, 2, &conflicting).is_err());
    }
}
