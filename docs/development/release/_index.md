# Releases

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

The client and the Gam server are released from the same repository with independent tags and versions. Separate per-product releases can be created even from the same commit. Product versions are managed independently from the Gam connection protocol version.

- [Local Builds and Bundles](bundles.md)
- [Tag-Based Publishing](publishing.md)

Builds use Cargo and Go; client packaging uses the [Go bundle script](../../../scripts/bundle/main.go); server container packaging uses the [Dockerfile](../../../apps/server/Dockerfile); and publishing uses GitHub Actions, the GitHub CLI, and GHCR.
