# Repository Hook Checks

[🇺🇸 English](README.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](README.ko-KR.md)

Go validation scripts executed by `mise` tasks and Lefthook Git hooks to keep repository conventions consistent.

The link and inline formatting, index, and CJK checks [process files concurrently](files.go). Each command limits its worker count to the smaller of the file count and `GOMAXPROCS` and sorts diagnostics before reporting them. The link check parses each document once, even when several files reference its anchors.

- [`lint-branch-name.go`](lint-branch-name.go): Enforces allowed branch naming prefixes before pushing to `origin` so branch history stays structured.
- [`lint-cjk.go`](lint-cjk.go): Restricts CJK characters to localized Markdown documents (`docs/`, `scripts/`) and `locales/*.yml` catalogs so code and default docs remain English-only.
- [`lint-markdown-delimiters.go`](lint-markdown-delimiters.go): Detects unrendered Markdown emphasis and inline code delimiters so broken formatting next to CJK text or punctuation is caught early.
- [`lint-markdown-hyperlinks.go`](lint-markdown-hyperlinks.go): Verifies repository-internal Markdown links, heading anchors, and external URL syntax to prevent broken documentation links.
- [`lint-markdown-index.go`](lint-markdown-index.go): Restricts `_index*.md` files to a title, language links, a one-line description, and a feature link list so detailed explanations belong in individual feature documents rather than index files.
