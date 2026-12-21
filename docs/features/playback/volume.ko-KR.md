# 음량

[🇺🇸 English](volume.md) / [🇰🇷 한국어](volume.ko-KR.md)

하단 재생 바의 음량 버튼에 마우스를 올리면 세로 슬라이더와 퍼센트 팝오버를 표시한다. 버튼을 누르면 음소거를 전환하며, 해제하면 마지막으로 수신한 음소거 이전 음량을 복원한다. 슬라이더를 드래그하는 동안 포인터가 바나 팝오버 바깥으로 벗어나도 팝오버를 유지한 채 세로 위치에 따라 화면 값을 즉시 갱신하고, 짧은 간격으로 최신 음량을 전송한다. 마우스 버튼을 놓으면 남은 변경을 즉시 요청한다. 팝오버가 닫혀도 마지막 조절값을 반영한다. 마우스와 키보드로 조작할 수 있다.

로컬 재생은 [Soloist WebSocket API](https://developer.spotify.com/personal/documentation/soloist/reference/websocket-api)의 `set_volume` 명령과 `volume_changed` 이벤트에 연결한다. 로컬 음량은 [`config.toml`](../settings/config-files.ko-KR.md#설정-항목)의 `playback.volume`에 자동 저장하며, Soloist를 시작할 때 `--initial-volume` 옵션으로 전달해 곡이 바뀌거나 앱을 다시 실행해도 유지한다. `config.toml`의 `playback.volume`을 수정하면 실행 중인 로컬 재생과 다음 곡에 즉시 반영한다. 외부 기기는 [Spotify 음량 API](https://developer.spotify.com/personal/documentation/web-api/reference/set-volume-for-users-playback)를 사용하며 재생 상태의 `device.volume_percent`를 표시하고 로컬 `playback.volume` 설정은 덮어쓰지 않는다.

음량을 제공하지 않거나 조절을 지원하지 않는 기기는 슬라이더를 비활성화한다. 다른 명령을 처리하는 동안에는 마지막으로 선택한 음량만 기억했다가 명령이 끝난 뒤 전송한다. 재생 기기가 변경되면 이전 기기의 대기 중인 음량 요청을 취소한다. 실패하면 수신한 상태를 복원하고 하단 상태 바에 오류를 표시한다.
