# Development Environment Setup

[🇺🇸 English](setup.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](setup.ko-KR.md)

Tool versions are managed in the [mise configuration](../../mise.toml) and [lockfile](../../mise.lock). Run all commands from the repository root unless noted otherwise. After installing mise, trust the project configuration and install the tools.

```sh
mise trust
mise install
mise exec -- lefthook install
mise run build
```

Run the standard repository checks after making changes:

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```

Rust and Cargo build the client and shared crates, while Go runs the server and development scripts. For Linux GPUI system dependencies, refer to the [CI setup action](../../.github/actions/setup/action.yml).

```sh
mise exec -- cargo run -p rorotify
```

Follow the [authentication and setup guide](../../README.md#download-and-authentication) for credentials and configuration files. See [Local Gam Verification](../features/gam/local-development.md) for running the Gam server. Pre-commit and pre-push checks are described in [Git Hooks](git-hooks/_index.md).
