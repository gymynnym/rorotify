# 코드 기여

[🇺🇸 English](../CONTRIBUTING.md) / [🇨🇳 简体中文](CONTRIBUTING.zh-CN.md) / [🇯🇵 日本語](CONTRIBUTING.ja-JP.md) / [🇰🇷 한국어](CONTRIBUTING.ko-KR.md)

1. [개발 도구를 설치](README.ko-KR.md#빌드-및-실행)하고 `master`에서 작업 브랜치를 만듭니다.
2. 저장소 루트에서 `mise exec -- lefthook install`을 실행해 커밋과 푸시 전 검사를 활성화합니다.
3. 동작을 변경하면 관련 테스트와 [기능 문서](ARCHITECTURE.ko-KR.md)를 함께 수정합니다. 번역 문구는 해당 모듈의 `locales/*.yml`에서 관리합니다.

## 제출 전 검사

저장소 루트에서 코드 형식, 정적 분석, 테스트, 의존성 검사를 실행합니다.

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```

코드 형식 오류는 `mise run format:write`로 수정한 뒤 변경 내용을 확인합니다.

문서 링크와 인라인 서식만 검사하려면 `mise run docs:markdown-hyperlinks:lint`를 실행합니다. 중국어, 일본어, 한국어에서 링크 뒤에 글자가 바로 이어지면 `[**설정**](features/settings/_index.ko-KR.md)을`처럼 링크 안에서 강조하세요. 백틱은 여는 쪽과 닫는 쪽의 개수를 맞춥니다.

## PR 제출

`master` 브랜치를 대상으로 PR을 열고 변경 목적과 검증 방법을 설명합니다. Rorotify는 `master`를 단일 메인 브랜치로 사용하며 squash 머지와 머지 커밋 없이 fast-forward로만 머지하므로 최신 `master` 위로 rebase해 선형 이력을 유지해야 합니다. 새 커밋을 푸시하면 CI가 다시 실행되며, 최신 커밋이 검사를 통과한 후에 승인할 수 있습니다.

이전 릴리스의 핫픽스가 필요할 때도 먼저 `master`에서 수정합니다. 유지관리자가 해당 커밋을 `release/*` 유지보수 브랜치로 `cherry-pick`해 패치 태그를 배포하며 `release/*`는 `master`로 다시 머지하지 않습니다.
