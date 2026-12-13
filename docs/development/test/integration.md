# Live Integration Verification

[🇺🇸 English](integration.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](integration.ko-KR.md)

Tests that require a real account or an external server are excluded from standard automated tests. Check the Rust `ignore` attribute and the corresponding test implementation for the required environment, then run only the targeted tests explicitly.

Verify Spotify authentication and local Soloist connectivity with:

```sh
mise exec -- cargo run -p rorotify -- --check-integration
```

This command alone does not verify full audio playback. For Soloist audio quality verification, specify a separately paired test directory and track URI according to the [integration test implementation](../../../apps/client/src/integration/soloist/quality/tests.rs).

For Gam connection tests, follow [Local Server Setup and Automated Verification](../../features/gam/local-development.md#automated-verification). Local server targets and deployed server targets are kept separate; do not run deployed-server tests in bulk during local verification.
