# 문서와 언어 규칙

[🇺🇸 English](repository.md) / [🇰🇷 한국어](repository.ko-KR.md)

[Go 검사 스크립트](../../../scripts/hooks/README.ko-KR.md)([진입점](../../../scripts/hooks/main.go))로 Markdown 링크와 인라인 서식, Markdown 인덱스 구조, CJK 문자 위치, `origin` 푸시 브랜치 이름을 검사한다.

```sh
mise run docs:markdown-hyperlinks:lint
mise run docs:markdown-index:lint
mise run repo:cjk:lint
```

링크 검사는 저장소 내부 경로와 문서 앵커를 확인하고, 외부 URL은 형식을 검사한다. 외부 사이트의 응답 여부는 확인하지 않는다. Markdown의 강조와 코드 구분자도 검사한다.

인덱스 검사는 모든 `_index*.md` 파일이 H1 제목, 언어 이동, 한 줄 설명, 해당 폴더의 기능 문서와 하위 인덱스를 연결하는 불렛 목록으로만 구성되었는지 검증한다. 세부 설명은 각 기능 문서에 작성한다.

CJK 문자는 `docs/`, `scripts/` 아래 지역화 Markdown 파일(`*.ko-KR.md`, `*.ja-JP.md`, `*.zh-CN.md`)과 각 모듈의 `locales/*.yml`에서 허용한다. 기본 `docs/**/*.md` 문서와 소스 코드, 주석은 영어로 작성하고 화면 문구는 언어별 번역 카탈로그에서 관리한다. 정확한 허용 경로는 [CJK 검사 구현](../../../scripts/hooks/lint-cjk.go)을 따른다.

브랜치 이름 검사는 [브랜치 이름 검사 구현](../../../scripts/hooks/lint-branch-name.go)을 따르며 `pre-push` 훅의 `mise run repo:branch-name:lint`에서 `origin` 원격으로 푸시하는 브랜치에만 적용한다. [비밀 정보 검사](../git-hooks/checks.ko-KR.md)는 커밋 훅과 CI에서 별도로 실행하며, 의존성 검사는 [감사](../audit/_index.ko-KR.md)에서 설명한다.
