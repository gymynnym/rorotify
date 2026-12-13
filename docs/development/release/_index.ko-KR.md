# 릴리스

[🇺🇸 English](_index.md) / [🇰🇷 한국어](_index.ko-KR.md)

클라이언트와 Gam 서버는 한 저장소에서 각자의 태그와 버전으로 배포한다. 같은 커밋에서도 제품별 릴리스를 생성할 수 있다. 제품 버전과 Gam 연결 프로토콜 버전은 별도로 관리한다.

- [로컬 빌드와 번들](bundles.ko-KR.md)
- [태그 기반 배포](publishing.ko-KR.md)

빌드에는 Cargo와 Go, 클라이언트 패키징에는 [Go 번들 스크립트](../../../scripts/bundle/main.go), 서버 컨테이너 패키징에는 [Dockerfile](../../../apps/server/Dockerfile), 배포에는 GitHub Actions, GitHub CLI와 GHCR을 사용한다.
