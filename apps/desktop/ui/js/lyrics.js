// Página de la letra: la busca al mostrarse y resalta la línea que suena.
import { lyrics } from "./api.js";

/** Adelanto con el que se enciende cada línea, en ms. */
const LEAD_MS = 150;

/**
 * @param {HTMLElement} root  elemento `.lyrics`
 * @param {{ position: () => number, isAnimating: () => boolean }} opts
 */
export function mountLyrics(root, { position, isAnimating }) {
  const box = root.querySelector("#lyrics-lines");
  const empty = root.querySelector("#lyrics-empty");

  /** @type {Map<string, import("./types.js").Lyrics | null>} */
  const cache = new Map();
  /** @type {import("./types.js").MediaState | null} */
  let track = null;
  let key = "";
  let shownKey = null; // pista cuya letra está pintada
  let visible = false;
  /** @type {{ timeMs: number }[]} */
  let times = [];
  /** @type {HTMLElement[]} */
  let rows = [];
  let active = -1;
  let raf = 0;

  function message(text) {
    box.replaceChildren();
    box.style.transform = "";
    root.classList.remove("synced", "plain");
    empty.textContent = text;
    empty.hidden = false;
    times = [];
    rows = [];
    active = -1;
  }

  /** @param {import("./types.js").Lyrics | null} l */
  function paint(l) {
    shownKey = key;
    if (!l || (!l.synced && !l.plain)) {
      message(l?.instrumental ? "Instrumental" : "No lyrics");
      return;
    }
    empty.hidden = true;
    const lines = l.synced ?? l.plain.split(/\r?\n/).map((text) => ({ timeMs: 0, text }));
    rows = lines.map(({ text }) => {
      const p = document.createElement("p");
      p.textContent = text || "♪";
      return p;
    });
    box.replaceChildren(...rows);
    box.scrollTop = 0;
    times = l.synced ?? [];
    active = -1;
    root.classList.toggle("synced", Boolean(l.synced));
    root.classList.toggle("plain", !l.synced);
    box.style.transform = "";
    if (l.synced) center(rows[0]);
    wake();
  }

  function load() {
    if (!track || !key || shownKey === key) return;
    if (cache.has(key)) return paint(cache.get(key));
    const k = key;
    const query = {
      title: track.title,
      artist: track.artist,
      album: track.album,
      durationMs: track.durationMs,
    };
    message("Searching lyrics…");
    shownKey = k;
    lyrics.get(query).then(
      (l) => {
        cache.set(k, l);
        if (k === key) paint(l);
      },
      (e) => {
        console.error("get_lyrics", e);
        if (k === key) message("No lyrics");
        shownKey = null; // se reintenta la próxima vez que se muestre
      },
    );
  }

  function tick() {
    if (!times.length) return;
    const pos = position() + LEAD_MS;
    let i = active;
    if (i < 0 || times[i].timeMs > pos) i = -1;
    while (i + 1 < times.length && times[i + 1].timeMs <= pos) i++;
    if (i === active) return;
    rows[active]?.classList.remove("on");
    active = i;
    const row = rows[Math.max(0, i)];
    if (i >= 0) row.classList.add("on");
    center(row);
  }

  /** @param {HTMLElement} row */
  function center(row) {
    const y = root.clientHeight / 2 - (row.offsetTop + row.offsetHeight / 2);
    box.style.transform = `translateY(${Math.round(y)}px)`;
  }

  function loop() {
    tick();
    raf = visible && isAnimating() && times.length ? requestAnimationFrame(loop) : 0;
  }

  function wake() {
    if (!raf) loop();
  }

  return {
    /** @param {import("./types.js").MediaState} s */
    update(s) {
      track = s;
      const next = s.source && s.title ? `${s.title}\u0000${s.artist}` : "";
      if (next !== key) {
        key = next;
        shownKey = null;
        if (!key) message("No lyrics");
        else if (visible) load();
      }
      wake();
    },
    /** @param {boolean} on */
    setVisible(on) {
      visible = on;
      if (on) {
        if (!key) message("No lyrics");
        load();
        wake();
      }
    },
    wake,
    /** Si la letra (sin tiempos) puede subir más con la rueda. */
    canScrollUp: () => root.classList.contains("plain") && box.scrollTop > 0,
    /** Si la letra (sin tiempos) puede bajar más con la rueda. */
    canScrollDown: () =>
      root.classList.contains("plain") && box.scrollTop + box.clientHeight < box.scrollHeight - 1,
  };
}
