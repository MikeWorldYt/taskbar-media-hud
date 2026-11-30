// AppUserModelId -> nombre legible. Agregar aquí las apps nuevas que aparezcan.
const SOURCES = [
  [/spotify/i, "Spotify"],
  [/chrome/i, "Chrome"],
  [/msedge/i, "Edge"],
  [/firefox|308046B0AF4A39CB/i, "Firefox"],
  [/opera/i, "Opera"],
  [/brave/i, "Brave"],
  [/zune|music/i, "Media Player"],
  [/vlc/i, "VLC"],
];

/** @param {string | null} id */
export function sourceName(id) {
  if (!id) return "";
  const hit = SOURCES.find(([re]) => re.test(id));
  return hit ? hit[1] : id.replace(/\.exe$/i, "");
}
