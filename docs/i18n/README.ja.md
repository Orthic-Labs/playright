[English](../../README.md) · [简体中文](README.zh-CN.md) · 日本語 · [한국어](README.ko.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [हिन्दी](README.hi.md)

> このページは翻訳です。[英語版の README](../../README.md) と内容が異なる場合は、英語版が最新です。

<img src="../../assets/brand/Stream/Windows/128x128@2x.png" alt="Stream のロゴ" width="96">

# Stream

ブラウザーをタブだらけにする代わりに、動画・音楽配信サービスと Stremio アドオンをひとつにまとめるデスクトップアプリです。Windows 11 と Apple シリコン搭載 Mac に対応しています。

> **ステータス: 未リリース。** 私たち自身のコンピューターでは使っていますが、一般向けのダウンロードはまだありません。

## できること

- **すべてのサービスをひとつのウィンドウに。** 各サービスはそれぞれ自身の Web サイトで開き、自分のアカウントでサインインして使います。戻ると、前にいた場所から再開できます。
- **Stremio アドオン用のホーム画面。** 作品を一覧から探す、検索する、次の放送予定を確認する、続きから再生する、といった操作ができます。動画は、アプリに付属する [mpv](https://mpv.io) で再生します。
- **同時に再生されるのはひとつだけ。** 別のソースを開くと、それまで再生していたソースは停止します。

## 動作を試したもの

| サービス | Windows 11 | Mac（Apple シリコン） |
|---|---|---|
| Prime Video | 再生可 | 再生可 |
| JioHotstar | 再生可 | 再生可 |
| Apple TV | 再生可 | 再生可 |
| YouTube | 再生可 | 再生可 |
| SoundCloud | 再生可 | 再生可 |
| YouTube Music | アプリに搭載、結果の記録なし | アプリに搭載、結果の記録なし |
| Netflix | 未テスト: ページは開くが、サインインや再生は誰も行っていない | 未テスト |
| Stremio アドオン | ウィンドウ内で再生 | 別のプレーヤーウィンドウで再生 |

「再生可」とは、アプリで開いて動画または曲が再生されたという意味です。シーク、全画面表示、画質、再起動後もサインインが維持されるかどうかは、まだ記録のないサービスがあります。結果のファイルは [docs/compatibility](../../docs/compatibility/) にあります。

## 動作要件

- x64 の Windows 11、または Apple シリコン搭載 Mac の macOS 15 以降。
- アカウントが必要なサービスでは、それぞれ自分のアカウント。

## 開発

必要なものは、Node.js 20 以降、pnpm 12.29、[rust-toolchain.toml](../../rust-toolchain.toml) で指定された Rust ツールチェーン、そして [RustRight](https://github.com/bogusyogi/rustright) のビルドツール `gate` です。

```sh
pnpm install --frozen-lockfile --ignore-scripts
gate preflight . --workspace playright   # checks, without compiling
gate build . --workspace playright       # compile, lint and test
```

パッケージ名とクレート名には、2026年12月25日までのアプリ名である `playright` が残っています。保存済みのデータとサインイン情報がこの ID に依存しているため、変更しません。

| フォルダー | 内容 |
|---|---|
| `src/` | React のユーザーインターフェース |
| `src-tauri/` | Tauri アプリ本体: サービスの表示、プレーヤー、アップデート |
| `crates/` | 独立したプログラムとして動くエンジンとストリームサーバー、および両者が共有する型 |
| `docs/` | [現在の状況](../../docs/HANDOFF.md)、[設計](../../docs/design/DESIGN.md)、[コードの分割方法](../../docs/IMPLEMENTATION-CONTRACT.md) |
| `plan/` | [当初の計画](../../plan/README.md)。最初の草案は [docs/archive](../../docs/archive/) に収録 |

共有部分は [RightKit](https://github.com/bogusyogi/rightkit) のものを使っています。脆弱性は非公開で報告してください。[SECURITY.md](../../SECURITY.md) を参照してください。

## ライセンス

Stream のソースコードは [Apache License 2.0](../../LICENSE) のもとで提供しています。[NOTICE](../../NOTICE) を参照してください。Stream と Orthic Labs の名称とロゴは、このライセンスの対象外です（第 6 条）。各配信サービスと Stremio の名称とアイコンは、それぞれの所有者に帰属します。

アプリには、FFmpeg を含む mpv を独立したプログラムとして同梱しています。これには Apache ライセンスではなく GPL が適用されます。[サードパーティに関する通知](../../legal/THIRD_PARTY_NOTICES.md)を参照してください。

開発元は [Orthic Labs](https://orthiclabs.com)（Rotten Hand LLC の屋号）です。
