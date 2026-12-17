# 코드 정적 분석

[🇺🇸 English](code.md) / [🇰🇷 한국어](code.ko-KR.md)

Rust는 Clippy로 모든 타깃과 기능을 검사하며 경고를 오류로 처리한다. Go 서버는 [golangci-lint 설정](../../../apps/server/.golangci.yml)에 따라 검사한다.

```sh
mise run lint
mise run apps:client:lint
mise run crates:core:lint
mise run crates:gam:lint
mise run apps:server:lint
```

검사 결과의 파일과 진단을 확인하고 코드를 수정한 뒤 해당 명령을 다시 실행한다. 전체 린트 명령과 크레이트별 범위는 [mise 설정](../../../mise.toml)에서 관리한다.
