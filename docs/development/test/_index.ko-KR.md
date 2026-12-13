# 테스트

[🇺🇸 English](_index.md) / [🇰🇷 한국어](_index.ko-KR.md)

Rust는 Cargo, Go 서버는 Go 테스트 도구를 사용한다.

```sh
mise run test
```

- [로컬 자동 테스트](local.ko-KR.md)
- [실제 연동 검증](integration.ko-KR.md)

전체 테스트의 대상과 옵션은 [mise 설정](../../../mise.toml)에서 관리한다. 인증과 네트워크가 필요한 테스트는 별도로 실행한다.
