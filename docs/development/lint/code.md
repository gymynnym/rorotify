# Code Static Analysis

[🇺🇸 English](code.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](code.ko-KR.md)

For Rust, Clippy checks all targets and features and treats warnings as errors. For the Go server, linting follows the [golangci-lint configuration](../../../apps/server/.golangci.yml).

```sh
mise run lint
mise run apps:client:lint
mise run crates:core:lint
mise run crates:gam:lint
mise run apps:server:lint
```

Inspect the reported files and diagnostics, fix the code, and re-run the corresponding command. Top-level lint commands and per-crate scopes are managed in the [mise configuration](../../../mise.toml).
