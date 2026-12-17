# 로컬 자동 테스트

[🇺🇸 English](local.md) / [🇰🇷 한국어](local.ko-KR.md)

변경한 영역을 먼저 검증하고 전체 테스트(`mise run test`)로 다른 영역에 미친 영향을 확인한다. 전체 테스트의 대상과 옵션은 [mise 설정](../../../mise.toml)에서 관리한다.

```sh
mise run test
mise run apps:client:test
mise run crates:core:test
mise run crates:gam:test
mise run apps:server:test
mise run scripts:bundle:test
mise run scripts:hooks:test
```

Rust 작업은 패키지별 `cargo test`를 실행한다. Go 서버는 `go test -race ./...`로 테스트와 데이터 경쟁을 검사한다. 일부 테스트는 임시 파일, 파일 감시, 로컬 프로세스나 네트워크 기능을 사용하므로 실행 환경에서 해당 기능을 허용해야 한다.

전체 테스트는 번들 스크립트의 태그 처리와 릴리스 노트, Git 훅 스크립트도 함께 검증한다. 인증과 외부 네트워크가 필요한 테스트는 별도로 실행하며, 절차는 [실제 연동 검증](integration.ko-KR.md)에서 설명한다.
