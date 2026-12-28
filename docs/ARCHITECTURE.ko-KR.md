# Rorotify 아키텍처

[🇺🇸 English](ARCHITECTURE.md) / [🇰🇷 한국어](ARCHITECTURE.ko-KR.md)

Rorotify는 Rust와 GPUI Kit 기반의 low-memory 네이티브 Spotify 클라이언트다.

## 폴더 구조

- `apps/`: 실행 애플리케이션 모음
  - `client/`: Rust 네이티브 클라이언트
  - `server/`: Go Gam 서버
- `crates/`: Rust 공용 크레이트
  - `core/`: 공용 트랙, 재생 상태, 대기열 도메인
  - `gam/`: P2P 및 MLS 기반 Gam 세션 엔진
- `scripts/`: 개발과 배포 자동화 스크립트
  - `bundle/`: 클라이언트 번들, 릴리스 노트와 서버 Docker 태그 유틸리티
  - `hooks/`: Git 훅 검사
- `docs/`: 프로젝트 문서
  - `deploy/`: 서버 배포 안내
  - `features/`: 기능별 상세 문서
  - `development/`: 개발 환경, 검증과 배포 문서

각 문서 폴더의 `_index.md`는 제목, 언어 이동, 한 줄 설명과 해당 폴더의 세부 문서 링크만 제공하는 인덱스 역할을 수행한다.

## 기능

| 한글 기능명 | 영문 기능명 | 설명 |
| --- | --- | --- |
| 연동 | [Integration](features/integration/_index.ko-KR.md) | 클라이언트를 Spotify Web API와 Soloist에 연동한다. |
| 디자인 | [Design](features/design/_index.ko-KR.md) | 화면 배치, 색상 테마, 글꼴, 배경 흐림, 불투명도와 이펙트를 정의한다. |
| 설정 | [Settings](features/settings/_index.ko-KR.md) | 로컬 설정 파일을 사용한다. |
| 재생 | [Playback](features/playback/_index.ko-KR.md) | 재생을 제어하고 현재 곡을 표시하며 자체 대기열을 관리한다. |
| 라이브러리 | [Library](features/library/_index.ko-KR.md) | 아티스트, 앨범과 플레이리스트를 탐색하고 보관함과 Spotify 카탈로그를 검색한다. |
| Gam | [Gam](features/gam/_index.ko-KR.md) | P2P와 양자 내성 MLS로 대기열과 참가자별 재생 상태를 동기화한다. |

## 개발

[개발 문서](development/_index.ko-KR.md)에서 환경 준비, 린트, 포맷, 테스트, 의존성 감사, CI, 릴리스와 Git 훅을 설명한다.
