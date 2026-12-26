[English](../../README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · 한국어 · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [हिन्दी](README.hi.md)

> 이 페이지는 번역본입니다. [영어 README](../../README.md)와 내용이 다르면 영어판이 최신입니다.

<img src="../../assets/brand/Stream/Windows/128x128@2x.png" alt="Stream 로고" width="96">

# Stream

탭으로 가득 찬 브라우저 대신, 스트리밍 서비스와 Stremio 애드온을 하나로 모은 데스크톱 앱입니다. Windows 11과 Apple Silicon Mac을 지원합니다.

> **상태: 출시되지 않음.** 저희 컴퓨터에서는 사용하고 있지만, 공개 다운로드는 아직 없습니다.

## 하는 일

- **사용하는 서비스를 하나의 창에서.** 각 서비스는 자체 웹사이트로 열리고, 사용자 본인의 계정으로 로그인합니다. 다시 돌아가면 보던 곳이 그대로 있습니다.
- **Stremio 애드온을 위한 홈 화면.** 둘러보고, 검색하고, 다음 방영작을 확인하고, 멈춘 곳부터 이어서 볼 수 있습니다. 동영상은 앱에 포함된 [mpv](https://mpv.io)로 재생됩니다.
- **한 번에 하나만 재생.** 다른 소스를 열면 이전 소스의 재생이 멈춥니다.

## 지금까지 시험해 본 것

| 서비스 | Windows 11 | Mac(Apple Silicon) |
|---|---|---|
| Prime Video | 재생됨 | 재생됨 |
| JioHotstar | 재생됨 | 재생됨 |
| Apple TV | 재생됨 | 재생됨 |
| YouTube | 재생됨 | 재생됨 |
| SoundCloud | 재생됨 | 재생됨 |
| YouTube Music | 앱에 있음, 기록된 결과 없음 | 앱에 있음, 기록된 결과 없음 |
| Netflix | 테스트하지 않음: 페이지는 열리지만, 로그인하거나 무언가를 재생해 본 사람이 없음 | 테스트하지 않음 |
| Stremio 애드온 | 창 안에서 재생됨 | 별도의 플레이어 창에서 재생됨 |

"재생됨"은 앱에서 서비스를 열었고 동영상이나 음악이 재생되었다는 뜻입니다. 재생 위치 이동, 전체 화면, 화질, 재시작 후 로그인 유지 여부는 아직 모든 서비스에 대해 기록되어 있지는 않습니다. 결과 파일은 [docs/compatibility](../../docs/compatibility/)에 있습니다.

## 요구 사항

- x64용 Windows 11 또는 Apple Silicon Mac의 macOS 15 이상
- 계정이 필요한 서비스마다 본인의 계정

## 코드 작업하기

Node.js 20 이상, pnpm 12.29, [rust-toolchain.toml](../../rust-toolchain.toml)에 지정된 Rust 툴체인, 그리고 [RustRight](https://github.com/bogusyogi/rustright)의 빌드 도구인 `gate`가 필요합니다.

```sh
pnpm install --frozen-lockfile --ignore-scripts
gate preflight . --workspace playright   # checks, without compiling
gate build . --workspace playright       # compile, lint and test
```

패키지와 크레이트 이름은 여전히 2026년 12월 25일까지 쓰던 앱 이름인 `playright`로 되어 있습니다. 저장된 데이터와 로그인 정보가 이 ID에 의존하므로 이름을 그대로 유지합니다.

| 폴더 | 내용 |
|---|---|
| `src/` | React 사용자 인터페이스 |
| `src-tauri/` | Tauri 앱: 서비스 뷰, 플레이어, 업데이트 |
| `crates/` | 별도의 프로그램으로 실행되는 엔진과 스트림 서버, 그리고 둘이 공유하는 타입 |
| `docs/` | [현재 상황](../../docs/HANDOFF.md), [디자인](../../docs/design/DESIGN.md), [코드가 나뉘어 있는 방식](../../docs/IMPLEMENTATION-CONTRACT.md) |
| `plan/` | [원래 계획](../../plan/README.md), 초안은 [docs/archive](../../docs/archive/)에 있음 |

공유 구성 요소는 [RightKit](https://github.com/bogusyogi/rightkit)에서 가져옵니다. 취약점은 비공개로 제보해 주세요. [SECURITY.md](../../SECURITY.md)를 참고하세요.

## 라이선스

Stream의 소스 코드에는 [Apache License 2.0](../../LICENSE)이 적용됩니다. [NOTICE](../../NOTICE)를 참고하세요. Stream과 Orthic Labs의 이름과 로고는 이 라이선스의 적용 대상이 아닙니다(제6조). 스트리밍 서비스와 Stremio의 이름과 아이콘에 대한 권리는 각 소유자에게 있습니다.

앱에는 FFmpeg을 포함한 mpv가 별도의 프로그램으로 함께 들어 있으며, 여기에는 Apache 라이선스가 아니라 GPL이 적용됩니다. [서드파티 고지](../../legal/THIRD_PARTY_NOTICES.md)를 참고하세요.

Rotten Hand LLC가 사용하는 상호인 [Orthic Labs](https://orthiclabs.com)에서 만들었습니다.
