# 로컬 빌드와 번들

[🇺🇸 English](bundles.md) / [🇰🇷 한국어](bundles.ko-KR.md)

## 클라이언트

현재 운영체제에서 개발용 앱을 생성하거나 배포용 앱을 빌드하고 압축한다.

```sh
mise run apps:client:bundle
mise exec -- go -C scripts/bundle run . --product client --profile release --archive
```

[macOS 번들](../../../scripts/bundle/internal/client/bundle_darwin.go)에는 앱과 아이콘을 포함한다. 앱의 표시 버전과 빌드 버전에는 Cargo 버전의 숫자 부분을 적용한다. Linux는 실행 파일, 데스크톱 항목과 아이콘을, Windows는 실행 파일을 패키징한다. 모든 클라이언트 번들에 IBM Plex 글꼴 라이선스(`IBM-Plex-LICENSE.txt`)를 동봉한다.

모든 플랫폼의 배포 아카이브는 단일 `.zip`으로 압축하며 추가 상위 폴더 없이 루트에 실행 파일(`rorotify.app`, `rorotify`, `rorotify.exe`)과 `IBM-Plex-LICENSE.txt`를 바로 배치한다. 압축을 한 번만 풀면 바로 사용할 수 있다.

## 서버

서버는 [Dockerfile](../../../apps/server/Dockerfile)을 통해 멀티 스테이지 정적 바이너리 컨테이너 이미지로 패키징한다.

```sh
docker build -t rorotify-server apps/server
```

현재 운영체제에서 서버를 직접 빌드하려면 `mise run apps:server:build`를 사용한다.

## 결과 확인

클라이언트 번들은 `target/` 아래 빌드 프로필 디렉터리에 생성한다. 배포를 재현하려면 번들 명령에 `--version`으로 [제품 태그](publishing.ko-KR.md) 전체를 전달한다. 파일 이름은 `rorotify-<태그>-<운영체제>-<아키텍처>.zip`이다. 태그를 생략하면 이름에 제품명만 적용한다.
