English · [简体中文](docs/i18n/README.zh-CN.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [Español](docs/i18n/README.es.md) · [Português (Brasil)](docs/i18n/README.pt-BR.md) · [Français](docs/i18n/README.fr.md) · [Deutsch](docs/i18n/README.de.md) · [हिन्दी](docs/i18n/README.hi.md)

<img src="assets/brand/Stream/Windows/128x128@2x.png" alt="Stream logo" width="96">

# Stream

One desktop app for your streaming services and your Stremio add-ons, instead of a browser full of tabs. For Windows 11 and Macs with Apple silicon.

> **Status: not released.** We use it on our own computers, and there is no public download yet.

## What it does

- **Your services in one window.** Each opens on its own website, signed in with your own account. You go back to where you were.
- **A home screen for Stremio add-ons.** Browse, search, see what airs next, and carry on where you stopped. Videos play in [mpv](https://mpv.io), which comes with the app.
- **One thing plays at a time.** Opening another source stops the one you leave.

## What has been tried

| Service | Windows 11 | Mac (Apple silicon) |
|---|---|---|
| Prime Video | Plays | Plays |
| JioHotstar | Plays | Plays |
| Apple TV | Plays | Plays |
| YouTube | Plays | Plays |
| SoundCloud | Plays | Plays |
| YouTube Music | In the app, no result recorded | In the app, no result recorded |
| Netflix | Not tested: the page opens, but nobody has signed in or played anything | Not tested |
| Stremio add-ons | Play inside the window | Play in a separate player window |

"Plays" means that we opened it in the app and a video or track played. Seeking, full screen, picture quality and staying signed in after a restart are not recorded for every service yet. The result files are in [docs/compatibility](docs/compatibility/).

## Requirements

- Windows 11 on x64, or macOS 15 or later on Apple silicon.
- Your own account for each service that needs one.

## Working on the code

You need Node.js 20 or later, pnpm 12.29, the Rust toolchain named in [rust-toolchain.toml](rust-toolchain.toml), and `gate`, the build tool from [RustRight](https://github.com/bogusyogi/rustright).

```sh
pnpm install --frozen-lockfile --ignore-scripts
gate preflight . --workspace playright   # checks, without compiling
gate build . --workspace playright       # compile, lint and test
```

The package and crate names still say `playright`, the app's name until 25 December 2026. They stay, because saved data and sign-ins depend on that id.

| Folder | What is in it |
|---|---|
| `src/` | The React user interface |
| `src-tauri/` | The Tauri app: service views, player, updates |
| `crates/` | The engine and stream server, which run as separate programs, and the types they share |
| `docs/` | [Where things stand](docs/HANDOFF.md), [the design](docs/design/DESIGN.md), and [how the code is split](docs/IMPLEMENTATION-CONTRACT.md) |
| `plan/` | [The original plan](plan/README.md); the first draft is in [docs/archive](docs/archive/) |

Shared parts come from [RightKit](https://github.com/bogusyogi/rightkit). Report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## Licence

Stream's source code is licensed under the [Apache License 2.0](LICENSE); see [NOTICE](NOTICE). The Stream and Orthic Labs names and logos are not covered by that licence (section 6). The names and icons of the streaming services and of Stremio belong to their owners.

The app bundles mpv, with FFmpeg, as a separate program under the GPL, not under the Apache licence; see [the third-party notices](legal/THIRD_PARTY_NOTICES.md).

Made by [Orthic Labs](https://orthiclabs.com), a trading name of Rotten Hand LLC.
