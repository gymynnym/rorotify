# Local Automated Tests

[🇺🇸 English](local.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](local.ko-KR.md)

Verify the area you changed first, then run the full test suite (`mise run test`) to check for regressions across other areas. Targets and options for the full test suite are managed in the [mise configuration](../../../mise.toml).

```sh
mise run test
mise run apps:client:test
mise run crates:core:test
mise run crates:gam:test
mise run apps:server:test
mise run scripts:bundle:test
mise run scripts:hooks:test
```

Rust tasks run `cargo test` per package. The Go server runs `go test -race ./...` to check both tests and data races. Some tests use temporary files, file watchers, local processes, or networking, so the execution environment must permit those capabilities.

The full test suite also validates tag handling and release note generation in the bundle scripts, as well as the Git hook scripts. Tests requiring authentication or external network access are run separately; see [Live Integration Verification](integration.md).
