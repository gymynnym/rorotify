# Documentation and Language Rules

[🇺🇸 English](repository.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](repository.ko-KR.md)

The [Go check script](../../../scripts/hooks/main.go) validates Markdown links and inline formatting, CJK character locations, and `origin` push branch names.

```sh
mise run docs:markdown-hyperlinks:lint
mise run repo:cjk:lint
```

The hyperlink check verifies repository-internal paths and document anchors, and validates external URL syntax without checking whether remote sites respond. It also validates Markdown emphasis and inline code delimiters.

CJK characters are allowed only in localized documentation files under `docs/**/*.{ko-KR,ja-JP,zh-CN}.md` and in locale catalogs matching `**/locales/*.yml`. Default documentation files (`docs/**/*.md`), source code, and comments are written in English, and UI strings are managed in per-locale translation catalogs. The exact allowlist rules are defined in the [CJK check implementation](../../../scripts/hooks/lint-cjk.go).

Branch name validation follows the [branch name check implementation](../../../scripts/hooks/lint-branch-name.go) and applies only to branches pushed to the `origin` remote via `mise run repo:branch-name:lint` in the `pre-push` hook.
