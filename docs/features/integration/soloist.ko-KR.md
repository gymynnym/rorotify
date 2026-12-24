# Soloist 연동

[🇺🇸 English](soloist.md) / [🇰🇷 한국어](soloist.ko-KR.md)

## 설치와 업데이트

**설정 → 재생 → Spotify Soloist**에서 설치 상태를 확인한다. 탭을 열면 Soloist 설치 상태는 로컬 파일로만 판별한다. 앱에 Soloist를 포함하지 않으며, **설치** 또는 **업데이트**를 누를 때만 사용자 기기에서 Spotify 공식 HTTPS 배포 서버로 직접 요청한다. 설정 저장은 필요하지 않다.

- macOS Apple Silicon, Windows x86_64, Linux x86_64/ARM64/ARMv7에서 앱 내 설치를 지원한다. 다른 환경에서는 [공식 다운로드 페이지](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates)를 안내한다.
- 다운로드 요청은 리디렉션을 따르지 않는다. 압축 파일에서 대상 실행 파일만 같은 디렉터리의 임시 파일로 추출한다. 다운로드나 압축 검사가 실패하면 기존 파일을 유지한다.
- 먼저 실행 파일을 원자적으로 교체한다. Windows에서 접근 거부나 공유 위반이 발생하면 재시도한다. 계속 접근이 거부되면 기존 실행 파일의 이름을 `.rorotify-soloist.exe.old`로 바꾼 뒤 새 파일을 설치한다. 설치에 실패하면 백업 복원을 시도하고, 업데이트에 성공할 때마다 백업 삭제를 시도한다.
- 로컬 대기열 재생 세션을 종료하고 Gam에서 나간 후 업데이트할 수 있다. 대기 중인 앱 소유 프로세스는 교체 직전에 종료한다. API 키가 설정되어 있으면 교체 후 다시 연결한다.
- 설치 파일 준비나 실행 파일 교체에 실패하면 오류 메시지에 실패한 단계를 표시한다. 운영체제가 오류 코드를 제공하면 함께 표시한다.
- 빌드가 만료되면 재생 탭에서 업데이트한다. 주기적으로 업데이트를 확인하거나 다운로드하지 않는다.

## Spotify 연결과 재설치

최초 설치 후에는 Rorotify를 실행한 상태에서 같은 네트워크의 Spotify 앱을 열고 기기 목록에서 `Rorotify`를 선택한다. [Spotify Connect 인증](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication)이 완료되면 재생 탭의 연결 안내가 사라진다. 이후에는 로컬 대기열에서 곡을 재생할 수 있다.

- 앱 내 업데이트는 실행 파일만 교체한다. Windows에서 `%LOCALAPPDATA%\rorotify\soloist` 폴더 전체를 삭제하면 `state`에 저장한 연결 정보도 삭제되므로 재설치 후 다시 연결한다.
- Spotify에 연결하기 전에 재생이나 기기 전환을 요청하면 연결 대기 프로세스를 유지하고 기기 선택 방법을 안내한다. 한 곡 재생 프로세스를 시작하지 못하면 다시 연결 대기 모드로 복귀한다.
- 기기 목록에 Rorotify가 나타나지 않으면 [Spotify의 기기 검색 안내](https://developer.spotify.com/personal/documentation/soloist/tutorials/getting-started)에 따라 같은 로컬 네트워크에 연결했는지, VPN이나 방화벽이 기기 검색을 차단하는지 확인한다.
- Soloist 시작 오류는 `state/soloist.log`의 종료 안내를 제외한 진단 메시지로 표시한다. 로그를 공유할 때는 API 키와 계정 정보를 가린다.

## 수동 설치

실행 파일을 다음 위치에 직접 설치할 수도 있다.

- **Windows**: `%LOCALAPPDATA%\rorotify\soloist\soloist.exe` (`rorotify.exe`와 같은 폴더도 가능)
- **macOS**: `~/Library/Application Support/rorotify/soloist/soloist` (`rorotify` 실행 파일과 같은 폴더도 가능)
- **Linux**: `~/.local/share/rorotify/soloist/soloist` (`rorotify` 실행 파일과 같은 폴더도 가능)

`ROROTIFY_SOLOIST_BIN`으로 실행 파일을 지정하면 앱 내 설치 버튼을 숨긴다. 실행 파일이 앱 실행 폴더나 `PATH`에만 있으면 외부 설치로 표시한다. 이때 **설치**를 누르면 앱 데이터 폴더에 새로 설치하며 기존 외부 파일은 유지한다.

## 음원 재생 품질

**설정 → 재생 → 음원 재생 품질**에서 선택한 값을 `config.toml`의 `[playback]` 아래 `audio_quality`에 저장한다. 항목을 생략한 기존 설정에도 무손실을 적용한다.

| 선택 항목 | 설정값 | 요청하는 품질 |
| --- | --- | --- |
| 무손실 | `lossless` | 지원하는 음원에서 무손실 재생을 요청한다. 앱 기본값이다. |
| 매우 높음 | `very_high` | 약 320 kbps |
| 높음 | `high` | 약 160 kbps |
| 보통 | `normal` | 약 96 kbps |
| Spotify 기본값 | `default` | 앱이 덮어쓴 음질 항목을 복원하고 Spotify의 설정을 따른다. |

설정을 저장하거나 파일을 수정하면 다음에 Rorotify가 Soloist를 시작할 때 적용한다. 현재 곡은 중단하지 않으며 자체 대기열에서는 다음 곡부터 반영한다. 외부 Spotify Connect 기기와 이미 실행 중인 외부 Soloist에는 변경을 요청하지 않는다. Gam 참가자는 각자 자신의 기기에서 품질을 선택한다.

같은 곡을 다른 품질로 재생할 때 이전 음원이 재사용되지 않도록 품질별로 오디오 캐시 경로를 분리한다. Soloist를 시작하기 전에 상태 폴더의 `cache/Storage/index.dat`를 `rorotify-audio-indexes`에 품질별로 보관하고 선택한 품질의 인덱스를 복원한다. Spotify 기본값을 선택하면 기존 캐시 경로와 인덱스를 다시 사용한다. 여러 품질을 번갈아 선택하면 캐시가 차지하는 디스크 공간이 늘어날 수 있다.

이 기능은 Soloist의 비공식 설정 형식을 사용하는 실험적 기능이다. Soloist 업데이트에 따라 적용 방식이 달라질 수 있다. 표시한 값은 요청한 품질이며 실제 스트림은 [음원, 요금제, 네트워크와 기기 지원 여부](https://support.spotify.com/kr-ko/article/lossless-audio-quality/)에 따라 달라진다. 무손실을 선택해도 손실 압축 음원이 재생될 수 있다.

앱은 Soloist의 `state/settings/prefs`와 `state/settings/Users/*/prefs`에서 음질 관련 키만 변경한다. 각 파일과 같은 폴더의 `rorotify-audio-quality.json`에 기존 음질 값과 마지막으로 요청한 품질을 기록한다. 다른 설정은 유지하고 파일별로 원자적으로 교체한다. Spotify 기본값을 선택하면 다음 실행 시 원래 없던 항목은 제거하고 이후에 직접 변경한 값은 유지한다.

## 실행과 종료

`~/.config/rorotify/credentials.toml`의 `soloist.api_key`로 Soloist를 실행한다. `config.toml`과 `themes.toml`은 클라이언트의 화면 설정에 적용하며 Soloist 실행 옵션은 설정 파일에서 변경할 수 없다.

- 실행 파일은 `ROROTIFY_SOLOIST_BIN`, 앱 데이터 디렉토리의 `rorotify/soloist/soloist`(Windows는 `soloist.exe`), `rorotify` 실행 파일과 같은 디렉토리, `PATH` 순서로 탐색한다.
- 연결 세션은 앱 데이터 디렉토리의 `rorotify/soloist/state`에 저장하며 오디오는 시스템 기본 출력 장치로 재생한다.
- 로컬 WebSocket은 루프백 주소와 운영체제가 할당한 포트로 연결한다.
- 초기 연결과 상태 조회에는 Spotify Connect 모드를 사용한다.
- 자체 대기열 재생 시 `--single-track`으로 선택한 곡 하나만 재생한다. 대기열 전체를 Soloist에 전달하지 않는다.
- 곡의 끝부분에서 한 곡 재생 프로세스가 정상 종료되면 Rorotify가 다음 항목을 선택한다. Soloist가 일시정지 명령에 응답한 뒤 종료되면 프로세스 로그에서 재생 진행 시간 초과 여부를 확인한다. 해당 기록이 있으면 [시간 초과 후 재생 재개](../playback/play-pause.ko-KR.md)를 지원한다.
- 일시정지, 재개와 탐색 명령은 응답을 확인하며 재생 이벤트를 보존해 화면에 반영한다.
- 마지막 창을 닫거나 앱을 정상 종료하면 재생 작업을 종료하고 앱이 직접 실행한 Soloist 프로세스의 종료를 기다린다. 외부에서 실행한 Soloist는 계속 동작한다. 외부 프로세스에 연결 중이면 자체 대기열 재생을 시작하지 않고 안내한다.

한 곡 재생 모드는 Spotify의 원격 제어와 재생 전송을 지원하지 않는다. 자체 대기열 재생을 정지하면 기기를 다시 선택할 수 있다. [한 곡 재생 모드](https://developer.spotify.com/documentation/soloist/features#single-track-mode)
