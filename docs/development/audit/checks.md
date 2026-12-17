# Audit Tools and Diagnostic Handling

[🇺🇸 English](checks.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](checks.ko-KR.md)

For Rust, cargo-deny checks security advisories, dependency bans, licenses, and sources. The policy is managed in [deny.toml](../../../deny.toml). For the Go server, govulncheck analyzes whether vulnerable code is actually called.

```sh
mise run audit
mise run apps:client:audit
mise run apps:server:audit
```

The top-level `mise run audit` task also runs in the [pre-push hook](../git-hooks/checks.md) and in [CI](../ci/workflows.md). Fetching advisory databases may require network access. If a check fails, inspect how the dependency is pulled in and review the diagnostic to consider updating or replacing it. If an exception is necessary, document the specific reason in the configuration. Never add an exception solely to make the check pass.
