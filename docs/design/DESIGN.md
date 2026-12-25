# Stream UI design

Source: Adrian's design canvas of 2026-12-25, four screens: Home, Discover, title page, player. It replaces the design of 2026-12-08; git history has that one and its mockups.

## Look

One dark theme. Tokens are the `--pr-*` variables at the top of `src/styles.css`, and the shell's `--rk-*` variables are set from them. Inter for the interface, Instrument Serif for titles; both are bundled, never fetched. Targets are 44 px. Movement stops when the system asks for reduced motion.

## Title bar

- One icon per source: the service's own site icon (`icon` in `services.json`), in its own shape. Letters in a tile stand in until an icon loads.
- The open source is a tab joined to the page below: its icon in colour and its name. The tab takes the page's colour: near-black for Stremio, dark for a service, white for YouTube and Apple TV when the system is in light mode.
- The others are grey icons. One under the pointer or the keyboard focus opens into the same tab, with colour and name, so a click changes only which one stays; leaving closes it. Every icon and name sits on the bar's centre line. No "playing" dot.
- Ctrl/⌘ 1–9 goes to a source. Dragging, or Alt and an arrow key, reorders them (`providers.order`).

## One thing plays at a time

Leaving a source stops it: service pages are paused, held paused, and kept loaded so that coming back is instant: the last three, for as long as Stream is open; the player stops and saves its place. Minimising the window stops nothing. The system's media keys act on whatever is showing.

## Screens

| Screen | Rules |
|---|---|
| Home | The newest saved place, then next episodes, then moods that filter what is loaded, then shelves. With no history it opens on a popular title. |
| Discover | Type, order, genre. An order comes from the add-on's own list when it has one; otherwise what has loaded is sorted and the summary says so. The order is remembered per type, and Back keeps the place. |
| Calendar | Followed series' episodes: the past week and what is scheduled. |
| Title page | Opens on the due episode. One play button; quality tiles only for qualities that have a source. "How was this picked?" explains the choice and lists every source. |
| Player | Title above the picture, controls under it, panels beside it; all hide after 3 s. |

## Choosing a source

`src/lib/quality.ts` ranks, `src/lib/playback.ts` plays. All stream add-ons are asked at once; the same torrent from two add-ons is one source. Cinema recordings and torrents nobody shares go last. When a source fails, or is silent for 25 s (60 s for a torrent), the next one takes over at the same second, at most four times.

## Keys in the player

Space or K play and pause · ← −10 s · → +30 s · ↑ ↓ volume · M mute · F full screen · Esc leave full screen · N next episode · S skip intro. A click on the picture pauses; a double click is full screen.

## Where the app differs from the canvas

| Canvas | App | Why |
|---|---|---|
| Player controls over the picture | Beside it | Nothing can be drawn over the native video surface (issue 26). |
| IMDb review cards, number of ratings | The score and a button to IMDb's reviews in the browser | No source supplies them, and IMDb is not scraped. |
| "Not in English" mood | Left out | No add-on says a title's language. |
| Top rated needs a minimum of ratings | The add-on's own top list | The number of ratings is not supplied. |
| "Opens in Prime Video" on cards | On the title page, with a TMDB key; without one, a search in each service | Only TMDB knows where a title plays. |
| Three sources raced at the start | One starts, the others stand by | A torrent race uploads from three swarms at once. |
| Audio and subtitle language per series | Chosen in the player | Not built. |
| Skip intro always | When the file marks its intro as a chapter | Nothing else says where an intro is. |
