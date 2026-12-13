# Testing

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

Rust tests run via Cargo, and Go server tests run via the Go testing toolchain.

```sh
mise run test
```

- [Local Automated Tests](local.md)
- [Live Integration Verification](integration.md)

Targets and options for the full test suite are managed in the [mise configuration](../../../mise.toml). Tests requiring authentication or external network access are run separately.
