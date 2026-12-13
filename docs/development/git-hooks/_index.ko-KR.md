# Git 훅

[🇺🇸 English](_index.md) / [🇰🇷 한국어](_index.ko-KR.md)

Lefthook으로 커밋과 푸시 직전 검사를 실행한다. 설정은 [lefthook.yml](../../../lefthook.yml)에서 관리한다.

```sh
mise exec -- lefthook install
```

- [훅별 검사 흐름](checks.ko-KR.md)

훅은 로컬 검사이며 원격 저장소의 [CI](../ci/_index.ko-KR.md)를 대체하지 않는다.
