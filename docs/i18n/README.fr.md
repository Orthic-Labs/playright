[English](../../README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · Français · [Deutsch](README.de.md) · [हिन्दी](README.hi.md)

> Cette page est une traduction. En cas de différence avec le [README en anglais](../../README.md), c’est la version anglaise qui est à jour.

<img src="../../assets/brand/Stream/Windows/128x128@2x.png" alt="Logo de Stream" width="96">

# Stream

Une seule application de bureau pour vos services de streaming et vos add-ons Stremio, au lieu d’un navigateur rempli d’onglets. Pour Windows 11 et les Mac avec puce Apple.

> **Statut : non publié.** Nous l’utilisons sur nos propres ordinateurs, et il n’y a pas encore de téléchargement public.

## Ce que fait l’application

- **Vos services dans une seule fenêtre.** Chacun s’ouvre sur son propre site web, connecté avec votre propre compte. Vous revenez là où vous en étiez.
- **Un écran d’accueil pour les add-ons Stremio.** Parcourez, recherchez, voyez ce qui sera diffusé prochainement et reprenez là où la lecture s’était arrêtée. Les vidéos sont lues dans [mpv](https://mpv.io), fourni avec l’application.
- **Une seule lecture à la fois.** Ouvrir une autre source arrête celle que vous quittez.

## Ce qui a été essayé

| Service | Windows 11 | Mac (puce Apple) |
|---|---|---|
| Prime Video | Lecture réussie | Lecture réussie |
| JioHotstar | Lecture réussie | Lecture réussie |
| Apple TV | Lecture réussie | Lecture réussie |
| YouTube | Lecture réussie | Lecture réussie |
| SoundCloud | Lecture réussie | Lecture réussie |
| YouTube Music | Dans l’application, aucun résultat consigné | Dans l’application, aucun résultat consigné |
| Netflix | Non testé : la page s’ouvre, mais personne ne s’est connecté ni n’a lancé la moindre lecture | Non testé |
| Add-ons Stremio | Lecture réussie dans la fenêtre | Lecture réussie dans une fenêtre de lecteur séparée |

« Lecture réussie » signifie que nous avons ouvert le service dans l’application et qu’une vidéo ou un morceau a été lu. L’avance et le retour dans la lecture, le plein écran, la qualité d’image et le maintien de la connexion après un redémarrage ne sont pas encore consignés pour tous les services. Les fichiers de résultats se trouvent dans [docs/compatibility](../../docs/compatibility/).

## Configuration requise

- Windows 11 en x64, ou macOS 15 ou version ultérieure sur puce Apple.
- Votre propre compte pour chaque service qui en exige un.

## Travailler sur le code

Il vous faut Node.js 20 ou version ultérieure, pnpm 12.29, la chaîne d’outils Rust indiquée dans [rust-toolchain.toml](../../rust-toolchain.toml) et `gate`, l’outil de build de [RustRight](https://github.com/bogusyogi/rustright).

```sh
pnpm install --frozen-lockfile --ignore-scripts
gate preflight . --workspace playright   # checks, without compiling
gate build . --workspace playright       # compile, lint and test
```

Les noms des paquets et des crates indiquent encore `playright`, le nom de l’application jusqu’au 25 décembre 2026. Ils restent ainsi, car les données enregistrées et les connexions aux comptes dépendent de cet identifiant.

| Dossier | Contenu |
|---|---|
| `src/` | L’interface utilisateur React |
| `src-tauri/` | L’application Tauri : vues des services, lecteur, mises à jour |
| `crates/` | Le moteur et le serveur de flux, qui s’exécutent comme des programmes distincts, et les types qu’ils partagent |
| `docs/` | [L’état d’avancement](../../docs/HANDOFF.md), [la conception](../../docs/design/DESIGN.md) et [le découpage du code](../../docs/IMPLEMENTATION-CONTRACT.md) |
| `plan/` | [Le plan d’origine](../../plan/README.md) ; la première ébauche se trouve dans [docs/archive](../../docs/archive/) |

Les parties partagées proviennent de [RightKit](https://github.com/bogusyogi/rightkit). Signalez les vulnérabilités en privé ; voir [SECURITY.md](../../SECURITY.md).

## Licence

Le code source de Stream est distribué sous licence [Apache License 2.0](../../LICENSE) ; voir [NOTICE](../../NOTICE). Les noms et logos de Stream et d’Orthic Labs ne sont pas couverts par cette licence (section 6). Les noms et icônes des services de streaming et de Stremio appartiennent à leurs propriétaires.

L’application inclut mpv, avec FFmpeg, en tant que programme distinct sous licence GPL, et non sous la licence Apache ; voir [les mentions relatives aux composants tiers](../../legal/THIRD_PARTY_NOTICES.md).

Créé par [Orthic Labs](https://orthiclabs.com), nom commercial de Rotten Hand LLC.
