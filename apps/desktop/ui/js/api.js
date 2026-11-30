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

  /** @param {(state: import("./types.js").MediaState) => void} fn */
  onState: (fn) => listen("media-state", (e) => fn(e.payload)),
};
