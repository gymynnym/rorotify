use rust_i18n::t;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Utc};
use serde_json::Value;
use tempfile::Builder;
use toml_edit::{DocumentMut, Item, Table, value};

const DEFAULT_CONFIG: &str = include_str!("../../config/credentials.example.toml");

pub const SPOTIFY_DASHBOARD_URL: &str = "https://developer.spotify.com/dashboard";
pub const SPOTIFY_REDIRECT_URI: &str = "http://127.0.0.1:43821/callback";
pub const SOLOIST_DASHBOARD_URL: &str = "https://developer.spotify.com/dashboard/soloist";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CredentialsDraft {
    pub client_id: String,
    pub soloist_api_key: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialsConfigIssue {
    ReadFailed,
    InvalidFormat,
    MissingClientId,
    InvalidClientId,
    InvalidSoloistApiKey,
}

impl CredentialsConfigIssue {
    pub fn message(self) -> String {
        match self {
            Self::ReadFailed => t!("integration.credentials.read_failed"),
            Self::InvalidFormat => t!("integration.credentials.invalid_format"),
            Self::MissingClientId => t!("integration.credentials.missing_client_id"),
            Self::InvalidClientId => t!("integration.credentials.invalid_client_id"),
            Self::InvalidSoloistApiKey => t!("integration.credentials.invalid_soloist_api_key"),
        }
        .into_owned()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CredentialsConfigStatus {
    Valid,
    Invalid {
        draft: CredentialsDraft,
        issue: CredentialsConfigIssue,
    },
}

pub fn is_valid_spotify_client_id(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn is_valid_soloist_api_key(value: &str) -> bool {
    (16..=512).contains(&value.len())
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'+' | b'/' | b'=')
        })
}

pub struct Credentials {
    pub config_path: PathBuf,
    pub state_path: PathBuf,
    pub client_id: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expiry: Option<DateTime<Utc>>,
    pub soloist_key: Option<String>,
}

impl Credentials {
    pub fn ensure_default_config() -> Result<()> {
        ensure_file(&Self::default_config_path()?, DEFAULT_CONFIG)
    }

    pub fn inspect_config() -> CredentialsConfigStatus {
        match Self::default_config_path() {
            Ok(path) => inspect_config_path(&path),
            Err(_) => CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft::default(),
                issue: CredentialsConfigIssue::ReadFailed,
            },
        }
    }

    pub fn validate_draft(
        draft: &CredentialsDraft,
    ) -> Result<CredentialsDraft, CredentialsConfigIssue> {
        let client_id = draft.client_id.trim();
        let soloist_api_key = draft.soloist_api_key.trim();
        if client_id.is_empty() {
            return Err(CredentialsConfigIssue::MissingClientId);
        }
        if !is_valid_spotify_client_id(client_id) {
            return Err(CredentialsConfigIssue::InvalidClientId);
        }
        if !soloist_api_key.is_empty() && !is_valid_soloist_api_key(soloist_api_key) {
            return Err(CredentialsConfigIssue::InvalidSoloistApiKey);
        }
        Ok(CredentialsDraft {
            client_id: client_id.to_owned(),
            soloist_api_key: soloist_api_key.to_owned(),
        })
    }

    pub fn save_config(draft: &CredentialsDraft) -> Result<()> {
        let config_path = Self::default_config_path()?;
        save_config_to_path(&config_path, draft)
    }

    pub fn load_client_id() -> Result<String> {
        let config_path = Self::default_config_path()?;
        let _ = ensure_file(&config_path, DEFAULT_CONFIG);
        read_client_id(&config_path)
    }

    pub fn save_session(client_id: &str, token: &Value) -> Result<()> {
        let state_path = Self::default_state_path()?;
        let _ = write_session_state(&state_path, Some(client_id), None, token)?;
        Ok(())
    }

    pub fn load() -> Result<Self> {
        let config_path = Self::default_config_path()?;
        let _ = ensure_file(&config_path, DEFAULT_CONFIG);
        Self::from_paths(config_path, Self::default_state_path()?)
    }

    pub(crate) fn default_config_path() -> Result<PathBuf> {
        Ok(dirs::home_dir()
            .with_context(|| t!("integration.credentials.home_dir_missing"))?
            .join(".config")
            .join("rorotify")
            .join("credentials.toml"))
    }

    pub(crate) fn default_state_path() -> Result<PathBuf> {
        Ok(dirs::home_dir()
            .with_context(|| t!("integration.credentials.home_dir_missing"))?
            .join(".local")
            .join("state")
            .join("rorotify")
            .join("credentials.toml"))
    }

    pub(super) fn from_paths(config_path: PathBuf, state_path: PathBuf) -> Result<Self> {
        let config_data: Option<toml::Value> = match fs::read_to_string(&config_path) {
            Ok(text) => Some(
                strip_bom(&text)
                    .parse()
                    .map_err(|_| anyhow!("{}", t!("integration.credentials.invalid_format")))?,
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => anyhow::bail!("{}", t!("integration.credentials.read_failed")),
        };
        let state_text = match fs::read_to_string(&state_path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                anyhow::bail!("{}", t!("integration.credentials.login_required"));
            }
            Err(error) => {
                return Err(error).with_context(|| t!("integration.credentials.state_read_failed"));
            }
        };
        let state_data: toml::Value = strip_bom(&state_text)
            .parse()
            .map_err(|_| anyhow!("{}", t!("integration.credentials.state_invalid_format")))?;
        let state_spotify = state_data
            .get("spotify")
            .with_context(|| t!("integration.credentials.missing_spotify"))?;
        let session = state_spotify
            .get("session")
            .with_context(|| t!("integration.credentials.missing_session"))?;
        let required = |name: &str| -> Result<String> {
            session
                .get(name)
                .and_then(toml::Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .with_context(|| t!("integration.credentials.missing_session_field", name = name))
        };
        let config_spotify = config_data.as_ref().and_then(|d| d.get("spotify"));
        let client_id = session
            .get("client_id")
            .or_else(|| config_spotify.and_then(|s| s.get("client_id")))
            .or_else(|| state_spotify.get("client_id"))
            .and_then(toml::Value::as_str)
            .filter(|s| !s.is_empty())
            .with_context(|| t!("integration.credentials.missing_client_id"))?
            .to_owned();
        let expiry = session.get("expiry").and_then(|v| {
            let text = match v {
                toml::Value::Datetime(d) => d.to_string(),
                toml::Value::String(s) => s.clone(),
                _ => return None,
            };
            DateTime::parse_from_rfc3339(&text)
                .ok()
                .map(|d| d.with_timezone(&Utc))
        });
        let soloist_key = config_data
            .as_ref()
            .and_then(|d| d.get("soloist"))
            .and_then(|s| s.get("api_key"))
            .and_then(toml::Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        Ok(Self {
            config_path,
            state_path,
            client_id,
            access_token: required("access_token")?,
            refresh_token: required("refresh_token")?,
            expiry,
            soloist_key,
        })
    }

    pub fn save_refresh(&mut self, token: &Value) -> Result<()> {
        let (access, refresh, expiry) =
            write_session_state(&self.state_path, None, Some(&self.refresh_token), token)?;
        self.access_token = access;
        self.refresh_token = refresh;
        self.expiry = Some(expiry);
        Ok(())
    }
}

fn inspect_config_path(config_path: &Path) -> CredentialsConfigStatus {
    let text = match fs::read_to_string(config_path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft::default(),
                issue: CredentialsConfigIssue::MissingClientId,
            };
        }
        Err(_) => {
            return CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft::default(),
                issue: CredentialsConfigIssue::ReadFailed,
            };
        }
    };
    let clean = strip_bom(&text);
    let data: toml::Value = match clean.parse() {
        Ok(data) => data,
        Err(_) => {
            return CredentialsConfigStatus::Invalid {
                draft: extract_draft_from_malformed(clean),
                issue: CredentialsConfigIssue::InvalidFormat,
            };
        }
    };

    let mut invalid_type = false;
    let client_id = match data.get("spotify") {
        None => String::new(),
        Some(toml::Value::Table(spotify)) => match spotify.get("client_id") {
            None => String::new(),
            Some(toml::Value::String(value)) => value.trim().to_owned(),
            Some(_) => {
                invalid_type = true;
                String::new()
            }
        },
        Some(_) => {
            invalid_type = true;
            String::new()
        }
    };
    let soloist_api_key = match data.get("soloist") {
        None => String::new(),
        Some(toml::Value::Table(soloist)) => match soloist.get("api_key") {
            None => String::new(),
            Some(toml::Value::String(value)) => value.trim().to_owned(),
            Some(_) => {
                invalid_type = true;
                String::new()
            }
        },
        Some(_) => {
            invalid_type = true;
            String::new()
        }
    };
    let draft = CredentialsDraft {
        client_id,
        soloist_api_key,
    };
    if invalid_type {
        return CredentialsConfigStatus::Invalid {
            draft,
            issue: CredentialsConfigIssue::InvalidFormat,
        };
    }
    match Credentials::validate_draft(&draft) {
        Ok(_) => CredentialsConfigStatus::Valid,
        Err(issue) => CredentialsConfigStatus::Invalid { draft, issue },
    }
}

fn extract_draft_from_malformed(text: &str) -> CredentialsDraft {
    let mut draft = CredentialsDraft::default();
    let mut section = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let header = line.split('#').next().unwrap_or_default().trim();
            if header.starts_with('[') && header.ends_with(']') {
                section = Some(header[1..header.len() - 1].trim());
            }
            continue;
        }
        let Some((raw_key, raw_value)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        let Some(extracted) = parse_loose_toml_string(raw_value) else {
            continue;
        };
        match (section, key) {
            (Some("spotify"), "client_id") => draft.client_id = extracted,
            (None, "client_id") if draft.client_id.is_empty() => draft.client_id = extracted,
            (Some("soloist"), "api_key") => draft.soloist_api_key = extracted,
            (None, "api_key") if draft.soloist_api_key.is_empty() => {
                draft.soloist_api_key = extracted;
            }
            _ => {}
        }
    }
    draft
}

fn parse_loose_toml_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim_start();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let mut out = String::new();
        let mut escaped = false;
        for ch in rest.chars() {
            if escaped {
                out.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                return Some(out.trim().to_owned());
            } else {
                out.push(ch);
            }
        }
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('\'') {
        let end = rest.find('\'')?;
        return Some(rest[..end].trim().to_owned());
    }
    let bare = trimmed.split('#').next()?.trim();
    if !bare.is_empty() && !bare.contains(['[', ']', '{', '}', '"', '\'']) {
        return Some(bare.to_owned());
    }
    None
}

fn save_config_to_path(config_path: &Path, draft: &CredentialsDraft) -> Result<()> {
    let normalized =
        Credentials::validate_draft(draft).map_err(|issue| anyhow!(issue.message()))?;
    let mut document = match fs::read_to_string(config_path) {
        Ok(text) => strip_bom(&text).parse::<DocumentMut>().unwrap_or_else(|_| {
            DEFAULT_CONFIG
                .parse::<DocumentMut>()
                .expect("default config")
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => DEFAULT_CONFIG
            .parse::<DocumentMut>()
            .expect("default config"),
        Err(_) => anyhow::bail!("{}", t!("integration.credentials.read_failed")),
    };

    if !document.get("spotify").is_some_and(Item::is_table) {
        document.insert("spotify", Item::Table(Table::new()));
    }
    if let Some(spotify) = document["spotify"].as_table_mut() {
        set_string_preserving_decor(spotify, "client_id", &normalized.client_id);
    }

    if !normalized.soloist_api_key.is_empty() || document.get("soloist").is_some() {
        if !document.get("soloist").is_some_and(Item::is_table) {
            document.insert("soloist", Item::Table(Table::new()));
        }
        if let Some(soloist) = document["soloist"].as_table_mut() {
            set_string_preserving_decor(soloist, "api_key", &normalized.soloist_api_key);
        }
    }

    let parent = config_path
        .parent()
        .with_context(|| t!("integration.credentials.config_dir_failed"))?;
    fs::create_dir_all(parent).with_context(|| t!("integration.credentials.config_dir_failed"))?;
    let mut temporary = Builder::new()
        .prefix(".credentials-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .with_context(|| t!("integration.credentials.config_save_failed"))?;
    temporary
        .write_all(document.to_string().as_bytes())
        .and_then(|_| temporary.as_file().sync_all())
        .with_context(|| t!("integration.credentials.config_save_failed"))?;
    temporary
        .persist(config_path)
        .map_err(|error| error.error)
        .with_context(|| t!("integration.credentials.config_save_failed"))?;
    Ok(())
}

fn set_string_preserving_decor(table: &mut Table, key: &str, text: &str) {
    let mut next = toml_edit::Value::from(text);
    if let Some(existing) = table.get(key).and_then(Item::as_value) {
        *next.decor_mut() = existing.decor().clone();
    }
    table[key] = Item::Value(next);
}

fn read_client_id(config_path: &Path) -> Result<String> {
    let text = match fs::read_to_string(config_path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            anyhow::bail!("{}", t!("integration.credentials.missing_client_id"));
        }
        Err(_) => anyhow::bail!("{}", t!("integration.credentials.read_failed")),
    };
    let data: toml::Value = strip_bom(&text)
        .parse()
        .map_err(|_| anyhow!("{}", t!("integration.credentials.invalid_format")))?;
    data.get("spotify")
        .and_then(|spotify| spotify.get("client_id"))
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .with_context(|| t!("integration.credentials.missing_client_id"))
}

fn write_session_state(
    state_path: &Path,
    client_id: Option<&str>,
    fallback_refresh: Option<&str>,
    token: &Value,
) -> Result<(String, String, DateTime<Utc>)> {
    let access = token["access_token"]
        .as_str()
        .filter(|value| !value.is_empty())
        .with_context(|| t!("integration.credentials.missing_access_token"))?
        .to_owned();
    let expires = token["expires_in"]
        .as_i64()
        .filter(|seconds| *seconds > 0)
        .with_context(|| t!("integration.credentials.invalid_expiry"))?;
    let refresh = token["refresh_token"]
        .as_str()
        .filter(|value| !value.is_empty())
        .or(fallback_refresh)
        .with_context(|| {
            t!(
                "integration.credentials.missing_session_field",
                name = "refresh_token"
            )
        })?
        .to_owned();
    let expiry = Utc::now() + chrono::Duration::seconds(expires);
    let original = match fs::read_to_string(state_path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(_) => anyhow::bail!("{}", t!("integration.credentials.state_reread_failed")),
    };
    let mut document = strip_bom(&original)
        .parse::<DocumentMut>()
        .map_err(|_| anyhow!("{}", t!("integration.credentials.state_format_failed")))?;
    if !document.get("spotify").is_some_and(Item::is_table_like) {
        let mut spotify = Table::new();
        spotify.set_implicit(true);
        document.insert("spotify", Item::Table(spotify));
    }
    if !document["spotify"]
        .get("session")
        .is_some_and(Item::is_table_like)
    {
        document["spotify"]["session"] = Item::Table(Table::new());
    }
    let session = &mut document["spotify"]["session"];
    if let Some(client_id) = client_id {
        session["client_id"] = value(client_id);
    }
    session["access_token"] = value(access.as_str());
    session["refresh_token"] = value(refresh.as_str());
    session["expiry"] = value(expiry.to_rfc3339());
    if let Some(scope) = token["scope"].as_str() {
        session["scope"] = value(scope);
    }
    let parent = state_path
        .parent()
        .with_context(|| t!("integration.credentials.state_dir_failed"))?;
    fs::create_dir_all(parent).with_context(|| t!("integration.credentials.state_dir_failed"))?;
    let mut temporary = Builder::new()
        .prefix(".credentials-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .with_context(|| t!("integration.credentials.state_create_failed"))?;
    temporary
        .write_all(document.to_string().as_bytes())
        .and_then(|_| temporary.as_file().sync_all())
        .with_context(|| t!("integration.credentials.state_save_failed"))?;
    temporary
        .persist(state_path)
        .map_err(|error| error.error)
        .with_context(|| t!("integration.credentials.state_save_failed"))?;
    Ok((access, refresh, expiry))
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn ensure_file(path: &Path, defaults: &str) -> Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(mut file) => {
            file.write_all(defaults.as_bytes())?;
            file.sync_all()?;
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fixture {
        root: PathBuf,
        config: PathBuf,
        state: PathBuf,
    }

    impl Fixture {
        fn new(config_text: &str, state_text: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "rorotify-credentials-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let config_dir = root.join("config");
            let state_dir = root.join("state");
            fs::create_dir_all(&config_dir).unwrap();
            fs::create_dir_all(&state_dir).unwrap();
            let config = config_dir.join("credentials.toml");
            let state = state_dir.join("credentials.toml");
            fs::write(&config, config_text).unwrap();
            fs::write(&state, state_text).unwrap();
            Self {
                root,
                config,
                state,
            }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn refresh_updates_state_file_only_and_preserves_config_and_other_fields() {
        let config_text = "[soloist]\napi_key = 'test-key'\n[spotify]\nclient_id = 'test-client'\n";
        let state_text = "[spotify.session]\naccess_token = 'old-access'\nrefresh_token = 'old-refresh'\ncustom = 'preserved'\n";
        let fixture = Fixture::new(config_text, state_text);
        let mut credentials =
            Credentials::from_paths(fixture.config.clone(), fixture.state.clone()).unwrap();
        credentials
            .save_refresh(&json!({"access_token":"new-access", "expires_in":3600}))
            .unwrap();
        let restored =
            Credentials::from_paths(fixture.config.clone(), fixture.state.clone()).unwrap();
        assert_eq!(restored.client_id, "test-client");
        assert_eq!(restored.access_token, "new-access");
        assert_eq!(restored.refresh_token, "old-refresh");
        assert_eq!(restored.soloist_key.as_deref(), Some("test-key"));
        assert!(restored.expiry.unwrap() > Utc::now());
        assert_eq!(fs::read_to_string(&fixture.config).unwrap(), config_text);
        let document: toml::Value = fs::read_to_string(&fixture.state).unwrap().parse().unwrap();
        assert_eq!(
            document["spotify"]["session"]["custom"].as_str(),
            Some("preserved")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&fixture.state).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn missing_sections_return_errors_without_panicking() {
        let fixture = Fixture::new("[soloist]\napi_key = 'private-test-key'\n", "");
        let error = Credentials::from_paths(fixture.config.clone(), fixture.state.clone())
            .err()
            .unwrap()
            .to_string();
        assert!(!error.contains("private-test-key"));
    }

    #[test]
    fn malformed_credentials_do_not_expose_file_contents() {
        let fixture = Fixture::new(
            "api_key = 'private-test-key'\ninvalid = [",
            "[spotify.session]\naccess_token = 'a'\nrefresh_token = 'b'\n",
        );
        let error = Credentials::from_paths(fixture.config.clone(), fixture.state.clone())
            .err()
            .unwrap()
            .to_string();
        assert!(!error.contains("private-test-key"));

        let fixture = Fixture::new(
            "[spotify]\nclient_id = 'test-client'\n",
            "access_token = 'private-state-secret'\ninvalid = [",
        );
        let error = Credentials::from_paths(fixture.config.clone(), fixture.state.clone())
            .err()
            .unwrap()
            .to_string();
        assert!(!error.contains("private-state-secret"));
    }

    #[test]
    fn ensure_config_and_save_session_create_missing_directories_and_handle_bom() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir
            .path()
            .join(".config")
            .join("rorotify")
            .join("credentials.toml");
        let state_path = dir
            .path()
            .join(".local")
            .join("state")
            .join("rorotify")
            .join("credentials.toml");

        ensure_file(&config_path, DEFAULT_CONFIG).unwrap();
        let created_config = fs::read_to_string(&config_path).unwrap();
        assert_eq!(created_config, DEFAULT_CONFIG);
        assert!(read_client_id(&config_path).is_err());
        assert!(!state_path.exists());
        assert!(Credentials::from_paths(config_path.clone(), state_path.clone()).is_err());

        let custom_config = "\u{feff}[spotify]\nclient_id = 'existing'\n";
        fs::write(&config_path, custom_config).unwrap();
        ensure_file(&config_path, DEFAULT_CONFIG).unwrap();
        assert_eq!(fs::read_to_string(&config_path).unwrap(), custom_config);
        assert_eq!(read_client_id(&config_path).unwrap(), "existing");

        write_session_state(
            &state_path,
            Some("existing"),
            None,
            &json!({
                "access_token": "tok",
                "refresh_token": "ref",
                "expires_in": 3600,
                "scope": "user-library-read"
            }),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for path in [&config_path, &state_path] {
                assert_eq!(
                    fs::metadata(path).unwrap().permissions().mode() & 0o777,
                    0o600
                );
            }
        }
        let loaded = Credentials::from_paths(config_path, state_path).unwrap();
        assert_eq!(loaded.client_id, "existing");
        assert_eq!(loaded.access_token, "tok");
        assert_eq!(loaded.refresh_token, "ref");
    }

    #[test]
    fn inspect_config_validates_format_and_preserves_existing_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.toml");
        let valid_client = "0123456789abcdef0123456789ABCDEF";
        let valid_soloist = "soloist_key-0123456789ABCDEF==";

        assert_eq!(
            inspect_config_path(&path),
            CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft::default(),
                issue: CredentialsConfigIssue::MissingClientId,
            }
        );

        fs::write(&path, DEFAULT_CONFIG).unwrap();
        assert_eq!(
            inspect_config_path(&path),
            CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft::default(),
                issue: CredentialsConfigIssue::MissingClientId,
            }
        );

        fs::write(
            &path,
            format!("[spotify]\nclient_id = \"{valid_client}\"\n"),
        )
        .unwrap();
        assert_eq!(inspect_config_path(&path), CredentialsConfigStatus::Valid);

        fs::write(
            &path,
            format!(
                "[spotify]\nclient_id = \"{valid_client}\"\n[soloist]\napi_key = \"{valid_soloist}\"\n"
            ),
        )
        .unwrap();
        assert_eq!(inspect_config_path(&path), CredentialsConfigStatus::Valid);

        fs::write(
            &path,
            format!(
                "[spotify]\nclient_id = \"not-hex\"\n[soloist]\napi_key = \"{valid_soloist}\"\n"
            ),
        )
        .unwrap();
        assert_eq!(
            inspect_config_path(&path),
            CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft {
                    client_id: "not-hex".into(),
                    soloist_api_key: valid_soloist.into(),
                },
                issue: CredentialsConfigIssue::InvalidClientId,
            }
        );

        fs::write(
            &path,
            format!(
                "[spotify]\nclient_id = \"{valid_client}\"\n[soloist]\napi_key = \"bad key!\"\n"
            ),
        )
        .unwrap();
        assert_eq!(
            inspect_config_path(&path),
            CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft {
                    client_id: valid_client.into(),
                    soloist_api_key: "bad key!".into(),
                },
                issue: CredentialsConfigIssue::InvalidSoloistApiKey,
            }
        );

        fs::write(
            &path,
            format!(
                "[spotify]\nclient_id = '{valid_client}'\nbroken = [\n[soloist]\napi_key = \"{valid_soloist}\"\n"
            ),
        )
        .unwrap();
        assert_eq!(
            inspect_config_path(&path),
            CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft {
                    client_id: valid_client.into(),
                    soloist_api_key: valid_soloist.into(),
                },
                issue: CredentialsConfigIssue::InvalidFormat,
            }
        );

        fs::write(
            &path,
            format!("[spotify]\nclient_id = \"{valid_client}\"\n[soloist]\napi_key = 42\n"),
        )
        .unwrap();
        assert_eq!(
            inspect_config_path(&path),
            CredentialsConfigStatus::Invalid {
                draft: CredentialsDraft {
                    client_id: valid_client.into(),
                    soloist_api_key: String::new(),
                },
                issue: CredentialsConfigIssue::InvalidFormat,
            }
        );
    }

    #[test]
    fn save_config_writes_valid_credentials_preserves_comments_and_repairs_broken_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir
            .path()
            .join(".config")
            .join("rorotify")
            .join("credentials.toml");
        let valid_client = "0123456789abcdef0123456789abcdef";
        let valid_soloist = "soloist_key_0123456789abcdef";

        ensure_file(&path, DEFAULT_CONFIG).unwrap();
        save_config_to_path(
            &path,
            &CredentialsDraft {
                client_id: format!("  {valid_client}  "),
                soloist_api_key: format!(" {valid_soloist} "),
            },
        )
        .unwrap();

        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("https://developer.spotify.com/dashboard"));
        assert!(saved.contains("https://developer.spotify.com/dashboard/soloist"));
        assert_eq!(inspect_config_path(&path), CredentialsConfigStatus::Valid);
        assert_eq!(read_client_id(&path).unwrap(), valid_client);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }

        fs::write(&path, "broken = [\n").unwrap();
        save_config_to_path(
            &path,
            &CredentialsDraft {
                client_id: valid_client.into(),
                soloist_api_key: String::new(),
            },
        )
        .unwrap();
        assert_eq!(inspect_config_path(&path), CredentialsConfigStatus::Valid);
    }
}
