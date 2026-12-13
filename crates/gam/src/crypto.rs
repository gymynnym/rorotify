use ::tls_codec::{Deserialize as _, Serialize as _};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openmls::{
    prelude::*,
    schedule::{ExternalPsk, PreSharedKeyId, Psk},
};
use openmls_libcrux_crypto::Provider;
use openmls_traits::{
    OpenMlsProvider,
    crypto::OpenMlsCrypto,
    signatures::{Signer, SignerError},
    types::SignatureScheme,
};
use rand::RngCore;
use rust_i18n::t;
use sha2::{Digest, Sha384};
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const SUITE: Ciphersuite = Ciphersuite::MLS_128_MLKEM768X25519_CHACHA20POLY1305_SHA384_MLDSA44;
pub const PROTOCOL: &str = "rorotify-gam-mls-pq-1";

pub fn encode(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}
pub fn decode(text: &str) -> Result<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(text)
        .with_context(|| t!("gam.crypto.invalid_data"))
}
pub fn identifier() -> String {
    let mut bytes = [0; 24];
    rand::rng().fill_bytes(&mut bytes);
    encode(&bytes)
}
pub fn digest(bytes: &[u8]) -> String {
    encode(&Sha384::digest(bytes))
}
pub fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Invitation {
    pub group: String,
    secret: [u8; 32],
}
impl Invitation {
    pub fn create() -> Self {
        let mut secret = [0; 32];
        rand::rng().fill_bytes(&mut secret);
        Self {
            group: identifier(),
            secret,
        }
    }
    pub fn parse(text: &str) -> Result<Self> {
        let uri =
            url::Url::parse(text.trim()).with_context(|| t!("gam.crypto.check_invite_url"))?;
        ensure!(
            uri.scheme() == "rorotify" && uri.host_str() == Some("gam") && uri.query().is_none(),
            "{}",
            t!("gam.crypto.check_invite_url")
        );
        let group = uri.path().trim_start_matches('/').to_owned();
        ensure!(valid_id(&group), "{}", t!("gam.crypto.invalid_group_id"));
        let fragment = uri
            .fragment()
            .and_then(|v| v.strip_prefix("invite="))
            .with_context(|| t!("gam.crypto.invite_secret_required"))?;
        let secret = decode(fragment)?
            .try_into()
            .map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.invalid_invite_secret")))?;
        Ok(Self { group, secret })
    }
    pub fn url(&self) -> String {
        format!(
            "rorotify://gam/{}#invite={}",
            self.group,
            encode(&self.secret)
        )
    }
    pub fn proof_key(&self) -> SigningKey {
        SigningKey::from_seed(self.secret)
    }
}

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SigningKey {
    seed: [u8; 32],
    #[zeroize(skip)]
    public: Vec<u8>,
}
impl SigningKey {
    pub fn create() -> Self {
        let mut seed = [0; 32];
        rand::rng().fill_bytes(&mut seed);
        Self::from_seed(seed)
    }
    pub fn from_seed(seed: [u8; 32]) -> Self {
        let public = libcrux_ml_dsa::ml_dsa_44::generate_key_pair(seed)
            .verification_key
            .as_slice()
            .to_vec();
        Self { seed, public }
    }
    pub fn public(&self) -> String {
        encode(&self.public)
    }
    pub fn sign_bytes(&self, message: &[u8]) -> Result<Vec<u8>> {
        let provider =
            Provider::new().map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.init_failed")))?;
        provider
            .crypto()
            .sign(SignatureScheme::MLDSA44, message, &self.seed)
            .map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.sign_failed")))
    }
    pub fn sign_text(&self, message: &str) -> Result<String> {
        Ok(encode(&self.sign_bytes(message.as_bytes())?))
    }
}
impl Signer for SigningKey {
    fn sign(&self, payload: &[u8]) -> std::result::Result<Vec<u8>, SignerError> {
        self.sign_bytes(payload)
            .map_err(|_| SignerError::SigningError)
    }
    fn signature_scheme(&self) -> SignatureScheme {
        SignatureScheme::MLDSA44
    }
}
pub fn verify(public: &str, message: &str, signature: &str) -> Result<()> {
    let provider =
        Provider::new().map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.init_failed")))?;
    provider
        .crypto()
        .verify_signature(
            SignatureScheme::MLDSA44,
            message.as_bytes(),
            &decode(public)?,
            &decode(signature)?,
        )
        .map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.verify_signature_failed")))
}

pub struct Cipher {
    provider: Provider,
    pub id: String,
    pub signer: SigningKey,
    group: Option<MlsGroup>,
    invitation: Invitation,
}
pub enum Received {
    Application { sender: String, bytes: Vec<u8> },
    Membership,
}
impl Cipher {
    pub fn new(
        id: String,
        signer: SigningKey,
        invitation: Invitation,
        creator: bool,
    ) -> Result<Self> {
        ensure!(valid_id(&id), "{}", t!("gam.crypto.invalid_member_id"));
        let provider =
            Provider::new().map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.init_failed")))?;
        provider
            .crypto()
            .supports(SUITE)
            .map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.unsupported_pq_suite")))?;
        let psk = Self::psk(&provider, &invitation)?;
        psk.store(&provider, &invitation.secret).map_err(|e| {
            anyhow::anyhow!(
                "{}",
                t!("gam.crypto.init_join_key_failed", error = format!("{e:?}"))
            )
        })?;
        let group = if creator {
            Some(
                MlsGroup::new_with_group_id(
                    &provider,
                    &signer,
                    &MlsGroupCreateConfig::builder()
                        .ciphersuite(SUITE)
                        .use_ratchet_tree_extension(true)
                        .wire_format_policy(PURE_CIPHERTEXT_WIRE_FORMAT_POLICY)
                        .sender_ratchet_configuration(SenderRatchetConfiguration::new(64, 1000))
                        .build(),
                    GroupId::from_slice(invitation.group.as_bytes()),
                    Self::credential(&id, &signer),
                )
                .map_err(|e| {
                    anyhow::anyhow!(
                        "{}",
                        t!("gam.crypto.create_group_failed", error = format!("{e:?}"))
                    )
                })?,
            )
        } else {
            None
        };
        Ok(Self {
            provider,
            id,
            signer,
            group,
            invitation,
        })
    }
    fn psk(provider: &Provider, invitation: &Invitation) -> Result<PreSharedKeyId> {
        PreSharedKeyId::new(
            SUITE,
            provider.crypto(),
            Psk::External(ExternalPsk::new(invitation.group.as_bytes().to_vec())),
        )
        .map_err(|e| {
            anyhow::anyhow!(
                "{}",
                t!(
                    "gam.crypto.create_join_key_failed",
                    error = format!("{e:?}")
                )
            )
        })
    }
    fn credential(id: &str, signer: &SigningKey) -> CredentialWithKey {
        CredentialWithKey {
            credential: BasicCredential::new(id.as_bytes().to_vec()).into(),
            signature_key: signer.public.clone().into(),
        }
    }
    pub fn epoch(&self) -> u64 {
        self.group.as_ref().map(|g| g.epoch().as_u64()).unwrap_or(0)
    }
    pub fn ready(&self) -> bool {
        self.group.is_some()
    }
    pub fn key_package(&self) -> Result<Vec<u8>> {
        let kp = KeyPackage::builder()
            .build(
                SUITE,
                &self.provider,
                &self.signer,
                Self::credential(&self.id, &self.signer),
            )
            .map_err(|e| {
                anyhow::anyhow!(
                    "{}",
                    t!(
                        "gam.crypto.create_join_info_failed",
                        error = format!("{e:?}")
                    )
                )
            })?;
        Ok(kp.key_package().tls_serialize_detached()?)
    }
    pub fn add(
        &mut self,
        package: &[u8],
        expected_id: &str,
        expected_key: &str,
    ) -> Result<(Vec<u8>, Vec<u8>)> {
        let kp = KeyPackageIn::tls_deserialize_exact(package)?
            .validate(self.provider.crypto(), ProtocolVersion::Mls10)
            .map_err(|e| {
                anyhow::anyhow!(
                    "{}",
                    t!(
                        "gam.crypto.verify_join_info_failed",
                        error = format!("{e:?}")
                    )
                )
            })?;
        ensure!(
            kp.ciphersuite() == SUITE,
            "{}",
            t!("gam.crypto.ciphersuite_mismatch")
        );
        ensure!(
            kp.leaf_node().credential().serialized_content() == expected_id.as_bytes(),
            "{}",
            t!("gam.crypto.member_auth_mismatch")
        );
        ensure!(
            kp.leaf_node().signature_key().as_slice() == decode(expected_key)?,
            "{}",
            t!("gam.crypto.member_pubkey_mismatch")
        );
        let psk = Self::psk(&self.provider, &self.invitation)?;
        let group = self
            .group
            .as_mut()
            .with_context(|| t!("gam.crypto.missing_group"))?;
        group
            .propose_pre_shared_key_by_value(&self.provider, &self.signer, psk)
            .map_err(|e| {
                anyhow::anyhow!(
                    "{}",
                    t!(
                        "gam.crypto.propose_join_key_failed",
                        error = format!("{e:?}")
                    )
                )
            })?;
        let (commit, welcome, _) = group
            .add_members(&self.provider, &self.signer, &[kp])
            .map_err(|e| {
                anyhow::anyhow!(
                    "{}",
                    t!("gam.crypto.add_member_failed", error = format!("{e:?}"))
                )
            })?;
        let result = (
            commit.tls_serialize_detached()?,
            welcome.tls_serialize_detached()?,
        );
        group.merge_pending_commit(&self.provider).map_err(|e| {
            anyhow::anyhow!(
                "{}",
                t!("gam.crypto.commit_member_failed", error = format!("{e:?}"))
            )
        })?;
        Ok(result)
    }
    pub fn join(&mut self, bytes: &[u8]) -> Result<()> {
        ensure!(
            self.group.is_none(),
            "{}",
            t!("gam.crypto.already_in_group")
        );
        let MlsMessageBodyIn::Welcome(welcome) =
            MlsMessageIn::tls_deserialize_exact(bytes)?.extract()
        else {
            bail!("{}", t!("gam.crypto.invalid_join_message"));
        };
        let group = StagedWelcome::new_from_welcome(
            &self.provider,
            &MlsGroupJoinConfig::builder()
                .use_ratchet_tree_extension(true)
                .wire_format_policy(PURE_CIPHERTEXT_WIRE_FORMAT_POLICY)
                .sender_ratchet_configuration(SenderRatchetConfiguration::new(64, 1000))
                .build(),
            welcome,
            None,
        )
        .map_err(|e| {
            anyhow::anyhow!(
                "{}",
                t!(
                    "gam.crypto.verify_join_message_failed",
                    error = format!("{e:?}")
                )
            )
        })?
        .into_group(&self.provider)
        .map_err(|e| {
            anyhow::anyhow!(
                "{}",
                t!("gam.crypto.join_group_failed", error = format!("{e:?}"))
            )
        })?;
        ensure!(
            group.ciphersuite() == SUITE
                && group.group_id().as_slice() == self.invitation.group.as_bytes(),
            "{}",
            t!("gam.crypto.group_suite_mismatch")
        );
        self.group = Some(group);
        Ok(())
    }
    pub fn encrypt(&mut self, bytes: &[u8]) -> Result<Vec<u8>> {
        let group = self
            .group
            .as_mut()
            .with_context(|| t!("gam.crypto.not_connected"))?;
        Ok(group
            .create_message(&self.provider, &self.signer, bytes)
            .map_err(|e| {
                anyhow::anyhow!(
                    "{}",
                    t!("gam.crypto.encrypt_failed", error = format!("{e:?}"))
                )
            })?
            .tls_serialize_detached()?)
    }
    pub fn receive(&mut self, bytes: &[u8], expected_sender: &str) -> Result<Received> {
        let message = MlsMessageIn::tls_deserialize_exact(bytes)?
            .try_into_protocol_message()
            .map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.invalid_message_format")))?;
        let group = self
            .group
            .as_mut()
            .with_context(|| t!("gam.crypto.not_connected"))?;
        let processed = group
            .process_message(&self.provider, message)
            .map_err(|e| {
                anyhow::anyhow!(
                    "{}",
                    t!("gam.crypto.auth_message_failed", error = format!("{e:?}"))
                )
            })?;
        let sender = std::str::from_utf8(processed.credential().serialized_content())?.to_owned();
        ensure!(
            sender == expected_sender,
            "{}",
            t!("gam.crypto.sender_mismatch")
        );
        match processed.into_content() {
            ProcessedMessageContent::ApplicationMessage(app) => Ok(Received::Application {
                sender,
                bytes: app.into_bytes(),
            }),
            ProcessedMessageContent::StagedCommitMessage(commit) => {
                group
                    .merge_staged_commit(&self.provider, *commit)
                    .map_err(|e| {
                        anyhow::anyhow!(
                            "{}",
                            t!(
                                "gam.crypto.apply_key_update_failed",
                                error = format!("{e:?}")
                            )
                        )
                    })?;
                Ok(Received::Membership)
            }
            _ => bail!("{}", t!("gam.crypto.unsupported_message")),
        }
    }
    pub fn message_epoch(bytes: &[u8]) -> Result<u64> {
        Ok(MlsMessageIn::tls_deserialize_exact(bytes)?
            .try_into_protocol_message()
            .map_err(|_| anyhow::anyhow!("{}", t!("gam.crypto.invalid_message_format")))?
            .epoch()
            .as_u64())
    }
    pub fn remove(&mut self, departed: &[String]) -> Result<Option<Vec<u8>>> {
        let group = self
            .group
            .as_mut()
            .with_context(|| t!("gam.crypto.not_connected"))?;
        let leaves: Vec<_> = group
            .members()
            .filter(|m| {
                departed
                    .iter()
                    .any(|id| m.credential.serialized_content() == id.as_bytes())
            })
            .map(|m| m.index)
            .collect();
        if leaves.is_empty() {
            return Ok(None);
        }
        let (commit, _, _) = group
            .remove_members(&self.provider, &self.signer, &leaves)
            .map_err(|e| {
                anyhow::anyhow!(
                    "{}",
                    t!("gam.crypto.remove_member_failed", error = format!("{e:?}"))
                )
            })?;
        let bytes = commit.tls_serialize_detached()?;
        group.merge_pending_commit(&self.provider).map_err(|e| {
            anyhow::anyhow!(
                "{}",
                t!("gam.crypto.commit_removal_failed", error = format!("{e:?}"))
            )
        })?;
        Ok(Some(bytes))
    }
    pub fn members(&self) -> Vec<String> {
        self.group
            .as_ref()
            .map(|g| {
                g.members()
                    .filter_map(|m| {
                        String::from_utf8(m.credential.serialized_content().to_vec()).ok()
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pq_group_authenticates_invitation_and_rotates_after_departure() {
        let invite = Invitation::create();
        let mut a = Cipher::new(identifier(), SigningKey::create(), invite.clone(), true).unwrap();
        let mut b = Cipher::new(identifier(), SigningKey::create(), invite.clone(), false).unwrap();
        let mut c = Cipher::new(identifier(), SigningKey::create(), invite.clone(), false).unwrap();
        let (_, welcome) = a
            .add(&b.key_package().unwrap(), &b.id, &b.signer.public())
            .unwrap();
        b.join(&welcome).unwrap();
        let (commit, welcome) = a
            .add(&c.key_package().unwrap(), &c.id, &c.signer.public())
            .unwrap();
        b.receive(&commit, &a.id).unwrap();
        c.join(&welcome).unwrap();
        let ciphertext = a.encrypt(b"private queue").unwrap();
        assert!(!String::from_utf8_lossy(&ciphertext).contains("private queue"));
        assert!(
            matches!(b.receive(&ciphertext, &a.id).unwrap(), Received::Application { bytes, .. } if bytes == b"private queue")
        );
        assert!(b.receive(&ciphertext, &a.id).is_err());
        let commit = a.remove(&[c.id.clone()]).unwrap().unwrap();
        b.receive(&commit, &a.id).unwrap();
        assert!(c.receive(&a.encrypt(b"new epoch").unwrap(), &a.id).is_err());
        let mut wrong = Invitation::create();
        wrong.group = invite.group.clone();
        let mut intruder = Cipher::new(identifier(), SigningKey::create(), wrong, false).unwrap();
        let (_, welcome) = a
            .add(
                &intruder.key_package().unwrap(),
                &intruder.id,
                &intruder.signer.public(),
            )
            .unwrap();
        assert!(intruder.join(&welcome).is_err());
    }
    #[test]
    fn invitation_and_signatures_reject_tampering() {
        let invite = Invitation::create();
        assert!(valid_id(&invite.group));
        assert_eq!(
            Invitation::parse(&invite.url()).unwrap().url(),
            invite.url()
        );
        assert!(Invitation::parse("rorotify://gam/demo-session").is_err());
        let key = invite.proof_key();
        let sig = key.sign_text("join challenge").unwrap();
        verify(&key.public(), "join challenge", &sig).unwrap();
        assert!(verify(&key.public(), "different challenge", &sig).is_err());
    }
}
