# 로컬 Gam 실행과 검증

[🇺🇸 English](local-development.md) / [🇰🇷 한국어](local-development.ko-KR.md)

## 서버 실행

서버의 `--version` 옵션은 네트워크 연결을 시작하기 전에 버전을 출력하고 종료한다. [배포 이미지](../../development/release/publishing.ko-KR.md)는 서버 태그의 버전을 표시하며 태그 없이 빌드하면 `dev`를 표시한다.

프로젝트 루트에서 실행한다.

```sh
mise run apps:server:build
mise run apps:server:test
GAM_ALLOW_PRIVATE_PEERS=true ./target/rorotify-server
```

다른 터미널에서 `curl http://127.0.0.1:8787/health`를 실행하면 서버의 상태 응답을 확인할 수 있다. 이 요청은 제어 API의 실행 여부만 확인하며 TURN 연결과 MLS 가입까지 검증하지 않는다.

| 환경 변수 | 기본값 | 용도 |
| --- | --- | --- |
| `GAM_LISTEN` | `127.0.0.1:8787` | 제어 API와 WebSocket 수신 주소 |
| `GAM_TURN_LISTEN` | `127.0.0.1:3478` | STUN/TURN의 UDP/TCP 수신 주소 |
| `GAM_TURN_PUBLIC_IP` | `127.0.0.1` | 클라이언트에 안내할 TURN IP 주소 |
| `GAM_ALLOW_PRIVATE_PEERS` | 미설정 | `true`이면 로컬 및 사설망 peer로 TURN 중계를 허용 |
| `GAM_ORIGIN` | 미설정 | 브라우저 Origin을 허용할 경우 지정하는 정확한 Origin |

로컬 테스트에서만 위와 같이 사설망 중계를 허용한다. 내부망의 다른 기기와 테스트할 때는 서버 수신 주소와 TURN 안내 IP를 실제 내부망 주소로 설정하고 클라이언트의 서버 주소를 함께 수정한다. TURN 릴레이에는 UDP 포트 `49152`부터 `49252`까지 사용한다. 운영 환경의 제어 연결은 TLS 종료 지점을 통해 HTTPS/WSS를 제공하며, EC2와 Tailscale 구성은 [Gam 서버 배포](../../deploy/server.ko-KR.md)를 참고한다.

## 클라이언트 연결

`config.toml`에 다음 설정을 적용한다. 이름을 비우면 인증한 Spotify 사용자 이름을 적용하고, `avatar`를 비우면 표시 이름의 첫 글자 아바타를 사용한다. `avatar`는 HTTPS 이미지 URL 또는 PNG/JPEG data URI를 허용한다. 프로필은 Gam 드롭다운에서 그룹 참여 전에도 저장하고 참여 중 변경하면 현재 그룹에도 반영한다. 서버 주소는 다음 Gam 참여부터 적용한다.

```toml
[gam]
server_url = "ws://127.0.0.1:8787/v1/connect"

[gam.profile]
username = ""
avatar = ""
```

```sh
mise exec -- cargo run -p rorotify
```

Spotify 인증과 프로필 조회를 완료한 후 `Gam` 메뉴에서 그룹을 시작한다. 다른 클라이언트는 `초대 URL로 참여`에서 초대 URL을 붙여넣는다. 참가자와 권한 화면에서 호스트 위임과 개별 권한을 변경한다. Gam의 곡 추가와 재생 제어는 현재 공유 대기열을 대상으로 요청하며, 확정 상태를 수신한 뒤 반영한다. 각 참가자의 실제 음원 재생에는 해당 기기의 Soloist 인증이 필요하다.

macOS에서 앱 초대 URI를 직접 열려면 URL scheme을 등록한 앱 번들로 실행한다.

```sh
mise run apps:client:bundle
open target/debug/rorotify.app
```

다른 플랫폼에서도 초대 URL 붙여넣기를 사용할 수 있다. 실행 인자로 `rorotify://gam/…#invite=…`를 전달하는 방식도 지원하지만 초대 비밀이 셸 기록이나 프로세스 인자에 노출될 수 있으므로 URL 붙여넣기를 우선한다. 초대 URL을 로그나 테스트 결과에 기록하지 않는다.

## 자동 검증

```sh
mise exec -- cargo test --workspace
mise exec -- cargo clippy --workspace --all-targets --all-features -- -D warnings
mise run apps:server:test
mise run apps:server:build
ROROTIFY_GAM_SERVER_BIN="$PWD/target/rorotify-server" mise exec -- cargo test -p rorotify-gam --test network -- --ignored --skip deployed_ --nocapture
```

로컬 네트워크 검증은 별도 서버를 시작하고 직접 DataChannel 연결과 TURN 강제 연결에서 가입, 권한 거부와 변경, 곡 추가, 탐색과 일시정지, 신규 참가자의 확정 상태 수신, FIFO 승계와 수동 위임을 검증한다. STUN/TURN 주소가 응답하지 않을 때 재생 중인 그룹에 직접 연결하는 경우와 중계가 필수인 참가자의 입장 만료, 참여 취소 후 대기 명단 정리와 재시도도 확인한다. 실제 Spotify 음원을 재생하는 테스트는 아니며, 네트워크와 프로세스 실행이 필요한 검증이므로 명시적으로 실행한다.

클라이언트의 재생 제어 테스트는 Gam 요청과 로컬 Soloist 명령의 경로 분리, 권한 검사, 로컬 대기열 파일 보존, 퇴장 후 자동 재생 방지를 검증한다.
