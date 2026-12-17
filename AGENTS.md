# Agent Guidelines

## Required Reading

Before making any changes, read the following documents to understand the repository conventions, architecture, and affected behavior:

- [README.md](README.md)
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- [CONTRIBUTING.md](CONTRIBUTING.md)
- The relevant feature documents under `docs/features/` for every area you plan to modify

When reading Markdown documentation, prioritize the localized file matching the developer's conversation language (for example, `*.ko-KR.md` when conversing in Korean). If no localized file exists for that language, read the English default (`*.md`) first (English-first).

## Language Policy

- **Source code and comments**: Write all code, identifiers, commit-ready strings, configuration files, and comments in **English**.
- **Documentation under `docs/`**: Write default documentation under `docs/` (`*.md`) in **English**, and maintain Korean translations as `*.ko-KR.md` alongside them. Keep English and Korean versions in sync when changing behavior. Top-level localized files (`docs/README.*.md`, `docs/CONTRIBUTING.*.md`) follow their respective locales.
- **UI and error localization**: Keep user-facing strings in each crate's `locales/*.yml` catalogs (`en-US`, `zh-CN`, `ja-JP`, `ko-KR`) with exact key parity across all locales. CJK characters are only permitted in localized Markdown files under `docs/` and `scripts/` (`*.ko-KR.md`, `*.ja-JP.md`, `*.zh-CN.md`) and `**/locales/*.yml` (enforced by `mise run repo:cjk:lint`).

## Code Style and Comments

- Make intent self-evident through clear naming and well-defined module and function responsibilities.
- Avoid comments whenever possible. If a piece of code feels like it requires an explanation, improve the structure, naming, or decomposition first instead of adding a comment.
- Reserve comments strictly for rare, non-obvious invariants, protocol constraints, or external workarounds that cannot be expressed directly in code—and write them concisely in English.

## Documentation and Verification

- **Cohesive document structure**: When updating an existing document, integrate new behavior into the appropriate existing section, table, or list—or reorganize headings when a topic outgrows its current layout—rather than appending ad-hoc paragraphs in the middle or at the end. Keep every document aligned with existing formatting conventions so it reads as if designed cohesively from the start.
- **Single source of truth**: Document each behavior in its canonical feature document and reference it with relative links (and section anchors when helpful) from related documents instead of repeating the same explanation across multiple files.
- Whenever you change the content or meaning of a Markdown document that has localized i18n counterparts (such as `README.md` / `docs/README.*.md`, `CONTRIBUTING.md` / `docs/CONTRIBUTING.*.md`, or `docs/**/*.md` / `docs/**/*.ko-KR.md`), update **all** of its localized counterparts together to keep every language in sync (language-specific typo or phrasing fixes that do not change meaning do not require editing other locales).
- When changing behavior, update the corresponding tests and both English (`*.md`) and Korean (`*.ko-KR.md`) feature documents under `docs/features/`.
- Run all repository checks from the root before finishing:

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```

- Use `mise run format:write` to apply formatting fixes.
