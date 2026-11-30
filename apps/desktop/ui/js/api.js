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
  /** @param {number} positionMs */
  seek: (positionMs) =>
    invoke("seek", { positionMs }).catch((e) => console.error("seek", e)),

  /** @param {(state: import("./types.js").MediaState) => void} fn */
  onState: (fn) => listen("media-state", (e) => fn(e.payload)),
};

export const audio = {
  /** @param {(strength: number) => void} fn  fuerza del golpe, 0–1 */
  onBeat: (fn) => listen("beat", (e) => fn(e.payload)),
};

export const panel = {
  /** @param {(open: boolean) => void} fn */
  onToggle: (fn) => listen("panel", (e) => fn(e.payload)),
};
