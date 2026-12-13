use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use rust_i18n::t;
use sha2::{Digest, Sha256};
use std::io::Read;

pub(super) const DOMAIN_PREFIX: &[u8] = b"rorotify-client-update-v1\n";
const EMBEDDED_PUBLIC_KEY: &str = include_str!("../../../config/update-public-key.txt");

pub(crate) fn configured_public_key() -> Option<&'static str> {
    let candidate = option_env!("ROROTIFY_UPDATE_PUBLIC_KEY").unwrap_or(EMBEDDED_PUBLIC_KEY);
    let trimmed = candidate.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

pub(super) fn verify_checksums_signature(
    checksums: &[u8],
    signature_b64: &str,
    public_key_b64: &str,
) -> Result<()> {
    let key_bytes = decode_fixed::<32>(public_key_b64)
        .with_context(|| t!("integration.update.signing_key_missing"))?;
    let verifying_key = VerifyingKey::from_bytes(&key_bytes)
        .map_err(|_| anyhow::anyhow!("{}", t!("integration.update.signing_key_missing")))?;
    let sig_bytes = decode_fixed::<64>(signature_b64)
        .with_context(|| t!("integration.update.signature_invalid"))?;
    let signature = Signature::from_bytes(&sig_bytes);

    let mut payload = Vec::with_capacity(DOMAIN_PREFIX.len() + checksums.len());
    payload.extend_from_slice(DOMAIN_PREFIX);
    payload.extend_from_slice(checksums);
    verifying_key
        .verify_strict(&payload, &signature)
        .map_err(|_| anyhow::anyhow!("{}", t!("integration.update.signature_invalid")))
}

pub(super) fn extract_expected_sha256(checksums_text: &str, asset_name: &str) -> Result<[u8; 32]> {
    let mut found: Option<[u8; 32]> = None;
    for raw_line in checksums_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((hex_part, name_part)) = split_checksum_line(line) else {
            bail!("{}", t!("integration.update.checksum_invalid"));
        };
        if name_part == asset_name {
            ensure!(
                found.is_none(),
                "{}",
                t!("integration.update.checksum_invalid")
            );
            found = Some(parse_sha256_hex(hex_part)?);
        }
    }
    found.with_context(|| t!("integration.update.checksum_missing"))
}

pub(super) fn verify_stream_sha256(mut reader: impl Read, expected: [u8; 32]) -> Result<()> {
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let actual: [u8; 32] = hasher.finalize().into();
    ensure!(
        actual == expected,
        "{}",
        t!("integration.update.checksum_mismatch")
    );
    Ok(())
}

fn split_checksum_line(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.splitn(2, char::is_whitespace);
    let hex_part = parts.next()?;
    let rest = parts.next()?.trim_start();
    let filename = rest.strip_prefix('*').unwrap_or(rest);
    if hex_part.is_empty() || filename.is_empty() {
        return None;
    }
    Some((hex_part, filename))
}

fn parse_sha256_hex(hex: &str) -> Result<[u8; 32]> {
    let bytes = hex.as_bytes();
    ensure!(
        bytes.len() == 64,
        "{}",
        t!("integration.update.checksum_invalid")
    );
    let mut out = [0u8; 32];
    for (index, slot) in out.iter_mut().enumerate() {
        let high = hex_nibble(bytes[index * 2])?;
        let low = hex_nibble(bytes[index * 2 + 1])?;
        *slot = (high << 4) | low;
    }
    Ok(out)
}

fn hex_nibble(byte: u8) -> Result<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => bail!("{}", t!("integration.update.checksum_invalid")),
    }
}

fn decode_fixed<const N: usize>(encoded: &str) -> Result<[u8; N]> {
    let decoded = STANDARD.decode(encoded.trim())?;
    let array: [u8; N] = decoded
        .try_into()
        .map_err(|_| anyhow::anyhow!("unexpected byte length"))?;
    Ok(array)
}
