[English](../../README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · Português (Brasil) · [Français](README.fr.md) · [Deutsch](README.de.md) · [हिन्दी](README.hi.md)

> Esta página é uma tradução. Se houver diferença em relação ao [README em inglês](../../README.md), vale a versão em inglês.

<img src="../../assets/brand/Stream/Windows/128x128@2x.png" alt="Logotipo do Stream" width="96">

# Stream

Um único app para desktop com os seus serviços de streaming e os seus add-ons do Stremio, em vez de um navegador cheio de abas. Para Windows 11 e Macs com Apple silicon.

> **Status: não lançado.** Nós o usamos nos nossos próprios computadores, e ainda não há download público.

## O que ele faz

- **Seus serviços em uma só janela.** Cada um abre no próprio site, conectado com a sua conta. Você volta para onde estava.
- **Uma tela inicial para os add-ons do Stremio.** Explore, pesquise, veja o que vai ao ar em seguida e continue de onde parou. Os vídeos são reproduzidos no [mpv](https://mpv.io), que vem com o app.
- **Só uma reprodução por vez.** Abrir outra fonte interrompe a que você está deixando.

## O que já foi testado

| Serviço | Windows 11 | Mac (Apple silicon) |
|---|---|---|
| Prime Video | Reproduz conteúdo | Reproduz conteúdo |
| JioHotstar | Reproduz conteúdo | Reproduz conteúdo |
| Apple TV | Reproduz conteúdo | Reproduz conteúdo |
| YouTube | Reproduz conteúdo | Reproduz conteúdo |
| SoundCloud | Reproduz conteúdo | Reproduz conteúdo |
| YouTube Music | Está no app; nenhum resultado registrado | Está no app; nenhum resultado registrado |
| Netflix | Não testado: a página abre, mas ninguém fez login nem reproduziu nada | Não testado |
| Add-ons do Stremio | Reproduzem conteúdo dentro da janela | Reproduzem conteúdo em uma janela de player separada |

"Reproduz conteúdo" significa que abrimos o serviço no app e um vídeo ou uma faixa tocou. Avançar e retroceder, tela cheia, qualidade de imagem e continuar conectado após reiniciar ainda não estão registrados para todos os serviços. Os arquivos de resultados estão em [docs/compatibility](../../docs/compatibility/).

## Requisitos

- Windows 11 em x64, ou macOS 15 ou posterior em Apple silicon.
- Sua própria conta em cada serviço que exija uma.

## Como trabalhar no código

Você precisa do Node.js 20 ou posterior, do pnpm 12.29, do toolchain do Rust indicado em [rust-toolchain.toml](../../rust-toolchain.toml) e do `gate`, a ferramenta de build do [RustRight](https://github.com/bogusyogi/rustright).

```sh
pnpm install --frozen-lockfile --ignore-scripts
gate preflight . --workspace playright   # checks, without compiling
gate build . --workspace playright       # compile, lint and test
```

Os nomes dos pacotes e crates ainda trazem `playright`, o nome do app até 25 de dezembro de 2026. Eles continuam assim porque os dados salvos e os logins dependem desse identificador.

| Pasta | O que contém |
|---|---|
| `src/` | A interface do usuário em React |
| `src-tauri/` | O app Tauri: views dos serviços, player, atualizações |
| `crates/` | O motor e o servidor de streaming, que rodam como programas separados, e os tipos que eles compartilham |
| `docs/` | [A situação atual](../../docs/HANDOFF.md), [o design](../../docs/design/DESIGN.md) e [como o código está dividido](../../docs/IMPLEMENTATION-CONTRACT.md) |
| `plan/` | [O plano original](../../plan/README.md); o primeiro rascunho está em [docs/archive](../../docs/archive/) |

As partes compartilhadas vêm do [RightKit](https://github.com/bogusyogi/rightkit). Relate vulnerabilidades de forma privada; veja [SECURITY.md](../../SECURITY.md).

## Licença

O código-fonte do Stream é licenciado sob a [Apache License 2.0](../../LICENSE); veja [NOTICE](../../NOTICE). Os nomes e logotipos do Stream e da Orthic Labs não são cobertos por essa licença (seção 6). Os nomes e ícones dos serviços de streaming e do Stremio pertencem aos respectivos donos.

O app inclui o mpv, com o FFmpeg, como um programa separado sob a GPL, e não sob a licença Apache; veja [os avisos de terceiros](../../legal/THIRD_PARTY_NOTICES.md).

Feito pela [Orthic Labs](https://orthiclabs.com), nome fantasia da Rotten Hand LLC.
