# 실제 연동 검증

[🇺🇸 English](integration.md) / [🇰🇷 한국어](integration.ko-KR.md)

실제 계정이나 외부 서버가 필요한 테스트는 일반 자동 테스트에서 제외한다. Rust의 `ignore` 속성과 해당 테스트 구현에서 필요한 환경을 확인한 뒤 대상 테스트만 명시적으로 실행한다.

Spotify 인증과 로컬 Soloist 연결은 다음 명령으로 확인한다.

```sh
mise exec -- cargo run -p rorotify -- --check-integration
```

이 명령만으로 실제 곡 재생 전체가 검증되지는 않는다. Soloist 음질 검증은 [연동 테스트 구현](../../../apps/client/src/integration/soloist/quality/tests.rs)에 따라 별도로 페어링한 테스트 디렉터리와 곡 URI를 지정한다.

Gam 연결 테스트는 [로컬 서버 준비와 자동 검증](../../features/gam/local-development.ko-KR.md#자동-검증)을 따른다. 로컬 서버 대상과 배포 서버 대상을 구분하며, 로컬 검증에 배포 서버용 테스트를 일괄 실행하지 않는다.
