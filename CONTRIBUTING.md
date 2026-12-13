# Contributing

[🇺🇸 English](CONTRIBUTING.md) / [🇨🇳 &#x7B80;&#x4F53;&#x4E2D;&#x6587;](docs/CONTRIBUTING.zh-CN.md) / [🇯🇵 &#x65E5;&#x672C;&#x8A9E;](docs/CONTRIBUTING.ja-JP.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](docs/CONTRIBUTING.ko-KR.md)

1. [Install the development tools](README.md#build-and-run) and create a working branch from `master`.
2. Run `mise exec -- lefthook install` from the repository root to enable pre-commit and pre-push checks.
3. When changing behavior, update the related tests and [feature documentation](docs/ARCHITECTURE.md). Manage translated strings in each module's `locales/*.yml`.

## Pre-submission checks

Run formatting, static analysis, tests, and dependency audits from the repository root.

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```

Fix formatting issues with `mise run format:write`, then review the diff.

To check only documentation links and inline formatting, run `mise run docs:markdown-hyperlinks:lint`. In Chinese, Japanese, and Korean, when a character immediately follows a link, place bold markers inside the link—such as `[**Settings**](docs/features/settings/_index.md)`—so emphasis renders properly. Match the number of opening and closing backticks.

## Pull requests

Open a pull request targeting `master` and describe the purpose of the change and how you verified it. Rorotify uses `master` as its single main branch and keeps a linear history with fast-forward merges only (no squash merges or merge commits), so rebase your branch onto the latest `master` before merging. Pushing a new commit re-runs CI, and approval is allowed only after the latest commit passes all checks.

For hotfixes targeting an older release, fix the issue on `master` first; maintainers cherry-pick the fix onto a `release/*` maintenance branch to publish a patch tag without merging `release/*` back into `master`.
