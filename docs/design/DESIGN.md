# PlayRight UI design

Design for the redesign Adrian asked for on 2026-12-04. Nothing here is built yet. Mode: deliverable (a finished design and static mockups, no app code).

Read against commit `dde63ca`; Blueprint generation `xxh128:3b19fc911ff33aee1e2ec459cea39432` (fresh, worktree dirty only with these design files and another chat's `package.json` edits).

## The request

> "what's this stupid design? i don't want a sidebar or it should be collapsed with just icons or whatever. the different services should be accessible via a switcher thats a dropdown or such not always in the sidebar. the main body should resemble the service 100%, except stremio which we can customize."

> "draw up a cool design, something modern and minimalist but very very functional. the stremio version should be amazing and the shell should be as minimal as the rk package allows."

## The design in short

- **No sidebar.** The whole shell is one 40 px bar: source switcher, navigation, search, caption buttons.
- **The switcher is a tray.** Clicking the source name drops a 136 px tray of seven tiles (Stremio and the six services). The tray is a row of the layout, so a service page is resized under it and stays visible.
- **A service fills the body.** Its web view covers everything under the bar, edge to edge, with no margin and no rounded corner.
- **Stremio opens on what you were watching.** Home starts with a resume deck; Enter resumes the first item. Detail puts the streams in their own column. The player keeps its controls outside the picture.

Mockups (open the files; add `?theme=light` for the light theme):

| File | Shows |
|---|---|
| [`mockups/00-shell-candidates.html`](mockups/00-shell-candidates.html) | The three shells that were compared, and the scoring |
| [`mockups/01-shell-service.html`](mockups/01-shell-service.html) | Shell with a service open |
| [`mockups/02-switcher-open.html`](mockups/02-switcher-open.html) | The switcher tray open over a service |
| [`mockups/03-stremio-home.html`](mockups/03-stremio-home.html) | Stremio Home |
| [`mockups/04-detail-streams.html`](mockups/04-detail-streams.html) | Detail with streams |
| [`mockups/05-player.html`](mockups/05-player.html) | Player with the audio and subtitles panel open |
| [`mockups/06-search.html`](mockups/06-search.html) | Search |

The mockups use invented titles and coloured placeholders for artwork. A service page is drawn as a hatched rectangle with its size, because the real page belongs to the service. Service tiles show the `short` letters from `services.json`; using the services' real logos is a trademark decision for Adrian and is not assumed here.

## Two facts that shape everything

1. **HTML cannot be drawn over a service page.** Each service is a native child web view placed over the content rectangle (`kit/content-views`). Any menu, tooltip, dialog or palette that the main web view opens over that rectangle is hidden behind it. Today the app hides the service while a modal is open (`set_overlay`).
2. **HTML cannot be drawn over the video on Windows.** mpv renders into a child window (`video_surface.rs`, `--wid`), which sits above the web view. On macOS mpv plays in its own window.

So the design never floats anything over those two rectangles. Controls live in the bar, in rows that push the rectangle, or in panels beside it. This is also why the switcher is a tray and not a floating menu.

## How the direction was chosen

Task truth: PlayRight helps one person get back to what they were watching, or open a streaming service, in one step; the interface must make it obvious which source is on screen and what Enter will play.

Parameter vector (the chosen design):

| Axis | Value |
|---|---|
| Layout | One top bar, no sidebar, full-bleed plane |
| Chrome complexity | 0.15 (one bar, one tray) |
| Density | Medium; 13 px text, 28 px controls, 148 px posters |
| Typography | The system UI face everywhere (Segoe UI Variable, SF); artwork and title logos carry the character |
| Base environment | Dark by default: evening viewing, low room light, artwork supplies the colour. Light is fully supported |
| Accent | Brand blue from `assets/brand/brand.json`; used only for the primary action, selection and focus |
| Motion | Subtle: 120 ms fades; native rectangles change in one step, never animated |
| Accessibility | Visible focus ring, 4.5:1 text, state never shown by colour alone, reduced motion respected |

Three shells were drawn and scored (`00-shell-candidates.html`):

| Test from the brief | A · Bar and tray | B · Icon rail | C · Palette only |
|---|---|---|---|
| No sidebar, or icons only | No sidebar | Icons only | No sidebar |
| Services in a switcher, not always visible | Yes | No, all seven always visible | Yes |
| Service body is 100% the service | Full width | Loses 52 px of width | Full width |
| Service stays visible while switching | Yes, it is resized | Yes | No, a modal hides it |
| You can see where you are | Named in the bar | Highlighted icon | Window title only |
| Works with RightKit as shipped | Yes (`planeBar`) | Yes (`sidebarRail`) | Yes, with the hide |

A wins every row. B stays available as a fallback: `AppShell` already has `sidebarRail` and `RailButton`.

Critique pass on the rendered mockups (1280 × 800 dark and light, and the 900 × 560 minimum window), with what was fixed:

- Search results rendered at uneven widths, the same fault as the current Home. Fixed: every poster takes its grid column's width at a fixed 2:3 ratio.
- At 900 px the search field ran under the tabs and the now-playing pill. Fixed: the bar's columns size to content, the pill drops to its icon, tray tiles drop their key hints.
- The Detail backdrop's fade sat above the title and episodes. Fixed with explicit stacking.
- "Playing in the background" clipped in a tray tile. Shortened to "Playing".
- Still open: the search field is not exactly centred when the two ends of the bar differ in width. Accepted; centring it would cost width at the minimum window.

## The shell

### The bar (40 px)

Left to right on Windows; on macOS the traffic lights come first and there are no caption buttons.

| Part | In Stremio | In a service |
|---|---|---|
| Source switcher | `S Stremio ⌄` | `N Netflix ⌄` |
| Navigation | Home · Library · Add-ons | Back · Forward · Reload |
| Search field | "Search films and series" | "Search Netflix" |
| Now-playing pill | Shown while something plays elsewhere | Same |
| Settings | Gear | Gear |
| Caption buttons | Windows only | Windows only |

- The empty parts of the bar drag the window.
- The now-playing pill appears when the player or a background service is playing and you are looking at something else. Click returns to it.
- Service home page, open in browser, sign out and close are in the tray, because a menu cannot open over the page.
- In a service, Enter in the search field runs that service's own search (`search_service`). Shift+Enter searches everywhere and lands on the Stremio Search page.

### The tray (the switcher)

- Opens from the source name or `Ctrl/⌘ J`. Closes on Escape, on a second click, or when a tile is chosen.
- Seven equal tiles in registry order: Stremio, then each service with `kind` other than `test`. Each tile shows the name and one line of state in words, with a dot as a second cue:

| Hub state | Tile text | Dot |
|---|---|---|
| active | Showing now | Green, plus the accent outline |
| warm | Kept ready for 1:42 (counts down) | Amber |
| background | Playing | Green |
| absent | Closed | None |
| external backend | Opens in your browser | None, with the ↗ icon |

- The right side lists actions for the current source: home page, open in browser, sign out (`reset_service_profile`, with a confirmation), close.
- `Ctrl/⌘ 1` to `7` switch directly without opening the tray.
- When the tray opens over a service, the content rectangle becomes 136 px shorter in one step. The page reflows the way it does on a window resize.
- At window widths under 1040 px the tiles drop their key hints and truncate the state line.

### The command palette

`Ctrl/⌘ K` opens RightKit's palette for commands: go to a page, switch source, change theme, open settings, player controls. It is a modal, so a visible service is hidden while it is open; the placeholder behind it says "Netflix is still open behind this." That hide is the one place the service leaves the screen, which is why the tray, not the palette, is the main switcher.

## A service view

- The page fills the plane: `x 0, y 40, width = window, height = window − 40`. No padding, radius or border.
- Behind the web view (visible while it loads, or when it fails) the plane shows the service name and a state line:

| State | What the plane shows |
|---|---|
| Opening | "Opening Netflix…" and a slim progress line under the bar |
| Navigation blocked or load failed | The error in plain words, with Reload and Open in browser |
| Region or entitlement refusal | The service's own page shows it; PlayRight adds nothing |
| Hidden behind the palette or a dialog | "Netflix is still open behind this." |

- Full screen inside a service (the page's own player) uses `set_immersive`: the bar hides and the rectangle is the whole window. Escape or moving the pointer to the top edge brings the bar back.

## Stremio

### Home

1. **Resume deck.** Up to five items from `progress.list`, newest first. The first is large and holds focus when Home opens: title, episode, time left, a Resume button, a progress line. Enter plays it with the last stream used; if that stream is gone, it opens Detail. With no progress yet, the deck is replaced by the first catalogue row.
2. **Opened in your services.** A single line of compact cards from `history.list`, each with the service letters, the page title and when. The heading says these are pages you opened, not watch history.
3. **Watchlist**, when it has items.
4. **Catalogue rows**, one per add-on catalogue from `catalogs.home`. Every poster is 148 px wide at 2:3; the row scrolls sideways; "See all" opens the full catalogue as a grid (`catalogs.page`, paged by `skip`). The add-on name sits beside the row title in muted text.

Posters show the title under the art, never in a tooltip. `Poster` sets a `title` attribute today, which gives a native tooltip like the stray one on the current Home; it goes.

### Detail

Two columns under a backdrop that fades into the plane colour, so the text stays readable in both themes.

- **Left:** back link, title (the logo image when the metadata has one), facts line (years, runtime, IMDb rating, genres), description, then the primary button and the watchlist toggle. The primary button reads "Resume S2 E4", "Play" or "Play S1 E1" and plays the best stream: the last one used for this title, else the first direct stream, else the first peer-to-peer stream.
- **Episodes** (series only): a season control, then rows with number, thumbnail, title, runtime and date, and a progress line on a part-watched episode. Choosing an episode loads its streams.
- **Right, 400 px: Streams.** Grouped by add-on. Each row has a kind label in words (Direct, P2P, Browser, No), the stream name, and one line of detail. A control filters All, Direct or Peer-to-peer. The focused row shows an Enter hint. Streams arrive per add-on, so the list fills as answers come in.

At widths under 1000 px the streams column drops below the episodes.

### Player

The picture is a native surface. The controls sit in a black dock under it, and panels open beside it, so nothing has to be drawn over the video.

- **Bar:** turns black. It holds the switcher and a back link to the title.
- **Dock (68 px):** the seek line on top (played, buffered, a knob, hover time), then play or pause, back 10 s, forward 30 s, time, title and episode, the P2P badge, volume, audio and subtitles, episodes, full screen, stop.
- **Side panel (300 px):** audio tracks, subtitle tracks and speed as one list of radio items; or the episode list for a series. Opening it narrows the picture; it never covers it.
- **Idle:** after 3 seconds of playback without pointer or key input, the bar, dock and panel hide and the picture takes the whole window. Any input brings them back. Paused playback never hides them.
- **Full screen:** the same layout through `set_immersive`.
- **macOS:** mpv has its own window, so the picture area shows the title's backdrop and "Playing in the player window", and the dock works as a remote.

The dock is black so it reads as part of the picture's letterbox. A true overlay over the video needs a transparent web view composited above mpv; see the gaps.

### Search

- The bar's field is the search input. `/` focuses it. Typing two characters opens the Search page; results update 300 ms after the last key.
- Top row: the result count, a type control (All, Films, Series), and "Search 'tide' in" with a chip per service that has a search URL.
- **Best match:** the first result as a wide card with its description, Play or Resume, Details, and "Also on Netflix" chips from TMDB providers.
- **Grid:** equal 2:3 posters with title, type and year. Provider chips under a poster open that service's own search for the title. A provider with no matching service shows as a muted "Other service" chip.
- Footer: where-to-watch data comes from TMDB and is a guide, not proof.

### Library and Add-ons

- **Library:** tabs for Continue watching, Watchlist and Stremio library, as poster grids, plus an "Open a file" button (`player_open_file`). Signed out of Stremio, the third tab holds a sign-in prompt that opens Settings.
- **Add-ons:** a list with logo, name, version, what it provides (catalogues, streams, types) and an Official badge. "Add an add-on" takes an `https://` manifest URL. Remove asks for confirmation. An add-on that failed to load on Home shows its error here with Retry.
- **Settings** stays a page: the app's own sections above RightKit's `SettingsPanel`.

## States

| Where | Loading | Empty | Error |
|---|---|---|---|
| Startup | Splash, then the bar with skeleton rows | n/a | "PlayRight could not start", the message, and Quit |
| Home rows | Skeleton posters per row, after 150 ms | No add-on has catalogues: "Add an add-on to fill this page", with a button to Add-ons | The row keeps its title and shows the add-on's error with Retry; other rows are unaffected |
| Resume deck | Skeleton | Replaced by the first catalogue row | Omitted |
| Detail | Skeleton title and facts | n/a | The message, with Retry and Back |
| Streams | "Still asking 2 add-ons" with skeleton rows | "No add-on has a stream for this. Stream add-ons are installed under Add-ons", with a button | One warning row per add-on that failed, with Retry |
| Search | Skeleton grid | "Nothing matched 'xyz'", with the service chips to try | The message with Retry |
| Player | Spinner text in the dock: "Loading…", then "Buffering 12%" | "Nothing is playing" with Back | The player's error in the dock, with Retry and Stop |
| Service | See the service table above | n/a | See above |

Three states have their own design:

- **mpv not found (`MPV_MISSING`).** A notice in the streams column, not a page error: "PlayRight needs mpv to play this." On macOS it gives `brew install mpv` with a Copy button and the alternative of putting mpv.app in Applications. On Windows it says the bundled player is missing and offers Open in browser for direct streams. Both have "Check again".
- **Peer-to-peer consent.** A dialog, shown the first time a torrent stream is played: "This stream comes from a torrent. Playing it downloads from other people and uploads to them at the same time, and they can see your IP address. What you stream is your responsibility under the law where you live." Buttons: "Allow and play", "Not now". Peer-to-peer rows carry the P2P label before and after consent, and the player shows the P2P badge.
- **Unsupported stream.** The row is disabled, labelled "No", and its second line gives the reason from the add-on.

## Keyboard and media keys

| Keys | Action |
|---|---|
| `Ctrl/⌘ K` | Command palette |
| `Ctrl/⌘ J` | Open or close the tray |
| `Ctrl/⌘ 1`–`7` | Switch to Stremio or a service |
| `Ctrl/⌘ W` | Close the current service |
| `/` | Focus search |
| `Alt ←` / `Alt →` (`⌘ [` / `⌘ ]`) | Back and forward: service history in a service, page history in Stremio |
| `Ctrl/⌘ R` | Reload the service |
| `Ctrl/⌘ ,` | Settings |
| Arrow keys | Move between posters, rows, episodes and streams |
| `Enter` | Open the focused poster; play the focused stream; resume from the deck |
| `Escape` | Close the tray, palette, panel or dialog; leave full screen; else go back |
| `?` | Shortcut list (RightKit) |

Player, when the player page has focus:

| Keys | Action |
|---|---|
| `Space` or `K` | Play or pause |
| `←` / `→` | Back 10 s, forward 10 s; with Shift, 60 s |
| `↑` / `↓` | Volume |
| `M` | Mute |
| `F` | Full screen |
| `C` | Audio and subtitles panel |
| `E` | Episodes panel |
| `N` | Next episode |
| `<` / `>` | Slower, faster |

Media keys and the OS Now Playing tile already reach the native player through `media_session.rs`: play, pause, toggle, seek, set position and stop. Next and Previous are not handled today; the design maps them to next and previous episode. A service playing in its own page handles media keys itself; when both exist, the native player wins while it is playing.

Two limits to state plainly: while keyboard focus is inside a service page, or inside the mpv window, the main web view does not receive key presses, so none of the shortcuts above fire. See the gaps.

## Light and dark

The theme follows the OS by default and can be set in Settings or the palette (RightKit's theme store, key `playright.theme`). Both themes use RightKit's shell tokens; the app sets only the brand colour.

| Role | Dark | Light |
|---|---|---|
| Bar and tray (`--rk-chrome`) | `#0f0f10` | `#eee9df` |
| Plane (`--rk-plane`) | `#17171a` | `#fffcf5` |
| Raised panel (`--rk-elevated`) | `#1f1f23` | `#ffffff` |
| Text (`--rk-ink`) | `#f2f0ec` | `#231f1a` |
| Primary button fill | `#3A63D6` (brand-action), white text | Same |
| Selection and focus | `#4F7CFF` (brand) outline, 18% wash | `#3A63D6` outline, `#EAF0FF` wash |
| Accent text | `#B9CCFF` (brand-border) | `#25408F` (brand-ink) |
| Player stage | `#000` in both themes | `#000` |

Colour rules: the accent marks the one primary action, the current selection and focus, and nothing else. Stream kind, service state and errors always have a word or an icon beside the colour. Artwork is the only other colour on screen. White text on the brand colour `#4F7CFF` is 3.6:1, so filled buttons use `#3A63D6` (5.3:1).

## RightKit components

| Part | RightKit piece |
|---|---|
| Frame, bar, plane | `AppShell` from `@rightkit/react-shell/react` with `sidebar={false}`, `sidebarToggle={false}`, `titlebarStart` (switcher and navigation), `title` with `titleFill` (search field), `titlebarEnd` (pill and settings); `--rk-titlebar-height: 40px` |
| Tray | `AppShell` `planeBar` (a row at the top of the plane that already exists as a slot) |
| Caption buttons, drag regions | `Titlebar` via `AppShell`, `bridge` from `@rightkit/tauri-shell` |
| Palette and shortcut list | `ShellProvider`'s `CommandPalette` and `ShortcutHelp`; app commands through `AppShell` `commands`; chords through `useShortcuts` |
| Buttons, inputs, controls | `Button`, `IconButton`, `Input`, `SegmentedControl`, `Slider`, `Badge`, `Pill` |
| Posters and thumbnails | `MediaTile` (`aspect="2 / 3"` and `"16 / 9"`), `ProgressBar` |
| Loading, empty, error | `Skeleton`, `SkeletonRows`, `EmptyState`, `Notice` |
| Dialogs | `ActionDialog` (consent), `ConfirmDialog` (remove add-on, sign out), `PromptDialog` (add-on URL) |
| Toasts | `ToastViewport` through the provider |
| Player panel lists | `Listbox`, `ListboxGroup`, `ListboxOption` rendered inline in the panel |
| Roving focus in rows and grids | `@rightkit/platform-ui` list and focus helpers |
| Theme and brand | `@rightkit/theme` (`rightkit-theme generate`, `applyBrand`), `applyStoredThemeSync` |
| Settings | `@rightkit/settings-ui` `SettingsPanel`, `standardSections` |
| First run | `@rightkit/onboarding` (unchanged) |

The app keeps only its own screens, copy, icons for the transport controls, and `styles.css` for layout.

### Gaps in RightKit this design runs into

None of these block the design; each has a stated way to ship without it. RightKit is not changed here.

| # | Gap | Package | Without it |
|---|---|---|---|
| 1 | No single signal for "an overlay is open" (palette, dialog, menu, tooltip). The app needs it to hide a service view. | `@rightkit/react-shell` | The app watches `useShell().palette.open` and wraps each dialog itself |
| 2 | No still image of a hidden service view to show behind an overlay, and no compositing of HTML above a native view (plan gap G3). | `rightkit-content-views` (`kit/content-views` here) | The plane shows the "still open behind this" line |
| 3 | Shortcuts do not reach the app while focus is in a child web view or the mpv window. | `@rightkit/tauri-shell` / `rightkit-content-views` | Shortcuts work once focus is on the bar; the bar's controls are all clickable |
| 4 | `MediaPlayer` in `@rightkit/media-ui` drives an HTML media element. There is no transport bar that takes position, duration and tracks from an outside player. | `@rightkit/media-ui` | The dock is built in the app from `Slider`, `IconButton` and `Listbox`; `media-ui` is not a dependency yet |
| 5 | No horizontal shelf (a scrolling row with paging and arrow-key focus). | `@rightkit/react-shell` | Built in the app on platform-ui's list helpers |
| 6 | `MediaTile` has no progress slot. | `@rightkit/react-shell` | A `ProgressBar` placed under the tile |
| 7 | A true overlay on the video needs a transparent web view above the mpv window, and pointer events from that window. | `rightkit-mpv`, `rightkit-content-views` | The docked layout in this design |

## Implementation changes, file by file

No app code was written. In the order to do them:

| File | Change |
|---|---|
| `src/App.tsx` | Drop `groups`-driven sidebar: pass `sidebar={false}` and `sidebarToggle={false}`. Build the bar from `titlebarStart`, `title` + `titleFill`, `titlebarEnd`. Hold `trayOpen` and render the tray through `planeBar`. Register palette commands and the shortcuts in the table above. Call `services.setOverlay` when the palette or a dialog opens. Add a route history for Stremio back and forward. Lift the search query into the bar field. |
| `src/components/SourceSwitcher.tsx` (new) | The switcher button and the tray: tiles from `list_services` and `service-states`, the warm countdown, the action list. |
| `src/components/SearchField.tsx` (new) | The bar's field: scope label, `/` focus, Enter and Shift+Enter behaviour. |
| `src/components/ui.tsx` | Replace `Button`, `Notice`, `Modal` with the RightKit ones. `Poster` becomes `MediaTile` at a fixed ratio with no `title` attribute. `Row` becomes the shelf with arrow-key focus and "See all". Keep `useRectReporter`. |
| `src/views/Home.tsx` | Resume deck, "Opened in your services" line, shelves, per-row skeleton and error. |
| `src/views/Detail.tsx` | Two-column layout, primary play button with the best-stream rule, streams grouped by add-on with the filter, `MPV_MISSING` notice, consent as `ActionDialog`. |
| `src/views/Player.tsx` | Dock and side panel, idle hide, the player shortcuts, the macOS remote state. Report the picture rectangle as it changes. |
| `src/views/Search.tsx` | Take the query from the bar; best-match card; grid; type control; states. |
| `src/views/Library.tsx`, `src/views/Addons.tsx` | Tabs and grids; add-on list with confirm and prompt dialogs. |
| `src/views/ServiceView.tsx` | Full-bleed plane, the state lines, the progress line. |
| `src/styles.css` | Remove the `pr-btn`, `pr-notice`, `pr-modal` rules; add layout for the bar, tray, deck, shelf, detail, dock. Set `--rk-titlebar-height: 40px` and map `--rk-brand` and `--rk-brand-dark` to the brand colours (the shell currently shows RightKit's default purple). |
| `src/lib/api.ts` | Add what the new screens read: last-used stream per title, next episode, `set_immersive`. |
| `src-tauri/src/player.rs`, `kit/mpv` | Start embedded mpv without its own on-screen controls (`--osc=no`), since the dock replaces them. Report pointer activity over the video (mpv's `mouse-pos` property) as an event so the dock can reappear. Handle Next and Previous. |
| `src-tauri/src/media_session.rs` | Map the Next and Previous media keys. |
| `crates/engine` | Store the last stream used per title; return the next episode for a video. |
| `src-tauri/resources/services.json` | No change. |

## Not verified

- The mockups were rendered headless in Chrome at 1280 × 800 (dark and light) and 900 × 560, and checked by eye. They were not run inside the app, and no app build was made.
- Whether mpv reports `mouse-pos` when embedded with `--wid`, and whether clicks on the video reach the app, has not been tested. If not, the dock stays visible while the pointer is inside the window.
- Resizing a service web view when the tray opens should be as cheap as a window resize; it has not been measured on WebView2 or WKWebView.
- The handoff notes that no service page, mpv window or Windows embedding has yet been seen working. This design assumes they do.
