# 문서와 언어 규칙

[🇺🇸 English](repository.md) / [🇰🇷 한국어](repository.ko-KR.md)

[Go 검사 스크립트](../../../scripts/hooks/main.go)로 Markdown 링크와 인라인 서식, CJK 문자 위치, `origin` 푸시 브랜치 이름을 검사한다.

```sh
mise run docs:markdown-hyperlinks:lint
mise run repo:cjk:lint
```

링크 검사는 저장소 내부 경로와 문서 앵커를 확인하고, 외부 URL은 형식을 검사한다. 외부 사이트의 응답 여부는 확인하지 않는다. Markdown의 강조와 코드 구분자도 검사한다.

CJK 문자는 `docs/` 아래 지역화 Markdown 파일(`*.ko-KR.md`, `*.ja-JP.md`, `*.zh-CN.md`)과 각 모듈의 `locales/*.yml`에서 허용한다. 기본 `docs/**/*.md` 문서와 소스 코드, 주석은 영어로 작성하고 화면 문구는 언어별 번역 카탈로그에서 관리한다. 정확한 허용 경로는 [CJK 검사 구현](../../../scripts/hooks/lint-cjk.go)을 따른다.

브랜치 이름 검사는 [브랜치 이름 검사 구현](../../../scripts/hooks/lint-branch-name.go)을 따르며 `pre-push` 훅의 `mise run repo:branch-name:lint`에서 `origin` 원격으로 푸시하는 브랜치에만 적용한다.
