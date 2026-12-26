[English](../../README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · Español · [Português (Brasil)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [हिन्दी](README.hi.md)

> Esta página es una traducción. Si difiere del [README en inglés](../../README.md), la versión vigente es la inglesa.

<img src="../../assets/brand/Stream/Windows/128x128@2x.png" alt="Logotipo de Stream" width="96">

# Stream

Una sola app de escritorio para tus servicios de streaming y tus complementos de Stremio, en lugar de un navegador lleno de pestañas. Para Windows 11 y Mac con Apple silicon.

> **Estado: no publicada.** La usamos en nuestros propios equipos y todavía no hay ninguna descarga pública.

## Qué hace

- **Tus servicios en una sola ventana.** Cada uno se abre en su propio sitio web, con la sesión iniciada en tu propia cuenta. Vuelves al punto donde estabas.
- **Una pantalla de inicio para los complementos de Stremio.** Explora, busca, mira qué se emite próximamente y continúa donde lo dejaste. Los videos se reproducen en [mpv](https://mpv.io), que viene con la app.
- **Solo se reproduce una cosa a la vez.** Al abrir otra fuente, se detiene la que dejas.

## Qué se ha probado

| Servicio | Windows 11 | Mac (Apple silicon) |
|---|---|---|
| Prime Video | Reproduce contenido | Reproduce contenido |
| JioHotstar | Reproduce contenido | Reproduce contenido |
| Apple TV | Reproduce contenido | Reproduce contenido |
| YouTube | Reproduce contenido | Reproduce contenido |
| SoundCloud | Reproduce contenido | Reproduce contenido |
| YouTube Music | En la app, sin ningún resultado registrado | En la app, sin ningún resultado registrado |
| Netflix | Sin probar: la página se abre, pero nadie ha iniciado sesión ni ha reproducido nada | Sin probar |
| Complementos de Stremio | Reproducen contenido dentro de la ventana | Reproducen contenido en una ventana de reproductor aparte |

«Reproduce contenido» significa que abrimos el servicio en la app y se reprodujo un video o una pista. El avance y retroceso, la pantalla completa, la calidad de imagen y que la sesión siga iniciada tras un reinicio aún no están registrados para todos los servicios. Los archivos de resultados están en [docs/compatibility](../../docs/compatibility/).

## Requisitos

- Windows 11 en x64, o macOS 15 o posterior en Apple silicon.
- Tu propia cuenta en cada servicio que la necesite.

## Trabajar en el código

Necesitas Node.js 20 o posterior, pnpm 12.29, el toolchain de Rust indicado en [rust-toolchain.toml](../../rust-toolchain.toml) y `gate`, la herramienta de compilación de [RustRight](https://github.com/bogusyogi/rustright).

```sh
pnpm install --frozen-lockfile --ignore-scripts
gate preflight . --workspace playright   # checks, without compiling
gate build . --workspace playright       # compile, lint and test
```

Los nombres de los paquetes y crates todavía dicen `playright`, el nombre de la app hasta el 25 de diciembre de 2026. Se mantienen porque los datos guardados y los inicios de sesión dependen de ese identificador.

| Carpeta | Qué contiene |
|---|---|
| `src/` | La interfaz de usuario en React |
| `src-tauri/` | La app de Tauri: vistas de los servicios, reproductor, actualizaciones |
| `crates/` | El motor y el servidor de streaming, que se ejecutan como programas separados, y los tipos que comparten |
| `docs/` | [En qué punto está el proyecto](../../docs/HANDOFF.md), [el diseño](../../docs/design/DESIGN.md) y [cómo se divide el código](../../docs/IMPLEMENTATION-CONTRACT.md) |
| `plan/` | [El plan original](../../plan/README.md); el primer borrador está en [docs/archive](../../docs/archive/) |

Las partes compartidas provienen de [RightKit](https://github.com/bogusyogi/rightkit). Informa de las vulnerabilidades en privado; consulta [SECURITY.md](../../SECURITY.md).

## Licencia

El código fuente de Stream se distribuye bajo la [Apache License 2.0](../../LICENSE); consulta [NOTICE](../../NOTICE). Los nombres y logotipos de Stream y Orthic Labs no están cubiertos por esa licencia (sección 6). Los nombres e iconos de los servicios de streaming y de Stremio pertenecen a sus propietarios.

La app incluye mpv, con FFmpeg, como programa separado bajo la GPL, no bajo la licencia Apache; consulta [los avisos de terceros](../../legal/THIRD_PARTY_NOTICES.md).

Hecho por [Orthic Labs](https://orthiclabs.com), nombre comercial de Rotten Hand LLC.
