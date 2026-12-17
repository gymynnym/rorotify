# 검사 워크플로와 PR 정책

[🇺🇸 English](workflows.md) / [🇰🇷 한국어](workflows.ko-KR.md)

이 저장소는 별도의 `develop` 브랜치 없이 `master` 단일 메인 브랜치를 사용한다. 모든 일반 기여 PR은 `master`를 대상으로 하며, 이전 릴리스의 패치가 필요할 때만 `release/(client|server)-vX.Y[.Z]` 유지보수 브랜치를 사용한다. 작업 브랜치는 `feature/`, `fix/`, `perf/`, `hotfix/`, `docs/`, `chore/`, `refactor/`, `ci/`, `build/`, `test/` 접두사를 따르며 `origin` 푸시 전 [Git 훅](../git-hooks/checks.ko-KR.md)으로 검사한다.

[CI 워크플로](../../../.github/workflows/ci.yml)는 `master`와 `release/*` 대상 PR의 최신 커밋을 체크아웃한다. 포맷, 린트, 테스트와 감사를 별도 작업으로 실행하고 새 실행이 시작되면 같은 PR의 이전 실행을 취소한다. 린트 작업에서는 Gitleaks로 PR에 포함된 커밋의 비밀 정보도 검사한다. 전체 워크플로는 [설정 디렉터리](../../../.github/workflows)에서 관리하며, 태그 기반 배포는 [릴리스](../release/_index.ko-KR.md)에서 설명한다.

[공통 준비 액션](../../../.github/actions/setup/action.yml)은 mise 도구를 준비하고 Rust와 Go 캐시를 복원한다. Linux에서 필요한 GPUI 시스템 라이브러리도 작업 종류에 맞게 설치한다.

[PR 정책 워크플로](../../../.github/workflows/pr-policy.yml)는 다음 두 가지 규칙을 검사한다.

1. **Fast-forward 전용 선형 이력**: PR 브랜치가 대상 브랜치(`master` 또는 `release/*`)의 최신 커밋 위에 rebase되어 즉시 fast-forward 가능한지 확인하고, 머지 커밋이 포함되어 있으면 실패한다.
2. **CI 통과 후 승인**: 승인은 PR 최신 커밋의 CI 성공 이후에 제출해야 한다. 조건을 만족하지 않은 승인은 워크플로가 취소하며 CI 성공 후 다시 승인해야 한다.

## 머지 방식

Rorotify는 squash 머지와 머지 커밋을 사용하지 않고 fast-forward로만 머지한다. GitHub 저장소 설정에서는 merge commit과 squash merge를 비활성화하고, Ruleset에서 선형 이력(Require linear history)과 최신 기준 브랜치(Require branches to be up to date)를 요구한다. GitHub 웹 UI의 Rebase and merge는 커밋 SHA를 다시 생성하므로, 커밋 SHA를 그대로 유지하는 순수 fast-forward가 필요할 때는 `git merge --ff-only`로 병합해 푸시한다.
