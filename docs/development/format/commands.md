# Checking and Auto-Formatting

[🇺🇸 English](commands.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](commands.ko-KR.md)

Check formatting without modifying any files:

```sh
mise run format:check
```

If formatting issues are reported, auto-format, inspect the diff, and re-run the check:

```sh
mise run format:write
git diff
mise run format:check
```

Rust tasks use `cargo fmt`, and Go server tasks use `gofmt -s`. The top-level commands cover the Rust client, shared crates, and Go server. To check a single target, run the [per-target task](../../../mise.toml) such as `mise run apps:client:format:check`. Format checks also run in the [pre-commit hook](../git-hooks/checks.md) and in [CI](../ci/workflows.md).
