# Automatic Updates

[🇺🇸 English](updates.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](updates.ko-KR.md)

The Rorotify desktop client checks GitHub Releases for newer stable client builds (`client-vX.Y.Z`), verifies cryptographic signatures and checksums, and replaces the installed binary or macOS app bundle in place.

## Update Discovery and Cache

When `updates.check_on_startup` is enabled (the default), Rorotify checks the latest stable release in the background on startup without surfacing network errors. Check state (`last_checked_at`, `etag`, `skipped_version`, and cached release metadata) is persisted atomically in `~/.local/state/rorotify/update.toml`.

- Background startup checks follow a 6-hour cooldown and send `If-None-Match` (`ETag`) headers so `304 Not Modified` responses do not consume GitHub API rate limits.
- Manual checks from **Settings → Updates** bypass the cooldown, evaluate the latest release immediately, and surface status or error messages.
- When a newer non-skipped version is found, the bottom status bar displays an update notice with a button to open the update dialog.

## Verification and Security

Before applying any update, Rorotify performs the following checks:

1. **Trusted HTTPS hosts**: Release downloads follow HTTPS redirects only to allowed GitHub release domains.
2. **Ed25519 signature verification**: The client downloads `SHA256SUMS.txt` and `SHA256SUMS.txt.sig` and verifies the signature strictly (`verify_strict`) against the embedded public key in [update-public-key.txt](../../../apps/client/config/update-public-key.txt) using the domain prefix `rorotify-client-update-v1\n`. Missing keys or invalid signatures fail closed and prevent in-app installation.
3. **SHA-256 verification**: The downloaded platform `.zip` archive is streamed through SHA-256 and matched against the signed `SHA256SUMS.txt`.
4. **Archive hardening**: Download and extracted sizes are bounded, and zip entries containing path traversal or symbolic links are rejected.

## Platform Replacement and Fallbacks

In-app replacement is supported for direct release installations in writable directories:

- **macOS (`rorotify.app`)**: Extracts the new `.app` bundle into a sibling staging directory, moves the current bundle to `.rorotify.app.old`, swaps the new bundle into place (rolling back on error), shuts down Soloist cleanly, and launches the updated bundle with `open -n`.
- **Windows (`rorotify.exe`)**: Extracts the new executable beside `rorotify.exe`, renames the running binary to `rorotify.exe.old`, moves the new binary into place (rolling back on error), shuts down Soloist, and starts the new binary.
- **Linux (`rorotify`)**: Extracts the new executable with `0o755` permissions into a sibling temporary file, atomically replaces the binary via `rename`, shuts down Soloist, and starts the new binary.

Leftover `.old` backups are removed automatically on the next startup.

In-app replacement is disabled automatically and falls back to manual instructions or opening the GitHub Release page in the following cases:

- Development builds (`debug_assertions`)
- Package-managed installations: **Homebrew** (`brew upgrade --cask rorotify`) and **Scoop** (`scoop update rorotify`)
- macOS App Translocation paths (`/AppTranslocation/`) or binaries running outside a `.app` bundle
- Read-only installation directories (such as `/usr/bin` or protected system folders)
- Builds without a configured release signing public key
