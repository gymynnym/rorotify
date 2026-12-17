# 개발 환경 준비

[🇺🇸 English](setup.md) / [🇰🇷 한국어](setup.ko-KR.md)

[mise 설정](../../mise.toml)과 [잠금 파일](../../mise.lock)에서 도구 버전을 관리한다. 명령은 별도 안내가 없으면 저장소 루트에서 실행한다. mise를 설치한 뒤 프로젝트 설정을 신뢰하고 도구를 설치한다.

```sh
mise trust
mise install
mise exec -- lefthook install
mise run build
```

변경 후에는 기본 저장소 검사를 실행한다.

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```

Rust와 Cargo는 클라이언트와 공용 크레이트를 빌드하고, Go는 서버와 개발 스크립트를 실행한다. Linux의 GPUI 시스템 의존성은 [CI 환경 준비 설정](../../.github/actions/setup/action.yml)을 참고한다.

```sh
mise exec -- cargo run -p rorotify
```

인증과 설정 파일은 [다운로드 및 인증 안내](../README.ko-KR.md#다운로드-및-인증)를 따른다. Gam 서버 실행은 [로컬 Gam 검증](../features/gam/local-development.ko-KR.md)을 참고한다. 커밋과 푸시 전 검사는 [Git 훅](git-hooks/_index.ko-KR.md)에서 설명한다.
