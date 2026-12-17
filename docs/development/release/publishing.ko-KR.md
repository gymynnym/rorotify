# 태그 기반 배포

[🇺🇸 English](publishing.md) / [🇰🇷 한국어](publishing.ko-KR.md)

클라이언트와 Gam 서버는 한 저장소에서 각자의 태그와 버전으로 배포한다. 같은 커밋에서도 제품별 릴리스를 생성할 수 있으며, 제품 버전과 Gam 연결 프로토콜 버전은 별도로 관리한다. 릴리스 전 로컬에서 [포맷, 린트, 테스트와 감사](../_index.ko-KR.md)를 완료한다. 제품에 해당하는 태그를 원격 저장소에 푸시하면 해당 워크플로가 실행된다. 이전 `v*` 태그는 새 배포를 시작하지 않는다.

| 태그 | 워크플로 | 배포 대상 | 배포 방식 |
| --- | --- | --- | --- |
| `client-vX.Y.Z` | [클라이언트](../../../.github/workflows/release-client.yml) | macOS arm64, Linux x64, Windows x64 | GitHub Release (`.zip`, `SHA256SUMS.txt`, `SHA256SUMS.txt.sig`) |
| `server-vX.Y.Z` | [서버](../../../.github/workflows/release-server.yml) | Linux amd64, Linux arm64 | GHCR 컨테이너 이미지 (`ghcr.io/<owner>/rorotify-server`) |

클라이언트는 [Cargo 패키지](../../../apps/client/Cargo.toml) 버전과 잠금 파일을 갱신한 뒤 태그를 생성한다. 태그와 패키지 버전이 다르면 빌드를 중단한다. 서버는 태그의 버전을 Go 링커로 주입해 `rorotify-server --version`으로 검증한 뒤 멀티 아키텍처 Docker 이미지를 빌드해 GHCR에 푸시한다. 두 제품 모두 `-beta.1`, `-rc.1` 같은 사전 릴리스 접미사를 지원한다.

## 빌드 격리

같은 태그의 빌드는 순서대로 실행한다. 외부 액션은 커밋 SHA로 고정하고, 저장소 내부 액션과 공통 배포 워크플로는 `$/` 경로로 같은 커밋에서 불러온다. 체크아웃 이후 Git 인증 정보를 보존하지 않고, 태그 빌드와 배포에서는 GitHub Actions 캐시를 사용하지 않는다. Windows에서는 Git Bash에서 `mise install --locked`를 실행한다.

## 클라이언트 배포

릴리스 작성 권한은 배포 작업에만 부여한다. 모든 대상의 [번들](bundles.ko-KR.md) 업로드가 성공하면 마지막 작업에서 [공통 배포 워크플로](../../../.github/workflows/release-publish.yml)를 호출한다. 이 워크플로는 같은 실행에서 해당 태그의 아티팩트를 내려받아 `SHA256SUMS.txt`를 생성하고, 저장소 Secret `ROROTIFY_UPDATE_SIGNING_KEY`와 [cmd/sign](../../../scripts/bundle/cmd/sign/main.go)으로 서명한 `SHA256SUMS.txt.sig`를 생성([update-public-key.txt](../../../apps/client/config/update-public-key.txt) 공개키 일치 검증 포함)한다. 이어서 GitHub CLI로 기존 태그에 릴리스를 생성하고 압축 파일, 체크섬, 서명을 첨부한다. 이미 릴리스가 있으면 같은 이름의 첨부 파일만 교체한다.

서명 키쌍은 로컬에서 `go -C scripts/bundle run ./cmd/sign --keygen`으로 생성한다. 출력된 base64 `private_key`는 GitHub 저장소 Secret `ROROTIFY_UPDATE_SIGNING_KEY`에 등록하고, base64 `public_key`는 [update-public-key.txt](../../../apps/client/config/update-public-key.txt)에 커밋한다.

[릴리스 노트](../../../scripts/bundle/cmd/notes/main.go)는 현재 커밋의 이력에 포함된 이전 공개 클라이언트 버전부터 `master`의 모든 비병합 커밋을 경로 필터 없이 수집해 분류한다. 정식 릴리스는 이전 정식 버전을 기준으로 하며, 이전 버전이 없으면 전체 이력에서 변경을 수집한다.

저장소의 `Latest`는 가장 높은 정식 클라이언트 버전에 지정한다. 사전 릴리스는 `Latest`를 변경하지 않는다.

## 서버 컨테이너 배포

서버 워크플로는 GitHub Release를 생성하지 않고 [Dockerfile](../../../apps/server/Dockerfile)로 `linux/amd64`, `linux/arm64` 멀티 아키텍처 이미지를 빌드해 GHCR(`ghcr.io/<owner>/rorotify-server`)에 배포한다. [태그 생성기](../../../scripts/bundle/cmd/docker-tags/main.go)는 정식 태그(`server-vX.Y.Z`)에 `X.Y.Z`, `vX.Y.Z`, `X.Y`, `latest`를 부여하고, 사전 릴리스 태그(`server-vX.Y.Z-rc.1`)에는 버전 태그(`X.Y.Z-rc.1`, `vX.Y.Z-rc.1`)만 부여해 `latest`를 덮어쓰지 않는다.

## 핫픽스 배포

이전 정식 버전에 긴급 수정이 필요할 때는 **Fix Forward + `cherry-pick`** 절차를 따른다.

1. 먼저 일반 PR과 동일하게 `master`에 수정 커밋을 fast-forward로 반영한다. 이렇게 하면 `master`에 수정이 누락되지 않는다.
2. 패치할 기존 태그에서 유지보수 브랜치를 생성하고 수정 커밋만 `cherry-pick`한다.

```sh
git switch -c release/client-v0.1 client-v0.1.0
git cherry-pick <수정 커밋 해시>
```

3. 클라이언트라면 [Cargo 패키지](../../../apps/client/Cargo.toml)와 `Cargo.lock`의 패치 버전을 올린 뒤 패치 태그(`client-v0.1.1` 또는 `server-v0.1.1`)를 푸시한다.
4. `release/*` 브랜치는 `master`로 다시 머지하지 않으며, 해당 마이너 버전 지원이 끝나면 브랜치를 삭제한다(태그는 유지).

## 워크플로 보안 검사

[zizmor](https://docs.zizmor.sh/)로 릴리스 워크플로와 공통 준비 액션을 검사한다. 이 명령은 로컬 파일을 대상으로 하며 GitHub에서 배포를 실행하지 않는다.

```sh
zizmor --offline --strict-collection --no-ignores --persona auditor .github/workflows/release-*.yml .github/actions/setup/action.yml
```
