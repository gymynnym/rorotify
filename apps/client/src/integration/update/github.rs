use super::ReleaseInfo;
use anyhow::{Context, Result, ensure};
use reqwest::{StatusCode, Url, blocking::Client, header, redirect};
use rust_i18n::t;
use semver::Version;
use serde::Deserialize;
use std::{
    fs,
    io::{self, Read, Seek},
    time::Duration,
};

pub(crate) const RELEASES_PAGE_URL: &str = "https://github.com/gymynnym/rorotify/releases/latest";

const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/gymynnym/rorotify/releases/latest";
const MAX_REDIRECT_HOPS: usize = 5;
const ALLOWED_HOSTS: [&str; 5] = [
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];

#[derive(Debug)]
pub(super) enum FetchLatest {
    NotModified,
    Release {
        release: Box<ReleaseInfo>,
        etag: Option<String>,
    },
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

pub(super) fn platform_label(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("macos", "aarch64") => Some("macos-arm64"),
        ("linux", "x86_64") => Some("linux-x64"),
        ("windows", "x86_64") => Some("windows-x64"),
        _ => None,
    }
}

pub(super) fn parse_client_tag(tag: &str) -> Option<Version> {
    tag.strip_prefix("client-v")
        .and_then(|version| Version::parse(version).ok())
}

pub(super) fn allowed_download_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|host| {
            ALLOWED_HOSTS
                .iter()
                .any(|allowed| host.eq_ignore_ascii_case(allowed))
        })
}

fn validate_url(raw: &str) -> Result<Url> {
    let url = Url::parse(raw).with_context(|| t!("integration.update.download_failed"))?;
    ensure!(
        allowed_download_url(&url),
        "{}",
        t!("integration.update.untrusted_url")
    );
    Ok(url)
}

fn build_http_client(timeout: Duration) -> Result<Client> {
    let policy = redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REDIRECT_HOPS {
            return attempt.error("too many redirects");
        }
        if !allowed_download_url(attempt.url()) {
            return attempt.error("redirect to untrusted host");
        }
        attempt.follow()
    });
    Client::builder()
        .https_only(true)
        .redirect(policy)
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .user_agent(format!("rorotify/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .with_context(|| t!("integration.update.check_failed"))
}

pub(super) fn fetch_latest(etag: Option<&str>, label: &str) -> Result<FetchLatest> {
    let client = build_http_client(Duration::from_secs(20))?;
    let mut request = client
        .get(LATEST_RELEASE_API_URL)
        .header(header::ACCEPT, "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(etag) = etag.filter(|value| !value.is_empty()) {
        request = request.header(header::IF_NONE_MATCH, etag);
    }
    let response = request
        .send()
        .with_context(|| t!("integration.update.check_failed"))?;
    if response.status() == StatusCode::NOT_MODIFIED {
        return Ok(FetchLatest::NotModified);
    }
    ensure!(
        response.status() == StatusCode::OK,
        "{}",
        t!("integration.update.check_failed")
    );
    let next_etag = response
        .headers()
        .get(header::ETAG)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let payload: GithubRelease = response
        .json()
        .with_context(|| t!("integration.update.check_failed"))?;
    let release = parse_release(payload, label)?;
    Ok(FetchLatest::Release {
        release: Box::new(release),
        etag: next_etag,
    })
}

fn parse_release(payload: GithubRelease, label: &str) -> Result<ReleaseInfo> {
    ensure!(
        !payload.draft && !payload.prerelease,
        "{}",
        t!("integration.update.check_failed")
    );
    let version = parse_client_tag(&payload.tag_name)
        .with_context(|| t!("integration.update.check_failed"))?;
    validate_url(&payload.html_url)?;

    let expected_asset = format!("rorotify-{}-{label}.zip", payload.tag_name);
    let asset = payload
        .assets
        .iter()
        .find(|item| item.name == expected_asset)
        .with_context(|| t!("integration.update.asset_missing"))?;
    let checksums = payload
        .assets
        .iter()
        .find(|item| item.name == "SHA256SUMS.txt")
        .with_context(|| t!("integration.update.checksum_missing"))?;
    let signature = payload
        .assets
        .iter()
        .find(|item| item.name == "SHA256SUMS.txt.sig");

    validate_url(&asset.browser_download_url)?;
    validate_url(&checksums.browser_download_url)?;
    if let Some(sig) = signature {
        validate_url(&sig.browser_download_url)?;
    }

    Ok(ReleaseInfo {
        version,
        tag: payload.tag_name,
        html_url: payload.html_url,
        notes: payload.body.trim().to_owned(),
        asset_name: asset.name.clone(),
        asset_url: asset.browser_download_url.clone(),
        checksums_url: checksums.browser_download_url.clone(),
        signature_url: signature.map(|sig| sig.browser_download_url.clone()),
    })
}

pub(super) fn download_bounded_bytes(raw_url: &str, max_bytes: u64) -> Result<Vec<u8>> {
    let url = validate_url(raw_url)?;
    let response = build_http_client(Duration::from_secs(30))?
        .get(url)
        .send()?;
    ensure!(
        response.status() == StatusCode::OK,
        "{}",
        t!("integration.update.download_failed")
    );
    ensure!(
        response.content_length().is_none_or(|len| len <= max_bytes),
        "{}",
        t!("integration.update.archive_invalid")
    );
    let mut buffer = Vec::new();
    let size = io::copy(&mut response.take(max_bytes + 1), &mut buffer)?;
    ensure!(
        size <= max_bytes,
        "{}",
        t!("integration.update.archive_invalid")
    );
    Ok(buffer)
}

pub(super) fn download_bounded_file(raw_url: &str, max_bytes: u64) -> Result<fs::File> {
    let url = validate_url(raw_url)?;
    let response = build_http_client(Duration::from_secs(180))?
        .get(url)
        .send()?;
    ensure!(
        response.status() == StatusCode::OK,
        "{}",
        t!("integration.update.download_failed")
    );
    ensure!(
        response.content_length().is_none_or(|len| len <= max_bytes),
        "{}",
        t!("integration.update.archive_invalid")
    );
    let mut file = tempfile::tempfile()?;
    let size = io::copy(&mut response.take(max_bytes + 1), &mut file)?;
    ensure!(
        size <= max_bytes,
        "{}",
        t!("integration.update.archive_invalid")
    );
    file.rewind()?;
    Ok(file)
}
