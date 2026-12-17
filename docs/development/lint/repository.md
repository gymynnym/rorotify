# Documentation and Language Rules

[🇺🇸 English](repository.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](repository.ko-KR.md)

The [Go check scripts](../../../scripts/hooks/README.md) ([entrypoint](../../../scripts/hooks/main.go)) validate Markdown links and inline formatting, Markdown index file structure, CJK character locations, and `origin` push branch names.

```sh
mise run docs:markdown-hyperlinks:lint
mise run docs:markdown-index:lint
mise run repo:cjk:lint
```

The hyperlink check verifies repository-internal paths and document anchors, and validates external URL syntax without checking whether remote sites respond. It also validates Markdown emphasis and inline code delimiters.

The index check keeps every `_index*.md` file strictly to an H1 title, a language switcher, a one-line description, and a bullet list linking every feature document and child index in that directory. Detailed explanations belong in individual feature documents.

CJK characters are allowed only in localized documentation files under `{docs,scripts}/**/*.{ko-KR,ja-JP,zh-CN}.md` and in locale catalogs matching `**/locales/*.yml`. Default documentation files (`docs/**/*.md`), source code, and comments are written in English, and UI strings are managed in per-locale translation catalogs. The exact allowlist rules are defined in the [CJK check implementation](../../../scripts/hooks/lint-cjk.go).

Branch name validation follows the [branch name check implementation](../../../scripts/hooks/lint-branch-name.go) and applies only to branches pushed to the `origin` remote via `mise run repo:branch-name:lint` in the `pre-push` hook. [Secret scanning](../git-hooks/checks.md) runs separately in the pre-commit hook and in CI, and dependency checks are covered in [Auditing](../audit/_index.md).
