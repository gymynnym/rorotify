# 자동 업데이트

[🇺🇸 English](updates.md) / [🇰🇷 한국어](updates.ko-KR.md)

Rorotify 데스크톱 클라이언트는 GitHub 릴리스에서 최신 정식 클라이언트 빌드(`client-vX.Y.Z`)를 확인하고, 암호화 서명과 체크섬을 검증한 뒤 설치된 실행 파일이나 macOS 앱 번들을 교체한다.

## 업데이트 확인과 캐시

`updates.check_on_startup`이 켜져 있으면(기본값) 앱 시작 시 백그라운드에서 최신 정식 릴리스를 조용히 확인하며, 네트워크 오류는 사용자에게 노출하지 않는다. 확인 상태(`last_checked_at`, `etag`, `skipped_version`, 캐시된 릴리스 정보)는 `~/.local/state/rorotify/update.toml`에 원자적으로 저장한다.

- 시작 시 백그라운드 확인은 6시간 쿨다운을 적용하고 `If-None-Match`(`ETag`) 헤더를 전송해 `304 Not Modified` 응답 시 GitHub API 한도를 소모하지 않는다.
- **설정 → 업데이트**에서 수동으로 확인하면 쿨다운을 건너뛰고 즉시 최신 릴리스를 평가하며 상태나 오류를 표시한다.
- 건너뛰지 않은 새 버전을 발견하면 하단 상태바에 알림을 표시하고, 보기 버튼으로 업데이트 대화상자를 열 수 있다.

## 검증과 보안

업데이트를 적용하기 전에 다음 검증을 수행한다.

1. **신뢰 호스트 제한**: HTTPS 연결만 허용하며 리다이렉트도 허용된 GitHub 릴리스 도메인으로만 제한한다.
2. **Ed25519 서명 검증**: `SHA256SUMS.txt`와 `SHA256SUMS.txt.sig`를 내려받아 도메인 프리픽스 `rorotify-client-update-v1\n`과 함께 [update-public-key.txt](../../../apps/client/config/update-public-key.txt)의 내장 공개키로 엄격 검증(`verify_strict`)한다. 공개키가 비어 있거나 서명이 일치하지 않으면 앱 내 설치를 차단한다.
3. **SHA-256 해시 검증**: 내려받은 플랫폼 `.zip` 아카이브의 SHA-256 해시를 계산해 서명 검증을 통과한 `SHA256SUMS.txt` 항목과 비교한다.
4. **압축 파일 안전 검사**: 다운로드와 압축 해제 크기를 제한하며 경로 탈출(Zip Slip)이나 심볼릭 링크가 포함된 엔트리를 거부한다.

## 플랫폼별 교체와 폴백

쓰기 가능한 경로에 직접 설치한 릴리스 빌드에서 앱 내 교체를 지원한다.

- **macOS (`rorotify.app`)**: 같은 부모 폴더의 임시 디렉터리에 새 `.app` 번들을 압축 해제한 뒤 기존 번들을 `.rorotify.app.old`로 이동하고 새 번들을 원래 경로로 교체(실패 시 자동 롤백)한다. Soloist를 정상 종료한 뒤 `open -n`으로 새 번들을 실행한다.
- **Windows (`rorotify.exe`)**: 같은 폴더에 새 실행 파일을 추출한 뒤 실행 중인 `rorotify.exe`를 `rorotify.exe.old`로 이름 변경하고 새 파일을 배치(실패 시 자동 롤백)한다. Soloist를 종료한 뒤 새 실행 파일을 시작한다.
- **Linux (`rorotify`)**: 같은 폴더의 임시 파일에 `0o755` 권한으로 추출한 뒤 `rename`으로 원자적 교체한다. Soloist를 종료한 뒤 새 실행 파일을 시작한다.

이전 버전 백업(`.old`)은 다음 앱 실행 시 자동으로 삭제한다.

다음 환경에서는 앱 내 교체를 비활성화하고 수동 안내 또는 GitHub 릴리스 페이지 열기로 폴백한다.

- 개발 빌드(`debug_assertions`)
- 패키지 관리자 설치: **Homebrew**(`brew upgrade --cask rorotify`) 및 **Scoop**(`scoop update rorotify`)
- macOS App Translocation 경로(`/AppTranslocation/`) 또는 `.app` 번들 외부 실행
- 쓰기 권한이 없는 설치 경로(`/usr/bin` 등 보호된 시스템 폴더)
- 릴리스 서명 검증 공개키가 포함되지 않은 빌드
