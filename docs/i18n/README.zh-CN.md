[English](../../README.md) · 简体中文 · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [हिन्दी](README.hi.md)

> 本页是译文。如与[英文版 README](../../README.md) 不一致，以英文版为准。

<img src="../../assets/brand/Stream/Windows/128x128@2x.png" alt="Stream 标志" width="96">

# Stream

一款桌面应用，汇集你的流媒体服务和 Stremio 插件，不必再在浏览器里开满标签页。适用于 Windows 11 和搭载 Apple 芯片的 Mac。

> **状态：未发布。** 我们在自己的电脑上使用它，目前还没有公开下载。

## 功能

- **所有服务集中在一个窗口。** 每个服务都打开它自己的网站，用你自己的账号登录。切换回来时，会回到你离开的地方。
- **Stremio 插件的主屏幕。** 浏览、搜索、查看接下来播出的内容，并从上次停下的地方继续观看。视频由随应用附带的 [mpv](https://mpv.io) 播放。
- **同一时间只播放一个内容。** 打开另一个来源时，你离开的那个会停止播放。

## 试用情况

| 服务 | Windows 11 | Mac（Apple 芯片） |
|---|---|---|
| Prime Video | 可播放 | 可播放 |
| JioHotstar | 可播放 | 可播放 |
| Apple TV | 可播放 | 可播放 |
| YouTube | 可播放 | 可播放 |
| SoundCloud | 可播放 | 可播放 |
| YouTube Music | 应用中已有，没有记录结果 | 应用中已有，没有记录结果 |
| Netflix | 未测试：页面能打开，但没有人登录过，也没有播放过任何内容 | 未测试 |
| Stremio 插件 | 在窗口内播放 | 在单独的播放器窗口中播放 |

“可播放”是指我们在应用中打开了该服务，并成功播放了一个视频或一首曲目。拖动进度、全屏、画质以及重启后保持登录状态，目前并非每个服务都有记录。结果文件位于 [docs/compatibility](../../docs/compatibility/)。

## 系统要求

- x64 平台上的 Windows 11，或 Apple 芯片 Mac 上的 macOS 15 或更高版本。
- 对于需要账号的服务，你要有自己的账号。

## 参与开发

你需要 Node.js 20 或更高版本、pnpm 12.29、[rust-toolchain.toml](../../rust-toolchain.toml) 中指定的 Rust 工具链，以及来自 [RustRight](https://github.com/bogusyogi/rustright) 的构建工具 `gate`。

```sh
pnpm install --frozen-lockfile --ignore-scripts
gate preflight . --workspace playright   # checks, without compiling
gate build . --workspace playright       # compile, lint and test
```

软件包和 crate 的名称仍为 `playright`，这是应用在 2026 年 12 月 25 日之前的名称。它们会保留下来，因为已保存的数据和登录状态依赖这个标识符。

| 文件夹 | 内容 |
|---|---|
| `src/` | React 用户界面 |
| `src-tauri/` | Tauri 应用：服务视图、播放器、更新 |
| `crates/` | 作为独立程序运行的引擎和流服务器，以及它们共用的类型 |
| `docs/` | [当前进展](../../docs/HANDOFF.md)、[设计](../../docs/design/DESIGN.md)和[代码如何拆分](../../docs/IMPLEMENTATION-CONTRACT.md) |
| `plan/` | [最初的计划](../../plan/README.md)；初稿在 [docs/archive](../../docs/archive/) |

共享部分来自 [RightKit](https://github.com/bogusyogi/rightkit)。请以非公开方式报告漏洞；见 [SECURITY.md](../../SECURITY.md)。

## 许可证

Stream 的源代码采用 [Apache License 2.0](../../LICENSE) 许可；见 [NOTICE](../../NOTICE)。Stream 和 Orthic Labs 的名称和标志不在该许可证的授权范围内（第 6 条）。各流媒体服务以及 Stremio 的名称和图标归其各自所有者所有。

应用附带 mpv（含 FFmpeg），它是一个独立程序，采用 GPL 许可，而不是 Apache 许可证；见[第三方声明](../../legal/THIRD_PARTY_NOTICES.md)。

由 [Orthic Labs](https://orthiclabs.com) 开发，该名称是 Rotten Hand LLC 对外经营使用的商号。
