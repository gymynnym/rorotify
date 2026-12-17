# 저장소 훅 검사

[🇺🇸 English](README.md) / [🇰🇷 한국어](README.ko-KR.md)

저장소 규칙을 일관되게 유지하기 위해 `mise` 작업과 Lefthook Git 훅에서 실행하는 Go 검사 스크립트 목록이다.

- [`lint-branch-name.go`](lint-branch-name.go): 브랜치 구조를 일관되게 유지하기 위해 `origin` 푸시 전에 허용된 브랜치 명명 규칙을 검사한다.
- [`lint-cjk.go`](lint-cjk.go): 소스 코드와 기본 문서를 영어로 유지하기 위해 CJK 문자를 `docs/`, `scripts/` 아래 지역화 Markdown 문서와 `locales/*.yml` 카탈로그로 제한한다.
- [`lint-markdown-delimiters.go`](lint-markdown-delimiters.go): CJK 문자나 문장부호 인접 구간에서 강조/인라인 코드 서식이 깨지지 않도록 미렌더링 Markdown 구분자를 탐지한다.
- [`lint-markdown-hyperlinks.go`](lint-markdown-hyperlinks.go): 깨진 문서 링크를 방지하기 위해 저장소 내부 Markdown 경로, 제목 앵커와 외부 URL 형식을 검증한다.
- [`lint-markdown-index.go`](lint-markdown-index.go): 세부 설명이 인덱스 문서에 쌓이지 않고 각 기능 문서에 정리되도록 `_index*.md`를 제목, 언어 이동, 한 줄 설명, 기능 링크 불렛 목록으로만 제한한다.
