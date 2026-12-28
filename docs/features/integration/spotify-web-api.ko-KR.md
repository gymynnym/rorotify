# Spotify Web API 연동

[🇺🇸 English](spotify-web-api.md) / [🇰🇷 한국어](spotify-web-api.ko-KR.md)

`~/.config/rorotify/credentials.toml`의 `spotify.client_id`와 `~/.local/state/rorotify/credentials.toml`의 `spotify.session`을 사용한다. 세션의 `client_id`가 있으면 해당 값을 우선한다. 앱 시작 시 인증 파일 검증과 초기 입력 폼 동작은 [설정 파일](../settings/config-files.ko-KR.md)을 따른다.

## 인증과 토큰 갱신

- 저장된 세션이 없으면 인증 화면의 **Spotify로 로그인** 버튼으로 브라우저 PKCE 인증을 시작한다. 로컬 콜백 서버는 `http://127.0.0.1:43821/callback`부터 다음 포트를 순차적으로 시도해 비어 있는 포트를 열고(범위가 모두 사용 중이면 OS가 할당한 임시 루프백 포트로 대체), 인증 코드를 토큰으로 교환해 `~/.local/state/rorotify/credentials.toml`에 자동 저장한다. Spotify PKCE는 동적 루프백 포트를 허용하므로 Spotify Developer Dashboard에는 `http://127.0.0.1:<port>/callback` 형식의 어떤 포트를 등록해도 동작한다.
- `access_token`, `refresh_token`, `expiry`로 인증하고 만료되거나 인증이 거부되면 토큰을 갱신한다.
- 갱신한 세션은 다른 설정 항목을 보존하며 인증 파일에 원자적으로 저장한다.
- 라이브러리와 재생 작업 스레드의 토큰 갱신을 직렬화하고 다른 스레드가 갱신한 세션을 재사용한다.

## API 사용

- [아티스트 상세](../library/artists.ko-KR.md)는 `GET /v1/artists/{id}`로 프로필을 조회하고, `GET /v1/artists/{id}/albums`의 `include_groups`로 음반 유형을 지정하며, `GET /v1/search`의 아티스트 필터로 곡을 검색한다.
- 저장한 앨범, 내 플레이리스트, 상세 곡 목록과 아티스트/앨범/플레이리스트/곡 검색 결과를 페이지 단위로 조회하며, 좋아요 표시한 곡, 저장한 앨범, 팔로우한 플레이리스트 변경과 플레이리스트 삭제는 `/v1/me/library`로, 새 플레이리스트 생성은 `POST /v1/me/playlists`로, 플레이리스트 정보 수정은 `PUT /v1/playlists/{id}`로, 편집 가능한 플레이리스트 곡 수정은 `/v1/playlists/{id}/items`로 처리한다. [라이브러리](../library/_index.ko-KR.md)
- 현재 재생 상태와 기기 목록을 조회하고 재생/일시정지, 탐색, 음량 조절, 기기 전환을 요청한다. 대기열은 조회하거나 변경하지 않는다. 사용자 프로필에서 표시 이름을 조회해 사이드바에 표시한다.
- 네트워크 요청은 별도 작업 스레드에서 처리하며 요청 제한의 재시도 대기 시간을 준수한다. 본문 없는 `PUT`, `POST`, `DELETE` 요청에는 `Content-Length: 0`을 명시해 HTTP 411 응답을 방지하며, 라이브러리 항목 URI는 쿼리 문자열로 전달한다.

## 인증 권한

[Spotify PKCE 인증](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization-code-pkce-flow)에서 사용할 기능에 맞춰 [권한](https://developer.spotify.com/personal/documentation/web-api/concepts/scopes)을 요청한다. 인증 요청의 `scope` 값은 공백으로 구분한다.

- 재생 상태와 기기 조회에는 `user-read-playback-state`, [재생 제어](https://developer.spotify.com/documentation/web-api/reference/start-a-users-playback)에는 `user-modify-playback-state`와 Spotify Premium이 필요하다.
- 저장한 앨범과 좋아요 표시한 곡 조회에는 `user-library-read`, 좋아요 표시한 곡과 저장한 앨범 추가/제거에는 `user-library-modify`, 비공개 플레이리스트 조회에는 `playlist-read-private`, 공동 편집 플레이리스트 조회에는 `playlist-read-collaborative`, 플레이리스트 생성, 정보 수정, 삭제, 팔로우/언팔로우와 소유하거나 공동 편집 가능한 플레이리스트 곡 수정에는 `playlist-modify-public`과 `playlist-modify-private`이 필요하다.
