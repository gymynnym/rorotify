# Formatting

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

Code formatting is standardized with rustfmt for Rust and gofmt for the Go server.

- [Checking and Auto-Formatting](commands.md)

The scope of formatted targets is managed in the [mise configuration](../../../mise.toml). Format checks also run in the [pre-commit hook](../git-hooks/checks.md) and in [CI](../ci/workflows.md).
