// Línea de reproducción: extrapola la posición mientras suena y permite saltar.
import { media } from "./api.js";

/** @param {number} ms */
export function formatTime(ms) {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

/**
 * @param {HTMLElement} root  elemento `.timeline`
 * @param {() => boolean} isVisible  si el panel está abierto (solo entonces se anima)
 */
export function mountTimeline(root, isVisible) {
  const track = root.querySelector("#track");
  const elapsed = root.querySelector("#elapsed");
  const total = root.querySelector("#total");

  let position = 0;
  let duration = 0;
  let updatedAt = 0;
  let playing = false;
  let canSeek = false;
  let raf = 0;

  // Algunas apps (navegadores) solo informan la posición al pausar o saltar.
  const now = () => {
    if (!playing || !updatedAt) return Math.min(position, duration);
    return Math.min(duration, position + Math.max(0, Date.now() - updatedAt));
  };

  function paint() {
    const pos = now();
    const pct = duration ? (pos / duration) * 100 : 0;
    root.style.setProperty("--p", `${pct}%`);
    elapsed.textContent = formatTime(pos);
  }

  function loop() {
    paint();
    raf = playing && isVisible() ? requestAnimationFrame(loop) : 0;
  }

  /** Vuelve a arrancar la animación si hace falta (al abrir el panel o al cambiar el estado). */
  function wake() {
    if (!raf) loop();
  }

  track.addEventListener("click", (e) => {
    if (!canSeek || !duration) return;
    const r = track.getBoundingClientRect();
    const pct = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
    const target = Math.round(pct * duration);
    media.seek(target);
    position = target; // respuesta inmediata; el backend confirmará
    updatedAt = Date.now();
    paint();
  });

  return {
    /** @param {import("./types.js").MediaState} s */
    update(s) {
      position = s.positionMs;
      duration = s.durationMs;
      updatedAt = s.updatedAtMs;
      playing = s.playing;
      canSeek = s.canSeek;

      root.hidden = !duration;
      root.classList.toggle("seekable", canSeek);
      total.textContent = formatTime(duration);
      wake();
    },
    wake,
    /** Posición actual estimada, en ms. */
    position: now,
  };
}
