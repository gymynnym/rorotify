# 감사 도구와 진단 처리

[🇺🇸 English](checks.md) / [🇰🇷 한국어](checks.ko-KR.md)

Rust는 cargo-deny로 보안 권고, 의존성 제한, 라이선스와 출처를 검사한다. 검사 기준은 [deny.toml](../../../deny.toml)에서 관리한다. Go 서버는 govulncheck로 취약한 코드의 호출 여부를 분석한다.

```sh
mise run audit
mise run apps:client:audit
mise run apps:server:audit
```

전체 `mise run audit` 작업은 [푸시 훅](../git-hooks/checks.ko-KR.md)과 [CI](../ci/workflows.ko-KR.md)에서도 실행한다. 보안 권고 데이터 조회에는 네트워크 접근이 필요할 수 있다. 실패하면 해당 의존성의 유입 경로와 진단을 확인하고 업데이트나 대체 가능성을 검토한다. 예외가 필요하면 설정에 구체적인 사유를 기록한다. 단순히 검사를 통과시키기 위한 예외는 추가하지 않는다.
