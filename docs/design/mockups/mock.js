// Shared pieces for the static mockups: theme from ?theme=, icons, the top bar, the tray, posters.
if (new URLSearchParams(location.search).get("theme") === "light") document.documentElement.dataset.theme = "light";

const I = {
  chev: '<svg viewBox="0 0 16 16"><path d="M4 6l4 4 4-4"/></svg>',
  back: '<svg viewBox="0 0 16 16"><path d="M10 3L5 8l5 5"/></svg>',
  fwd: '<svg viewBox="0 0 16 16"><path d="M6 3l5 5-5 5"/></svg>',
  reload: '<svg viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.6M13 2.5v3h-3"/></svg>',
  search: '<svg viewBox="0 0 16 16"><circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5L14 14"/></svg>',
  gear: '<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="2.2"/><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M12.6 3.4l-1.4 1.4M4.8 11.2l-1.4 1.4"/></svg>',
  play: '<svg viewBox="0 0 16 16"><path d="M5 3.5v9l7.5-4.5z" fill="currentColor" stroke="none"/></svg>',
  pause: '<svg viewBox="0 0 16 16"><path d="M4.5 3h2.5v10H4.5zM9 3h2.5v10H9z"/></svg>',
  plus: '<svg viewBox="0 0 16 16"><path d="M8 3v10M3 8h10"/></svg>',
  check: '<svg viewBox="0 0 16 16"><path d="M3 8.5l3.2 3L13 4.5"/></svg>',
  out: '<svg viewBox="0 0 16 16"><path d="M9 3h4v4M13 3L7.5 8.5M11 9.5V13H3V5h3.5"/></svg>',
  home: '<svg viewBox="0 0 16 16"><path d="M2.5 7.5L8 3l5.5 4.5V13h-4V9.5h-3V13h-4z"/></svg>',
  x: '<svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg>',
  key: '<svg viewBox="0 0 16 16"><circle cx="5.5" cy="10.5" r="2.5"/><path d="M7.5 8.5L13 3M11 5l1.5 1.5"/></svg>',
  warn: '<svg viewBox="0 0 16 16"><path d="M8 2.5l6 10.5H2zM8 6.5v3M8 11.3v.2"/></svg>',
  rew: '<svg viewBox="0 0 16 16"><path d="M3 8a5 5 0 1 0 1.5-3.6M3 2.5v3h3"/></svg>',
  ffw: '<svg viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.6M13 2.5v3h-3"/></svg>',
  vol: '<svg viewBox="0 0 16 16"><path d="M2.5 6.2h2.3L8 3.5v9L4.8 9.8H2.5zM10.5 6a3 3 0 0 1 0 4M12.3 4.2a5.5 5.5 0 0 1 0 7.6"/></svg>',
  subs: '<svg viewBox="0 0 16 16"><rect x="2" y="3.5" width="12" height="9" rx="2"/><path d="M4.5 8h3M9 8h2.5M4.5 10.2h2M8 10.2h3.5"/></svg>',
  list: '<svg viewBox="0 0 16 16"><path d="M5.5 4h8M5.5 8h8M5.5 12h8M2.5 4h.2M2.5 8h.2M2.5 12h.2"/></svg>',
  full: '<svg viewBox="0 0 16 16"><path d="M3 6V3h3M13 6V3h-3M3 10v3h3M13 10v3h-3"/></svg>',
  stop: '<svg viewBox="0 0 16 16"><rect x="4" y="4" width="8" height="8" rx="1.5"/></svg>',
  min: '<svg viewBox="0 0 10 10"><path d="M0 5h10"/></svg>',
  max: '<svg viewBox="0 0 10 10"><rect x=".5" y=".5" width="9" height="9"/></svg>',
  close: '<svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10"/></svg>',
};
const caps = `<div class="caps"><button class="cap" aria-label="Minimise">${I.min}</button><button class="cap" aria-label="Maximise">${I.max}</button><button class="cap" aria-label="Close">${I.close}</button></div>`;

// The one bar. source: {mono, name, own}; start: extra HTML after the switcher; find: field label; findOn: typed text.
function bar(o) {
  const find = o.findOn
    ? `<div class="find on">${I.search}<span>${o.findOn}</span><i class="caret"></i><kbd>Esc</kbd></div>`
    : `<button class="find">${I.search}<span>${o.find}</span><kbd>/</kbd></button>`;
  return `<header class="bar">
    <div class="bar-start">
      <button class="src" aria-haspopup="true" aria-expanded="${o.open ? "true" : "false"}"><span class="mono ${o.own ? "own" : ""}">${o.mono}</span>${o.name}${I.chev}</button>
      ${o.start ? `<i class="sep"></i>${o.start}` : ""}
    </div>
    ${o.noFind ? "<div></div>" : find}
    <div class="bar-end">${o.end || ""}<button class="ib" aria-label="Settings">${I.gear}</button>${caps}</div>
  </header>`;
}
const stremioTabs = (cur) => `<nav class="tabs" aria-label="Stremio">${["Home", "Library", "Add-ons"].map((t) => `<button class="tab"${t === cur ? ' aria-current="page"' : ""}>${t}</button>`).join("")}</nav>`;
const svcNav = `<button class="ib" aria-label="Back">${I.back}</button><button class="ib" aria-label="Forward" disabled>${I.fwd}</button><button class="ib" aria-label="Reload">${I.reload}</button>`;
const nowPlaying = (t) => `<button class="np">${I.play}<span>${t}</span></button>`;

const SOURCES = [
  ["S", "Stremio", "Home, library, add-ons", "", true],
  ["N", "Netflix", "Open", "live"],
  ["P", "Prime Video", "Kept ready for 1:42", "warm"],
  ["J", "JioHotstar", "Closed", ""],
  ["A", "Apple TV", "Closed", ""],
  ["Y", "YouTube", "Closed", ""],
  ["SC", "SoundCloud", "Playing", "live"],
];
function tray(active) {
  const tiles = SOURCES.map(([m, n, s, d, own], i) => `<button class="tile ${n === active ? "on" : ""}"><span class="mono ${own ? "own" : ""}">${m}</span><kbd>Ctrl ${i + 1}</kbd><span><b>${n}</b><small>${d ? `<i class="dot ${d}"></i>` : ""}${n === active && !own ? "Showing now" : s}</small></span></button>`).join("");
  return `<section class="tray" aria-label="Switch source"><div class="tiles">${tiles}</div>
    <div class="tray-side"><h3>${active}</h3>
      <button class="act">${I.home}${active} home page</button>
      <button class="act">${I.out}Open in browser</button>
      <button class="act">${I.key}Sign out of ${active}</button>
      <button class="act bad">${I.x}Close ${active}<kbd>Ctrl W</kbd></button>
    </div></section>`;
}
const poster = (t, sub, h, cls = "") => `<button class="poster ${cls}"><span class="art" style="--h:${h}">${t}</span><b>${t}</b><small>${sub}</small></button>`;
const shelf = (items) => `<div class="shelf">${items.map((x) => poster(...x)).join("")}</div>`;
