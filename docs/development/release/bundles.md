# Local Builds and Bundles

[🇺🇸 English](bundles.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](bundles.ko-KR.md)

## Client

Build a development bundle on the current OS, or build and archive a release bundle:

```sh
mise run apps:client:bundle
mise exec -- go -C scripts/bundle run . --product client --profile release --archive
```

The [macOS bundle](../../../scripts/bundle/internal/client/bundle_darwin.go) includes the application bundle and icon, using the numeric portion of the Cargo version for both the display version and the build version. Linux packages the executable, desktop entry, and icon, while Windows packages the executable. All client bundles include the IBM Plex font license (`IBM-Plex-LICENSE.txt`).

Release archives for every platform are compressed into a single `.zip` with the executable (`rorotify.app`, `rorotify`, `rorotify.exe`) and `IBM-Plex-LICENSE.txt` placed directly at the archive root without an extra wrapper directory, so the bundle is ready to use after a single extraction.

## Server

The server is packaged as a multi-stage static-binary container image via the [Dockerfile](../../../apps/server/Dockerfile).

```sh
docker build -t rorotify-server apps/server
```

To build the server binary directly for the current OS, run `mise run apps:server:build`.

## Checking Output

Client bundles are created under the build profile directory inside `target/`. To reproduce a release archive, pass the full [product tag](publishing.md) to the bundle command with `--version`. Archive filenames follow `rorotify-<tag>-<os>-<arch>.zip`; if the tag is omitted, only the product name is used.
