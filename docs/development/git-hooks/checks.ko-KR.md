# 훅별 검사 흐름

[🇺🇸 English](checks.md) / [🇰🇷 한국어](checks.ko-KR.md)

Git 훅 설정은 [lefthook.yml](../../../lefthook.yml)에서 관리한다. 저장소 루트에서 다음 명령으로 로컬 훅을 설치한다.

```sh
mise exec -- lefthook install
```

커밋 전에는 Gitleaks, CJK 문자 규칙, Markdown 링크와 인라인 서식, Markdown 인덱스 구조, 포맷 검사를 병렬로 실행한다. Gitleaks는 스테이징한 변경을 대상으로 검사하며 기준은 [.gitleaks.toml](../../../.gitleaks.toml)에서 관리한다. 다른 저장소 검사는 각 [훅 스크립트](../../../scripts/hooks/README.ko-KR.md)와 mise 작업이 정한 범위를 검사한다.

푸시 전에는 `origin` 대상 브랜치 이름 검사, 린트, 테스트와 의존성 감사를 병렬로 실행한다. 브랜치 이름 검사는 `origin`으로 푸시할 때만 동작하며 `master`, `release/(client|server)-vX.Y[.Z]`, `(feature|fix|perf|hotfix|docs|chore|refactor|ci|build|test)/<slug>` 형식을 허용한다. 태그 푸시와 원격 브랜치 삭제, `origin` 이외 리모트 푸시는 건너뛴다. 검사 실패 시 진단을 해결하고 다시 커밋하거나 푸시한다.

훅을 수동으로 실행할 수도 있다.

```sh
mise exec -- lefthook run pre-commit
mise exec -- lefthook run pre-push
```

훅은 빠른 로컬 피드백을 위한 검사이며 원격 저장소의 [CI](../ci/_index.ko-KR.md)를 대체하지 않는다. 각 검사의 역할은 [린트](../lint/_index.ko-KR.md), [포맷](../format/_index.ko-KR.md), [테스트](../test/_index.ko-KR.md), [감사](../audit/_index.ko-KR.md)를 참고한다.
