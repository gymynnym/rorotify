# 설정 파일

[🇺🇸 English](config-files.md) / [🇰🇷 한국어](config-files.ko-KR.md)

Rorotify는 사용자 설정을 `~/.config/rorotify/` 아래 TOML 파일로, 실행 상태 파일을 `~/.local/state/rorotify/` 아래에 보관한다. `ROROTIFY_CONFIG` 환경 변수로 `config.toml` 경로를 변경할 수 있으며, `keybindings.toml`과 `themes.toml`도 같은 디렉터리에서 불러온다. 전체 구성은 [설정 예시](../../../apps/client/config/config.example.toml)를 참고한다.

## 파일 위치와 초기화

| 경로 | 역할 | 실시간 반영 |
| --- | --- | --- |
| `~/.config/rorotify/config.toml` | 화면, 창, 라이브러리, 재생, 캐시, Gam, 업데이트 설정 | 지원 |
| `~/.config/rorotify/themes.toml` | 라이트/다크 사용자 테마 정의 | 지원 |
| `~/.config/rorotify/keybindings.toml` | 사용자 지정 [커서와 단축키](keybindings.ko-KR.md) | 지원 |
| `~/.config/rorotify/credentials.toml` | 정적 인증 설정(`spotify.client_id`, `soloist.api_key`) | 제외 |
| `~/.local/state/rorotify/credentials.toml` | 갱신되는 `spotify.session` 토큰 | 앱 관리 |
| `~/.local/state/rorotify/queue.toml` | 저장된 [재생 대기열](../playback/queue.ko-KR.md) | 앱 관리 |
| `~/.local/state/rorotify/update.toml` | [자동 업데이트](updates.ko-KR.md) 확인 캐시 | 앱 관리 |
| `~/.local/state/rorotify/themes.toml` | 기본 테마 추가 반영 이력 | 앱 관리 |
| `~/.cache/rorotify/artwork/` | 디스크 [앨범 아트 캐시](#앨범-아트-캐시) | 앱 관리 |

앱을 시작하면 [기본 설정 예시](../../../apps/client/config/)를 기준으로 `~/.config/rorotify/`의 `config.toml`, `themes.toml`, `keybindings.toml`, `credentials.toml` 중 없는 파일만 생성한다. `~/.local/state/rorotify/` 아래 상태 파일과 필요한 상위 디렉터리는 자동으로 생성한다.

실행 시 `~/.config/rorotify/credentials.toml`의 TOML 형식이 잘못되었거나 `spotify.client_id`가 비어 있거나 32자리 16진수 형식에 맞지 않거나, 입력된 `soloist.api_key`가 유효한 키 형식에 맞지 않으면 인증 정보 입력 폼을 표시한다. 각 입력 칸은 마스킹(`masked`) 상태로 읽을 수 있는 기존 값을 미리 채워 표시하며 관련 대시보드 링크와 간단한 안내를 제공한다. 저장하면 기존 주석을 보존하며 파일을 원자적으로 갱신하고 Spotify 로그인 단계로 이어진다.

## 저장과 실시간 반영

앱은 `config.toml`, `themes.toml`, `keybindings.toml`을 감시한다. 외부 편집기에서 파일을 저장하면 변경한 설정을 실행 중인 앱에 즉시 반영하고 생략한 항목은 기본값을 적용한다. `credentials.toml`은 감시 대상에서 제외한다.

감시 대상 세 파일은 각각 독립적으로 검증한다. 파일 형식이나 값이 잘못되면 해당 파일의 마지막 정상 설정을 유지하고 오류를 표시한다. 처음 실행할 때부터 오류가 있으면 기본값을 적용하며, 파일을 수정해 저장하면 정상 설정을 다시 불러오고 오류 표시를 해제한다.

목록 종류, 보기 방식, 사이드바 접힘, 로컬 재생 음량과 창 위치는 직접 조작할 때 자동 저장한다. 자동 저장 시 디스크의 최신 파일에서 앱이 변경한 항목만 수정하며 기존 주석과 알 수 없는 항목을 보존한다. 자동 저장을 기다리는 동안 같은 항목을 외부에서 수정하면 외부 값을 우선한다. 설정 창에서 편집 중인 값은 유지하며, 같은 항목을 서로 다르게 변경한 경우에는 저장을 중단하므로 설정 창을 다시 열어 파일의 최신 값을 확인할 수 있다. 모든 설정 파일은 임시 파일 작성과 원자적 교체로 저장하며 Unix 파일 권한은 소유자 읽기/쓰기로 제한한다.

일부 설정은 즉시 소급하지 않고 다음 수명 주기에 반영한다. `window.x`, `window.y`는 다음 창 복원 시 적용하며, `gam.server_url`을 변경해도 참여 중인 그룹 연결은 유지하고 다음 연결부터 새 주소를 사용한다.

## 설정 항목

| 항목 | 동작과 허용 범위 |
| --- | --- |
| `window.zoom` | 화면 배율. 기본값은 `1.0`이며 `1.0`부터 `2.0`까지 지정할 수 있다. |
| `window.restore_bounds` | 창 크기와 위치 복원 |
| `window.width`, `window.height` | 창 크기, 너비 1080~16384, 높이 600~16384 |
| `window.x`, `window.y`, `window.maximized` | 창 이동이나 크기 변경 시 저장하는 위치와 최대화 상태 |
| `appearance.locale` | 화면 언어. `system`(기본값), `en-US`, `ko-KR`, `ja-JP`, `zh-CN` 중 선택 |
| `appearance.theme` | `system`, `light`, `dark` |
| `appearance.font_family` | 빈 문자열이면 [IBM Plex Sans를 언어에 맞게 자동 선택](../design/typography.ko-KR.md)한다. 설치한 글꼴이나 내장 글꼴의 이름을 입력하면 화면과 곡 정보에 해당 글꼴을 우선 적용한다. |
| `appearance.font_size` | 글자 크기, 8~24 |
| `appearance.opacity` | 배경 불투명도, 0~1 |
| `appearance.background_blur` | 창 배경 흐림 |
| `appearance.animations` | 앱 전체 애니메이션. 기본값 `true`는 운영체제의 동작 줄이기 설정을 따르며 `false`는 애니메이션을 끈다. |
| `themes.light`, `themes.dark` | `themes.toml`에 정의한 라이트/다크 테마 이름. 빈 문자열이면 기본 테마를 적용한다. 기존 `[colorscheme]` 섹션도 별칭으로 호환한다. |
| `effect.active` | [이펙트 선택](../design/effects.ko-KR.md#선택과-설정) |
| `effect.<effect_key>.*` | 이펙트별 세부 설정. 지원하는 키와 범위는 [이펙트 명세](../design/effects.ko-KR.md)를 참고한다. |
| `sidebars.library.collapsed`, `sidebars.queue.collapsed` | 각 사이드바 접힘 상태 |
| `sidebars.library.width`, `sidebars.queue.width` | 펼친 사이드바 너비, 160~480 |
| `library.home_destination` | 사이드바 홈 버튼을 누르면 이동할 화면. `explore`, `albums`(기본값), `playlists`, `liked_songs` 중 선택 |
| `library.selected_tab` | `albums`, `playlists` |
| `library.view_mode` | 조회와 검색 화면의 `grid`, `table`. 상세 곡 목록은 항상 목록으로 표시 |
| `playback.audio_quality` | [로컬 음원 재생 품질](../integration/soloist.ko-KR.md#음원-재생-품질). 생략하면 `lossless`를 요청한다. `default`는 Spotify의 기존 설정을 복원한다. `normal`, `high`, `very_high`도 지원한다. |
| `playback.volume` | [로컬 재생 음량](../playback/volume.ko-KR.md), `0`~`100` 정수(기본값 `50`). 로컬 음량을 변경하면 자동 저장하고 곡 전환과 재실행 후에도 유지한다. |
| `playback.progress_bar_size` | 진행 막대 영역의 너비 비율, 0~1 |
| `playback.external_device_queue` | 외부 기기 전환 및 재생 시 현재 곡과 함께 예정 대기열까지 전송할지 여부 (기본값 `true`). `false`면 현재 곡만 전송 |
| `cache.artwork.enabled` | 앨범 아트 캐시 사용 여부 |
| `cache.artwork.memory_size_mb` | 메모리 캐시 한도, MB 단위 양의 정수 |
| `cache.artwork.disk_size_mb` | 디스크 캐시 한도, MB 단위 양의 정수 |
| `gam.server_url` | Gam 제어 서버의 `ws`/`wss` 주소 |
| `gam.profile.username` | Gam 표시 이름, 빈 문자열이면 Spotify 사용자 이름 적용 |
| `gam.profile.avatar` | HTTPS 이미지 URL 또는 PNG/JPEG data URI, 빈 문자열이면 이미지 없이 표시 이름 첫 글자 아바타 적용 |
| `gam.permissions.*` | 새 Gam 그룹을 시작할 때 멤버에게 부여하는 기본 권한 (`add`, `remove`, `reorder`, `shuffle`, `play`, `pause`, `skip`, `seek`, `repeat`, 기본값 모두 `true`) |
| `updates.check_on_startup` | 앱 시작 시 GitHub 릴리스에서 클라이언트 업데이트를 자동으로 확인할지 여부(기본값 `true`). 자세한 동작은 [자동 업데이트](updates.ko-KR.md)를 참고한다. |

화면 배율(`window.zoom`)은 설정의 창/화면 탭이나 [단축키](keybindings.ko-KR.md)로 조절한다. 단축키로 변경한 배율은 창 크기와 `appearance.font_size` 값을 유지한 채 즉시 적용하고 자동 저장한다. 배율을 높여 표시 공간이 좁아지면 사이드바 표시 너비와 그리드 열 수를 조절하고, 목록에서는 가수나 소유자를 제목 아래에 표시한다.

## 사용자 테마 (`themes.toml`)

`~/.config/rorotify/themes.toml`에 `[<이름>.light]`와 `[<이름>.dark]` 형식으로 여러 사용자 테마를 정의할 수 있다. [테마 예시](../../../apps/client/config/themes.example.toml)에는 초록, 빨강, 검정, 흰색을 조합한 `[christmas.light]`와 `[christmas.dark]` 프리셋을 포함한다. 테마는 [이펙트](../design/effects.ko-KR.md)와 독립적으로 선택한다. 각 섹션에서 색상 항목(`*_color`), 모서리 반경(`radius`, `radius_lg`, `0`~`32` px), 그림자 여부(`shadow`, `true`/`false`)를 지정할 수 있다.

```toml
[catppuccin-mocha.dark]
radius = 6
radius_lg = 8
shadow = true
bg_color = "#1e1e2e"
fg_color = "#cdd6f4"
primary_color = "#89b4fa"
```

`config.toml`의 `[themes]`에서 라이트/다크 모드별 테마 이름을 지정한다.

```toml
[themes]
light = "catppuccin-latte"
dark = "catppuccin-mocha"
```

생략한 항목은 GPUI Kit 기본값(`radius = 6`, `radius_lg = 8`, `shadow = true`)을 따른다. `radius`만 지정하고 `radius_lg`를 생략하면 `radius`가 `0`일 때 `0`, 그 외에는 `radius + 2`로 자동 파생한다. 사용 중인 테마의 색상, 반경, 그림자 값을 수정하면 GPUI Kit 컴포넌트와 앱 화면 전체에 즉시 반영한다.

새 버전에 `christmas` 같은 기본 테마가 추가되면 앱을 시작할 때 유효한 기존 `themes.toml`에 해당 이름의 테마가 없는 경우 기존 주석과 사용자 테마를 보존하며 최초 1회만 자동으로 추가한다. 반영 이력은 `~/.local/state/rorotify/themes.toml`에 기록하므로 사용자가 나중에 삭제한 테마는 다음 실행 시 다시 추가하지 않는다. 시작 시 `themes.toml`에 오류가 있으면 파일을 변경하지 않으며, 오류를 수정한 뒤 다시 실행하면 미반영 테마를 추가한다.

## 앨범 아트 캐시

설정 화면의 `성능` 탭에서 앨범 아트 캐시 사용 여부와 용량 한도를 변경한다. 메모리 사용량은 긴 변이 최대 320픽셀인 이미지와 단계별 축소 이미지의 픽셀 크기를 합산한 추정치다. 미리 읽은 이미지에도 메모리 한도를 적용한다. 디스크 사용량에는 원본 이미지와 메타데이터가 포함된다. 디스크 파일 읽기, 무결성 검사, 디코딩과 축소 작업은 여러 스레드에서 병렬로 처리한다. 캐시를 비활성화하면 미리 읽기를 중단하며, 기존 디스크 파일은 보존하고 다시 활성화할 때까지 재사용하지 않는다.

캐시 삭제 버튼은 설정 저장과 관계없이 즉시 메모리 캐시와 디스크 파일을 삭제한다. 현재 화면에 필요한 이미지는 표시를 유지하다가 해당 화면에서 사라지면 해제한다. 화면 표시용 이미지는 캐시 한도와 별도로 사용할 수 있다.

모든 운영체제에서 사용자 홈 기준 `~/.cache/rorotify/artwork/`에 원본 JPEG/PNG와 만료 시각, 검증 정보가 담긴 JSON 파일을 저장한다. 이미지 URL의 SHA-256 해시 전체를 파일명으로 사용하고 앞 두 자리로 하위 폴더를 구분한다. 손상된 파일은 삭제하고 다시 다운로드한다. 용량 한도를 초과하면 가장 오래 사용하지 않은 항목부터 삭제한다.
