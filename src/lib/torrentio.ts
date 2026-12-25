// Torrentio keeps its settings in its own address: https://host/<key=value|key=value>/manifest.json. This reads and writes
// that address, so PlayRight can show the settings on its own screen. The values are Torrentio's (v0.0.15).
export const TORRENTIO_ID = "com.stremio.torrentio.addon";
export const TORRENTIO_HOST = "torrentio.strem.fun";

export type Option = { value: string; label: string };

export interface TorrentioSettings {
  /** Every provider ticked is Torrentio's own default, and takes in the ones it adds later. */
  providers: string[];
  sort: string;
  languages: string[];
  excluded: string[];
  limit: string;
  minSeeders: string;
  maxSize: string;
  debrid: string;
  debridKey: string;
  debridOptions: string[];
}

export const PROVIDERS: Option[] = [
  { value: "yts", label: "YTS" },
  { value: "eztv", label: "EZTV" },
  { value: "rarbg", label: "RARBG" },
  { value: "1337x", label: "1337x" },
  { value: "ext", label: "EXT" },
  { value: "thepiratebay", label: "ThePirateBay" },
  { value: "kickasstorrents", label: "KickassTorrents" },
  { value: "torrentgalaxy", label: "TorrentGalaxy" },
  { value: "uindex", label: "UIndex" },
  { value: "knaben", label: "Knaben" },
  { value: "magnetdl", label: "MagnetDL" },
  { value: "horriblesubs", label: "HorribleSubs" },
  { value: "nyaasi", label: "NyaaSi" },
  { value: "animetosho", label: "AnimeTosho" },
  { value: "tokyotosho", label: "TokyoTosho" },
  { value: "anidex", label: "AniDex" },
  { value: "nekobt", label: "nekoBT" },
  { value: "rutor", label: "Rutor" },
  { value: "rutracker", label: "Rutracker" },
  { value: "comando", label: "Comando" },
  { value: "bludv", label: "BluDV" },
  { value: "micoleaodublado", label: "MicoLeaoDublado" },
  { value: "torrent9", label: "Torrent9" },
  { value: "ilcorsaronero", label: "ilCorSaRoNeRo" },
  { value: "mejortorrent", label: "MejorTorrent" },
  { value: "wolfmax4k", label: "Wolfmax4k" },
  { value: "cinecalidad", label: "Cinecalidad" },
  { value: "besttorrents", label: "BestTorrents" },
];

export const SORTS: Option[] = [
  { value: "quality", label: "By quality then seeders" },
  { value: "qualitysize", label: "By quality then size" },
  { value: "seeders", label: "By seeders" },
  { value: "size", label: "By size" },
];

export const LANGUAGES: Option[] = [
  { value: "japanese", label: "Japanese" },
  { value: "russian", label: "Russian" },
  { value: "italian", label: "Italian" },
  { value: "portuguese", label: "Portuguese" },
  { value: "spanish", label: "Spanish" },
  { value: "latino", label: "Latino" },
  { value: "korean", label: "Korean" },
  { value: "chinese", label: "Chinese" },
  { value: "taiwanese", label: "Taiwanese" },
  { value: "french", label: "French" },
  { value: "german", label: "German" },
  { value: "dutch", label: "Dutch" },
  { value: "hindi", label: "Hindi" },
  { value: "telugu", label: "Telugu" },
  { value: "tamil", label: "Tamil" },
  { value: "polish", label: "Polish" },
  { value: "lithuanian", label: "Lithuanian" },
  { value: "latvian", label: "Latvian" },
  { value: "estonian", label: "Estonian" },
  { value: "czech", label: "Czech" },
  { value: "slovakian", label: "Slovakian" },
  { value: "slovenian", label: "Slovenian" },
  { value: "hungarian", label: "Hungarian" },
  { value: "romanian", label: "Romanian" },
  { value: "bulgarian", label: "Bulgarian" },
  { value: "serbian", label: "Serbian" },
  { value: "croatian", label: "Croatian" },
  { value: "ukrainian", label: "Ukrainian" },
  { value: "greek", label: "Greek" },
  { value: "danish", label: "Danish" },
  { value: "finnish", label: "Finnish" },
  { value: "swedish", label: "Swedish" },
  { value: "norwegian", label: "Norwegian" },
  { value: "turkish", label: "Turkish" },
  { value: "arabic", label: "Arabic" },
  { value: "persian", label: "Persian" },
  { value: "hebrew", label: "Hebrew" },
  { value: "vietnamese", label: "Vietnamese" },
  { value: "indonesian", label: "Indonesian" },
  { value: "malay", label: "Malay" },
  { value: "thai", label: "Thai" },
];

export const QUALITIES: Option[] = [
  { value: "4k", label: "4K" },
  { value: "1080p", label: "1080p" },
  { value: "720p", label: "720p" },
  { value: "480p", label: "480p" },
  { value: "brremux", label: "BluRay REMUX" },
  { value: "hdrall", label: "HDR/HDR10+/Dolby Vision" },
  { value: "dolbyvision", label: "Dolby Vision" },
  { value: "dolbyvisionwithhdr", label: "Dolby Vision + HDR" },
  { value: "threed", label: "3D" },
  { value: "nonthreed", label: "Everything that is not 3D" },
  { value: "other", label: "Other (DVDRip, HDRip, BDRip)" },
  { value: "scr", label: "Screener" },
  { value: "cam", label: "Cam" },
  { value: "unknown", label: "Unknown" },
];

/** Paid download services. `keyPage` is where the person finds the key. */
export const DEBRIDS: (Option & { keyPage?: string })[] = [
  { value: "realdebrid", label: "RealDebrid", keyPage: "https://real-debrid.com/apitoken" },
  { value: "premiumize", label: "Premiumize", keyPage: "https://www.premiumize.me/account" },
  { value: "alldebrid", label: "AllDebrid", keyPage: "https://alldebrid.com/apikeys" },
  { value: "debridlink", label: "DebridLink", keyPage: "https://debrid-link.fr/webapp/apikey" },
  { value: "easydebrid", label: "EasyDebrid" },
  { value: "offcloud", label: "Offcloud", keyPage: "https://offcloud.com/#/account" },
  { value: "torbox", label: "TorBox", keyPage: "https://torbox.app/settings" },
  { value: "putio", label: "Put.io" },
  { value: "highway", label: "HighWay", keyPage: "https://cloud.high-way.me/#sessions" },
];

export const DEBRID_OPTIONS: Option[] = [
  { value: "nodownloadlinks", label: "Don't show download to debrid links" },
  { value: "nocatalog", label: "Don't show debrid catalog" },
];

export const isTorrentio = (address: string) => {
  try {
    return new URL(address).hostname === TORRENTIO_HOST;
  } catch {
    return false;
  }
};

export function readSettings(address: string): TorrentioSettings {
  const settings: TorrentioSettings = {
    providers: PROVIDERS.map((p) => p.value),
    sort: "quality",
    languages: [],
    excluded: [],
    limit: "",
    minSeeders: "",
    maxSize: "",
    debrid: "",
    debridKey: "",
    debridOptions: [],
  };
  const part = new URL(address).pathname.split("/")[1] ?? "";
  if (!part.includes("=")) return settings;
  for (const pair of decodeURIComponent(part).split("|")) {
    const at = pair.indexOf("=");
    const [key, value] = [pair.slice(0, at), pair.slice(at + 1)];
    if (key === "providers") settings.providers = value.split(",");
    else if (key === "sort") settings.sort = value;
    else if (key === "language") settings.languages = value.split(",");
    else if (key === "qualityfilter") settings.excluded = value.split(",");
    else if (key === "limit") settings.limit = value;
    else if (key === "minseeders") settings.minSeeders = value;
    else if (key === "sizefilter") settings.maxSize = value;
    else if (key === "debridoptions") settings.debridOptions = value.split(",");
    else if (DEBRIDS.some((d) => d.value === key)) [settings.debrid, settings.debridKey] = [key, value];
  }
  return settings;
}

/** What is wrong with the settings, in words; nothing when they can be saved. */
export function problemWith(s: TorrentioSettings): string {
  if (QUALITIES.every((q) => s.excluded.includes(q.value))) return "Choose at least one quality.";
  if (s.providers.length === 0) return "Choose at least one source.";
  if (s.limit && !/^[1-9]\d{0,2}$/.test(s.limit)) return "Results is a number from 1 to 999.";
  if (s.minSeeders && !/^[1-9]\d{0,3}$/.test(s.minSeeders)) return "Minimum seeders is a number from 1 to 9999.";
  if (s.maxSize && !/^\d+(\.\d+)?(MB|GB)(,\d+(\.\d+)?(MB|GB))?$/i.test(s.maxSize)) return "Largest file looks like 5GB, or 10GB,2GB for films and episodes.";
  if (s.debrid && !s.debridKey.trim()) return "Enter the key of your download service, or choose None.";
  if (/[|/\s]/.test(s.debridKey.trim())) return "That key has a character no key has.";
  return "";
}

export function writeAddress(s: TorrentioSettings): string {
  const all = PROVIDERS.every((p) => s.providers.includes(p.value));
  const pairs: [string, string][] = [
    ["providers", all ? "" : s.providers.join(",")],
    ["sort", s.sort === "quality" ? "" : s.sort],
    ["language", s.languages.join(",")],
    ["qualityfilter", s.excluded.join(",")],
    ["limit", s.limit],
    ["minseeders", s.debrid ? "" : s.minSeeders],
    ["sizefilter", s.maxSize.toUpperCase()],
    ["debridoptions", s.debrid ? s.debridOptions.join(",") : ""],
    [s.debrid, s.debridKey.trim()],
  ];
  const part = pairs
    .filter(([key, value]) => key && value)
    .map(([key, value]) => `${key}=${encodeURIComponent(value)}`)
    .join("|");
  return `https://${TORRENTIO_HOST}/${part ? `${part}/` : ""}manifest.json`;
}
