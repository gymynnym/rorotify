# 검사와 자동 정리

[🇺🇸 English](commands.md) / [🇰🇷 한국어](commands.ko-KR.md)

변경 내용을 수정하지 않고 포맷을 검사한다.

```sh
mise run format:check
```

포맷 오류가 있으면 자동 정리한 뒤 차이를 확인하고 다시 검사한다.

```sh
mise run format:write
git diff
mise run format:check
```

Rust 작업은 `cargo fmt`를, Go 서버 작업은 `gofmt -s`를 사용한다. 전체 명령은 Rust 클라이언트와 공용 크레이트, Go 서버를 대상으로 한다. 특정 대상만 검사할 때는 `mise run apps:client:format:check`처럼 [대상별 작업](../../../mise.toml)을 실행한다. 포맷 검사는 [커밋 훅](../git-hooks/checks.ko-KR.md)과 [CI](../ci/workflows.ko-KR.md)에서도 실행한다.
