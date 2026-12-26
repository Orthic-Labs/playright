[English](../../README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Français](README.fr.md) · Deutsch · [हिन्दी](README.hi.md)

> Diese Seite ist eine Übersetzung. Weicht sie vom [englischen README](../../README.md) ab, gilt die englische Fassung.

<img src="../../assets/brand/Stream/Windows/128x128@2x.png" alt="Stream-Logo" width="96">

# Stream

Eine Desktop-App für deine Streamingdienste und deine Stremio-Add-ons, statt eines Browsers voller Tabs. Für Windows 11 und Macs mit Apple-Chip.

> **Status: nicht veröffentlicht.** Wir nutzen die App auf unseren eigenen Computern, und es gibt noch keinen öffentlichen Download.

## Was die App kann

- **Deine Dienste in einem Fenster.** Jeder öffnet sich auf seiner eigenen Website, angemeldet mit deinem eigenen Konto. Du kehrst dorthin zurück, wo du warst.
- **Ein Startbildschirm für Stremio-Add-ons.** Stöbern, suchen, sehen, was als Nächstes ausgestrahlt wird, und dort weiterschauen, wo du aufgehört hast. Videos laufen in [mpv](https://mpv.io), das mit der App geliefert wird.
- **Es läuft immer nur eine Quelle.** Öffnest du eine andere, stoppt die, die du verlässt.

## Was ausprobiert wurde

| Dienst | Windows 11 | Mac (Apple-Chip) |
|---|---|---|
| Prime Video | Läuft | Läuft |
| JioHotstar | Läuft | Läuft |
| Apple TV | Läuft | Läuft |
| YouTube | Läuft | Läuft |
| SoundCloud | Läuft | Läuft |
| YouTube Music | In der App, kein Ergebnis festgehalten | In der App, kein Ergebnis festgehalten |
| Netflix | Nicht getestet: Die Seite öffnet sich, aber niemand hat sich angemeldet oder etwas abgespielt | Nicht getestet |
| Stremio-Add-ons | Laufen im Fenster | Laufen in einem separaten Player-Fenster |

„Läuft“ bedeutet, dass wir den Dienst in der App geöffnet haben und ein Video oder Titel abgespielt wurde. Spulen, Vollbild, Bildqualität und ob die Anmeldung nach einem Neustart erhalten bleibt, sind noch nicht für jeden Dienst festgehalten. Die Ergebnisdateien liegen in [docs/compatibility](../../docs/compatibility/).

## Voraussetzungen

- Windows 11 auf x64 oder macOS 15 oder neuer auf einem Mac mit Apple-Chip.
- Ein eigenes Konto für jeden Dienst, der eines verlangt.

## Am Code arbeiten

Du brauchst Node.js 20 oder neuer, pnpm 12.29, die in [rust-toolchain.toml](../../rust-toolchain.toml) angegebene Rust-Toolchain und `gate`, das Build-Werkzeug aus [RustRight](https://github.com/bogusyogi/rustright).

```sh
pnpm install --frozen-lockfile --ignore-scripts
gate preflight . --workspace playright   # checks, without compiling
gate build . --workspace playright       # compile, lint and test
```

Die Paket- und Crate-Namen lauten noch `playright`, so hieß die App bis zum 25. Dezember 2026. Sie bleiben so, weil gespeicherte Daten und Anmeldungen von dieser ID abhängen.

| Ordner | Inhalt |
|---|---|
| `src/` | Die React-Benutzeroberfläche |
| `src-tauri/` | Die Tauri-App: Ansichten der Dienste, Player, Updates |
| `crates/` | Die Engine und der Stream-Server, die als eigene Programme laufen, und die Typen, die sie gemeinsam nutzen |
| `docs/` | [Der aktuelle Stand](../../docs/HANDOFF.md), [das Design](../../docs/design/DESIGN.md) und [wie der Code aufgeteilt ist](../../docs/IMPLEMENTATION-CONTRACT.md) |
| `plan/` | [Der ursprüngliche Plan](../../plan/README.md); der erste Entwurf liegt in [docs/archive](../../docs/archive/) |

Gemeinsam genutzte Teile kommen aus [RightKit](https://github.com/bogusyogi/rightkit). Melde Sicherheitslücken vertraulich; siehe [SECURITY.md](../../SECURITY.md).

## Lizenz

Der Quellcode von Stream steht unter der [Apache License 2.0](../../LICENSE); siehe [NOTICE](../../NOTICE). Die Namen und Logos von Stream und Orthic Labs fallen nicht unter diese Lizenz (Abschnitt 6). Die Namen und Symbole der Streamingdienste und von Stremio gehören ihren jeweiligen Inhabern.

Die App liefert mpv mit FFmpeg als eigenständiges Programm unter der GPL mit, nicht unter der Apache-Lizenz; siehe [die Hinweise zu Drittanbietern](../../legal/THIRD_PARTY_NOTICES.md).

Entwickelt von [Orthic Labs](https://orthiclabs.com), einem Handelsnamen der Rotten Hand LLC.
