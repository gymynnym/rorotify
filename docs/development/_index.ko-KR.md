# 개발

[🇺🇸 English](_index.md) / [🇰🇷 한국어](_index.ko-KR.md)

기능 동작은 [기능 문서](../ARCHITECTURE.ko-KR.md#기능)에서 설명하고, 이 디렉터리에서는 개발 환경과 검증, 배포 흐름을 설명한다. 명령은 별도 안내가 없으면 저장소 루트에서 실행한다.

- [개발 환경 준비](setup.ko-KR.md)
- [린트](lint/_index.ko-KR.md)
- [포맷](format/_index.ko-KR.md)
- [테스트](test/_index.ko-KR.md)
- [의존성 감사](audit/_index.ko-KR.md)
- [지속적 통합](ci/_index.ko-KR.md)
- [릴리스](release/_index.ko-KR.md)
- [Git 훅](git-hooks/_index.ko-KR.md)

변경 후 다음 검사를 실행한다. 검사별 세부 명령은 [mise 설정](../../mise.toml)에서 관리한다.

```sh
mise run format:check
mise run lint
mise run test
mise run audit
```
