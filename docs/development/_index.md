# Development

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

Feature behavior is covered in the [feature documentation](../ARCHITECTURE.md#features), while this directory covers the development environment, verification, and release workflows. Run all commands from the repository root unless noted otherwise.

- [Development Environment Setup](setup.md)
- [Linting](lint/_index.md)
- [Formatting](format/_index.md)
- [Testing](test/_index.md)
- [Dependency Auditing](audit/_index.md)
- [Continuous Integration](ci/_index.md)
- [Releases](release/_index.md)
- [Git Hooks](git-hooks/_index.md)

Run the following checks after making changes. Exact commands for each check are managed in the [mise configuration](../../mise.toml).

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```
