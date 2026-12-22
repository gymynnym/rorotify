# Rorotify

[🇺🇸 English](../README.md) / [🇨🇳 简体中文](README.zh-CN.md) / [🇯🇵 日本語](README.ja-JP.md) / [🇰🇷 한국어](README.ko-KR.md)

## 목차

- [개요](#개요)
- [다운로드 및 인증](#다운로드-및-인증)
- [빌드 및 실행](#빌드-및-실행)
- [코드 기여](#코드-기여)
- [라이선스](#라이선스)

![Rorotify 스크린샷](screenshots/client-1.png)

![Rorotify 스크린샷](screenshots/client-2.png)

## 개요

### 클라이언트

Rorotify(`R(ust) + (G)o`)는 **Rust와 GPUI**로 구현한 네이티브 Spotify 데스크톱 클라이언트입니다.

- [**TOML 설정 파일**](features/settings/config-files.ko-KR.md): 화면과 재생 방식을 조정하고 다른 기기에서도 같은 설정을 적용할 수 있습니다.
- [**Vim-like 단축키**](features/settings/keybindings.ko-KR.md): 키보드만으로 대기열을 편집할 수 있습니다(`/` 검색, `h`/`j`/`k`/`l` 이동, `a` 추가).

### Gam?

[Gam](features/gam/_index.ko-KR.md)(`Go + Jam`)은 URL이나 QR 코드로 친구를 초대해 각자 기기에서 Spotify 음원을 재생하면서 대기열과 재생 위치를 동기화하는 기능입니다.

[Go Gam 서버](features/gam/connection.ko-KR.md)가 STUN 기반 WebRTC 직접 연결(P2P)과 TURN 중계를 조율하며, 모든 메시지는 DTLS 위 MLS(ML-KEM-768, X25519, ChaCha20-Poly1305, ML-DSA-44)로 [종단 간 암호화(E2EE)](features/gam/security.ko-KR.md)됩니다.

## 다운로드 및 인증

### 다운로드

```bash
# homebrew
brew tap gymynnym/tap
brew trust --cask gymynnym/tap/rorotify
brew install --cask gymynnym/tap/rorotify
xattr -dr com.apple.quarantine /Applications/rorotify.app
# scoop
scoop bucket add gymynnym https://github.com/gymynnym/scoop-bucket
scoop install gymynnym/rorotify
```

- **클라이언트**: [최신 릴리스](https://github.com/gymynnym/rorotify/releases/latest)
- **서버**: [GHCR 이미지](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server)

> [!IMPORTANT]
> 로컬 재생에는 [Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates)가 필요합니다. **설정 → 재생**에서 설치하거나 업데이트할 수 있으며, `rorotify`와 같은 폴더에 직접 배치할 수도 있습니다(`ROROTIFY_SOLOIST_BIN`, `PATH` 지원).

### 인증

1. Rorotify를 실행하고 [Spotify Dashboard](https://developer.spotify.com/dashboard) Client ID(Redirect URI 예: `http://127.0.0.1:43821/callback`, `/callback` 경로라면 어떤 포트든 가능)와 선택적 [Soloist](https://developer.spotify.com/dashboard/soloist) API 키를 입력합니다.
2. **Spotify로 로그인** 버튼을 눌러 브라우저에서 [PKCE 로그인](features/integration/spotify-web-api.ko-KR.md#인증-권한)을 완료합니다.
3. (선택, 로컬 재생 시) 같은 네트워크의 Spotify 앱에서 `Rorotify`를 선택해 [Soloist를 연결](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication#spotify-connect-login)합니다.

## 빌드 및 실행

[mise](https://mise.jdx.dev/getting-started.html)를 설치한 뒤 저장소 루트에서 클라이언트와 서버를 빌드합니다.

```sh
mise trust
mise install
mise run build
```

- **클라이언트**: `./target/debug/rorotify`(Windows는 `target/debug/rorotify.exe`)를 실행합니다. 시작 시 `~/.config/rorotify/`에 기본 [설정 파일](features/settings/config-files.ko-KR.md)이 생성됩니다.
- **Gam 서버 셀프 호스팅**: 기본 서버 대신 직접 운영할 때만 필요합니다. [배포 안내](deploy/server.ko-KR.md)에 따라 [GHCR 이미지](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server)를 배포하거나, `GAM_ALLOW_PRIVATE_PEERS=true ./target/rorotify-server`로 [로컬 테스트](features/gam/local-development.ko-KR.md)를 실행합니다.

## 코드 기여

개발 환경 설정, 검사 명령, PR 절차는 [코드 기여 가이드](CONTRIBUTING.ko-KR.md)를 참고하세요.

## 라이선스

[Apache License 2.0](../LICENSE)에 따라 배포됩니다.
