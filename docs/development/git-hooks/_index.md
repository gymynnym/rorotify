# Git Hooks

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

Lefthook runs local checks right before commits and pushes. The configuration is managed in [lefthook.yml](../../../lefthook.yml).

```sh
mise exec -- lefthook install
```

- [Per-Hook Check Flow](checks.md)

Hooks provide fast local feedback and do not replace remote [CI](../ci/_index.md).
