# Gam 서버 배포

[🇺🇸 English](server.md) / [🇰🇷 한국어](server.ko-KR.md)

Gam 서버 배포 방식은 Tailscale 자체 호스팅과 EC2 공개 배포 두 가지다.

| 구분 | Tailscale 자체 호스팅 | EC2 공개 배포 |
| --- | --- | --- |
| 참가자 | 접근을 허용한 Tailnet 사용자 | 서버에 접속할 수 있는 인터넷 사용자 |
| 제어 연결 | Caddy로 WSS 제공 | Caddy로 WSS 제공 |
| STUN/TURN | 서버의 Tailscale IPv4 주소 | EC2의 고정 공인 IPv4 주소 |
| 운영 시 고려 사항 | 호스트 가동 시간과 Tailnet 접근 정책 | 인스턴스 비용, TURN 전송량과 서비스 남용 |

두 방식 모두 제어 API는 `127.0.0.1:8787`에서 수신한다. Caddy가 TLS를 처리하고 `/v1/connect`를 WebSocket으로 연결한다. STUN/TURN 트래픽은 프록시를 거치지 않고 Go 서버가 직접 처리한다. [Gam 연결 구조](../features/gam/connection.ko-KR.md)

## 공통 준비

Linux(`amd64`, `arm64`)에서는 [GHCR 서버 이미지](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server)를 내려받아 Docker로 바로 실행할 수 있다. 컨테이너 이미지는 기본으로 `GAM_LISTEN=0.0.0.0:8787`, `GAM_TURN_LISTEN=0.0.0.0:3478`을 사용하므로 호스트 방화벽 및 포트 매핑을 배포 환경에 맞게 지정한다.

```sh
docker run -d --name rorotify-server --restart unless-stopped \
  -p 127.0.0.1:8787:8787 \
  -p 3478:3478/udp -p 3478:3478/tcp \
  -p 49152-49252:49152-49252/udp \
  -e GAM_TURN_PUBLIC_IP=203.0.113.10 \
  -e GAM_ALLOW_PRIVATE_PEERS=false \
  ghcr.io/gymynnym/rorotify-server:latest
```

소스에서 직접 빌드하려면 배포 대상과 같은 운영체제와 CPU 아키텍처에서 프로젝트 루트 기준으로 실행한다.

```sh
mise run apps:server:test
mise run apps:server:build
```

직접 빌드한 바이너리를 실행할 때는 아래에서 배포 방식에 맞는 환경 변수를 적용한 뒤 같은 셸에서 `./target/rorotify-server`를 실행한다. 상시 운영할 때는 전용 일반 사용자 계정으로 서비스를 실행하고 서비스 관리자에 같은 환경 변수를 등록한다. 서버를 재시작하면 진행 중인 Gam 그룹은 소멸한다.

## Tailscale 자체 호스팅

서버와 참가자 기기를 같은 Tailnet에 연결한다. 공유기에서 Gam 포트를 인터넷으로 포워딩하지 않는다.

### 접근 범위

[Tailscale Grants](https://tailscale.com/docs/reference/syntax/grants)에서 허용할 사용자 그룹을 출발지로, Gam 서버를 목적지로 지정한다. 기존 전체 허용 규칙이 같은 서버에 적용되면 제한적인 규칙을 추가해도 접근 범위가 줄어들지 않는다. 기존 규칙도 함께 점검한다.

| 허용 포트 | 용도 |
| --- | --- |
| `tcp:443` | Caddy의 HTTPS/WSS |
| `udp:3478`, `tcp:3478` | STUN/TURN 수신 |
| `udp:49152-49252` | TURN 중계 |

Caddy와 TURN 중계 소켓으로 들어오는 트래픽은 호스트 방화벽에서 Tailscale 인터페이스에만 허용한다. Linux의 기본 인터페이스 이름은 `tailscale0`이다.

### 서버와 클라이언트

```sh
GAM_IP="$(tailscale ip -4)"
export GAM_LISTEN=127.0.0.1:8787
export GAM_TURN_LISTEN="${GAM_IP}:3478"
export GAM_TURN_PUBLIC_IP="${GAM_IP}"
export GAM_ALLOW_PRIVATE_PEERS=false
```

Tailnet 관리 콘솔에서 MagicDNS와 HTTPS 인증서를 활성화한다. Caddy가 별도 시스템 계정(예: `caddy`)으로 실행된다면 `/etc/default/tailscaled`에 `TS_PERMIT_CERT_UID=caddy`를 추가하고 `tailscaled`를 재시작해 Caddy가 로컬 `tailscaled`에서 `*.ts.net` 인증서를 가져올 수 있게 한다.

같은 호스트에서 Caddy를 실행한다. `Caddyfile`의 도메인을 실제 Tailscale 호스트 이름으로 교체하고 설정을 적용한다. Caddy는 `*.ts.net` 도메인에 대해 [인증서 발급과 갱신](https://caddyserver.com/docs/automatic-https), [WebSocket 프록시](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy)를 자동으로 처리한다.

```caddyfile
rorotify.example.ts.net {
    reverse_proxy 127.0.0.1:8787
}
```

참가자의 `~/.config/rorotify/config.toml`에서 기존 `[gam]`의 서버 주소를 수정한다. 예시 호스트 이름을 실제 Tailscale 도메인으로 교체한다.

```toml
[gam]
server_url = "wss://rorotify.example.ts.net/v1/connect"
```

## EC2 공개 배포

**공개 전 점검** — 현재 서버는 그룹 생성자를 별도 계정으로 인증하지 않는다. E2EE는 대기열과 프로필을 보호하지만 서버 자원 남용을 방지하지 않는다. 불특정 다수에게 공개하기 전에 그룹 생성 빈도 제한, TURN 할당량과 대역폭 제한을 보완한다.

### 네트워크와 보안 그룹

EC2 인스턴스에 [Elastic IP](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/elastic-ip-addresses-eip.html)를 연결하고 도메인의 A 레코드가 해당 IP를 가리키도록 설정한다. [EC2 보안 그룹](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/infrastructure-security.html)과 호스트 방화벽에서 필요한 인바운드 트래픽만 허용한다.

| 포트 | 프로토콜 | 허용 범위 |
| --- | --- | --- |
| 80 | TCP | Caddy의 HTTP 인증서 검증과 HTTPS 리다이렉트를 위한 공개 접근 |
| 443 | TCP | HTTPS/WSS와 TLS 인증서 검증을 위한 공개 접근 |
| 3478 | UDP/TCP | STUN/TURN을 이용할 참가자의 공인 IP 대역 |
| 49152~49252 | UDP | TURN 중계에 참여할 피어의 공인 IP 대역 |
| 8787 | TCP | 외부 차단, 로컬 프록시에서만 접근 |
| 22 | TCP | 외부 차단, 관리 접속에는 AWS Systems Manager Session Manager 사용 |

참가자의 공인 IP를 미리 알 수 없는 공개 서비스에서는 STUN/TURN과 중계 포트도 인터넷에 공개해야 한다. 관리 포트와 제어 API 원본 포트는 계속 차단한다.

### 서버와 클라이언트

아래 예시의 `203.0.113.10`을 실제 Elastic IP로 교체한다.

```sh
export GAM_LISTEN=127.0.0.1:8787
export GAM_TURN_LISTEN=0.0.0.0:3478
export GAM_TURN_PUBLIC_IP=203.0.113.10
export GAM_ALLOW_PRIVATE_PEERS=false
```

Caddy를 같은 인스턴스에서 실행한다. `Caddyfile`의 도메인을 실제 주소로 교체하고 설정을 적용한다. Caddy는 [인증서 발급과 갱신](https://caddyserver.com/docs/automatic-https), [WebSocket 프록시](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy)를 지원한다.

```caddyfile
gam.example.com {
    reverse_proxy 127.0.0.1:8787
}
```

참가자의 `~/.config/rorotify/config.toml`에도 같은 도메인을 지정한다.

```toml
[gam]
server_url = "wss://gam.example.com/v1/connect"
```

## 배포 확인

1. 서버에서 `curl -fsS http://127.0.0.1:8787/health`를 실행해 `{"status":"ok"}` 응답을 확인한다.
2. 참가자 기기에서 실제 호스트 이름으로 `curl -fsS https://gam.example.com/health`를 실행해 인증서와 프록시 연결을 확인한다. Tailscale 배포라면 접근 권한이 없는 기기에서 연결이 차단되는지도 확인한다.
3. 서로 다른 네트워크의 클라이언트에서 같은 서버 주소로 Gam을 시작하고 초대, 대기열 변경, 호스트 승계를 확인한다. 초대 URL에는 비밀 정보가 포함되므로 로그에 기록하지 않는다.
4. 아래 명령에서 주소를 배포한 서버로 교체해 일반 연결과 TURN 강제 연결을 각각 검증한다. 각 테스트는 임시 그룹에서 호스트가 재생을 시작한 뒤 참가자가 입장하고 양쪽이 프로필과 현재 곡을 동기화하는지 확인한다. 실제 Spotify 음원을 재생하지 않는다.

```sh
ROROTIFY_GAM_TEST_URL=wss://gam.example.com/v1/connect mise exec -- cargo test -p rorotify-gam --test network deployed_ -- --ignored --nocapture
```

같은 기기에서 일반 연결에 성공해도 다른 네트워크에서 직접 연결할 수 있다는 보장은 없다. `deployed_turn_join_during_playback`이 실패하면 다음 항목을 점검한다.

- `GAM_TURN_PUBLIC_IP`가 참가자 기기에서 직접 접근할 수 있는 서버 주소인지 확인한다. HTTPS 프록시 주소로는 STUN/TURN 요청이 전달되지 않는다.
- `GAM_TURN_LISTEN`이 외부 요청을 수신하는 인터페이스에 바인딩되는지 확인한다. 현재 클라이언트의 WebRTC 구현은 TURN에 UDP를 사용하므로 TCP만 허용하면 중계할 수 없다.
- 클라우드 방화벽, 호스트 방화벽과 컨테이너 포트 매핑에서 STUN/TURN 수신 포트와 UDP 중계 범위를 모두 확인한다. 중계 포트는 외부와 내부의 포트 번호가 일치해야 한다.
