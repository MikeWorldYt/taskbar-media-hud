// Única puerta de la UI hacia el backend. Mantener en sincronía con
// src/commands.rs, src/events.rs y spec/spec.md.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const call = (cmd) => invoke(cmd).catch((e) => console.error(cmd, e));

export const media = {
  togglePlayPause: () => call("toggle_play_pause"),
  next: () => call("next_track"),
  previous: () => call("previous_track"),
  cycleSource: () => call("cycle_source"),
  toggleShuffle: () => call("toggle_shuffle"),
  cycleRepeat: () => call("cycle_repeat"),
  /**
   * Trae al frente la app (o pestaña) donde suena la pista.
   * @param {string | null} source
   * @param {string} title
   * @returns {Promise<boolean>} `false` si no la encontró
   */
  focusSource: (source, title) =>
    invoke("focus_source", { source, title }).catch((e) => {
      console.error("focus_source", e);
      return false;
    }),
  /**
   * Aleatorio y repetir de la página de YouTube Music (los navegadores no los dan a GSMTC).
   * @returns {Promise<{ shuffle: boolean, repeat: "none" | "track" | "list" | null }>}
   */
  pageControls: () =>
    invoke("page_controls").catch((e) => {
      console.error("page_controls", e);
      return { shuffle: false, repeat: null };
    }),
  /** @param {"shuffle" | "repeat"} control  @returns {Promise<boolean>} */
  pressPageControl: (control) =>
    invoke("press_page_control", { control }).catch((e) => {
      console.error("press_page_control", e);
      return false;
    }),
  /** @param {number} positionMs */
  seek: (positionMs) =>
    invoke("seek", { positionMs }).catch((e) => console.error("seek", e)),

  /** @param {(state: import("./types.js").MediaState) => void} fn */
  onState: (fn) => listen("media-state", (e) => fn(e.payload)),
};

export const audio = {
  /** @param {(beat: import("./types.js").Beat) => void} fn */
  onBeat: (fn) => listen("beat", (e) => fn(e.payload)),
};

export const lyrics = {
  /**
   * Letra de la pista (LRCLIB). `null` si no hay.
   * @param {{ title: string, artist: string, album: string, durationMs: number }} query
   * @returns {Promise<import("./types.js").Lyrics | null>}
   */
  get: (query) => invoke("get_lyrics", { query }),
};

export const panel = {
  /** @param {(open: boolean) => void} fn */
  onToggle: (fn) => listen("panel", (e) => fn(e.payload)),
};

export const settings = {
  /** @returns {Promise<import("./types.js").Settings>} */
  get: () => invoke("get_settings"),
  /**
   * Aplica y guarda. Los campos que faltan toman su valor por defecto:
   * `set({})` restablece todo.
   * @param {Partial<import("./types.js").Settings>} value
   */
  set: (value) =>
    invoke("set_settings", { settings: value }).catch((e) => console.error("set_settings", e)),
  /** @param {(s: import("./types.js").Settings) => void} fn */
  onChange: (fn) => listen("settings-changed", (e) => fn(e.payload)),
};
