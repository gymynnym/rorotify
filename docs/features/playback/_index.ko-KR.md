# 재생

[🇺🇸 English](_index.md) / [🇰🇷 한국어](_index.ko-KR.md)

대기열은 Rorotify가 관리하고, 로컬 곡 재생은 Soloist, 외부 기기 제어는 Spotify Web API에 연결한다. 현재 곡, 앨범 아트, 재생 위치는 실제 재생 상태를 표시한다. 진행 막대는 수신한 위치를 기준으로 로컬에서 보간한다.

`mise run apps:client:build`로 빌드하고 `mise exec -- cargo run -p rorotify`로 실행한다. `mise exec -- cargo run -p rorotify -- --check-integration`으로 인증 정보는 출력하지 않고 연결 결과만 확인한다.

- [진행 막대](progress-bar.ko-KR.md)
- [재생/일시정지](play-pause.ko-KR.md)
- [재생 기기 선택](device-selection.ko-KR.md)
- [음량](volume.ko-KR.md)
- [셔플](shuffle.ko-KR.md)
- [반복 모드](repeat-mode.ko-KR.md)
- [재생 대기열](queue.ko-KR.md)
