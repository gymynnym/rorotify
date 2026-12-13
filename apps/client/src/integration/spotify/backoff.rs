use rust_i18n::t;
use std::{
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
static LIMITS: LazyLock<Mutex<RateLimitRegistry>> =
    LazyLock::new(|| Mutex::new(RateLimitRegistry::default()));
#[derive(Default)]
struct RateLimitRegistry {
    entries: Vec<(PathBuf, Option<String>, Cooldown)>,
}
#[derive(Clone, Copy)]
pub(super) struct Cooldown {
    pub until: Instant,
    pub quota: bool,
}
impl RateLimitRegistry {
    fn get(&mut self, account: &Path, path: &str, now: Instant) -> Option<Cooldown> {
        self.entries.retain(|(_, _, entry)| entry.until > now);
        let endpoint = path.split('?').next().unwrap_or(path);
        self.entries
            .iter()
            .filter(|(owner, scope, _)| {
                owner == account && scope.as_deref().is_none_or(|scope| scope == endpoint)
            })
            .map(|(_, _, entry)| *entry)
            .max_by_key(|entry| entry.until)
    }
    fn insert(&mut self, account: &Path, path: &str, delay: u64, quota: bool, now: Instant) {
        let scope = quota.then(|| path.split('?').next().unwrap_or(path).to_owned());
        self.entries.retain(|(owner, key, entry)| {
            entry.until > now && !(owner == account && key == &scope)
        });
        self.entries.push((
            account.to_owned(),
            scope,
            Cooldown {
                until: now
                    .checked_add(Duration::from_secs(delay.max(1)))
                    .unwrap_or(now + Duration::from_secs(31_536_000)),
                quota,
            },
        ));
    }
}
pub(super) fn get(account: &Path, path: &str) -> Option<Cooldown> {
    LIMITS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(account, path, Instant::now())
}
pub(super) fn register(account: &Path, path: &str, delay: u64, quota: bool) {
    LIMITS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(account, path, delay, quota, Instant::now());
}
pub(super) fn message(path: &str, delay: u64, quota: bool) -> String {
    let operation = match path.split('?').next().unwrap_or(path) {
        "me/player" => t!("integration.backoff.op_player"),
        "me/player/devices" => t!("integration.backoff.op_devices"),
        "me" => t!("integration.backoff.op_profile"),
        _ => t!("integration.backoff.op_library"),
    };
    if quota {
        t!(
            "integration.backoff.quota_exceeded",
            operation = operation,
            delay = delay
        )
        .into_owned()
    } else {
        t!(
            "integration.backoff.rate_limited",
            operation = operation,
            delay = delay
        )
        .into_owned()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quota_is_endpoint_scoped_and_rate_limits_are_shared_until_retry_after() {
        let mut registry = RateLimitRegistry::default();
        let now = Instant::now();
        let account = Path::new("account");
        registry.insert(account, "me/player", 7200, true, now);
        assert!(
            registry
                .get(account, "me/player", now + Duration::from_secs(3601))
                .is_some()
        );
        assert!(registry.get(account, "me", now).is_none());
        assert!(registry.get(account, "me/player/devices", now).is_none());
        registry.insert(account, "me/player/devices", 20, false, now);
        assert!(
            registry
                .get(account, "me", now + Duration::from_secs(19))
                .is_some()
        );
        assert!(
            registry
                .get(account, "me", now + Duration::from_secs(20))
                .is_none()
        );
        assert!(
            registry
                .get(Path::new("another-account"), "me/player", now)
                .is_none()
        );
    }
}
