// Componente del widget: pinta el estado y conecta los botones.
import { media } from "./api.js";
import { sourceName } from "./sources.js";

/** @param {HTMLElement} root */
export function mountPlayer(root) {
  const el = (sel) => root.querySelector(sel);
  const ui = {
    cover: el("#cover"),
    badge: el("#badge"),
    source: el("#source"),
    title: el("#title"),
    artist: el("#artist"),
    iconPlay: el("#icon-play"),
    iconPause: el("#icon-pause"),
  };

  el("#play").addEventListener("click", media.togglePlayPause);
  el("#next").addEventListener("click", media.next);
  el("#prev").addEventListener("click", media.previous);
  ui.source.addEventListener("click", media.cycleSource);

  /** @param {import("./types.js").MediaState} s */
  function render(s) {
    const has = Boolean(s.source);
    root.classList.toggle("idle", !has);

    ui.title.textContent = s.title || (has ? sourceName(s.source) : "Nada sonando");
    ui.artist.textContent = s.artist || (has ? "" : "Abre Spotify, YouTube Music…");

    if (s.thumbnail) ui.cover.src = s.thumbnail;
    else ui.cover.removeAttribute("src");

    // Si hay más de una app con audio, el badge muestra cuántas.
    ui.badge.textContent = s.sessionCount > 1 ? String(s.sessionCount) : "";
    ui.source.title = has
      ? `${sourceName(s.source)} — clic para cambiar de fuente`
      : "Sin fuentes";

    ui.iconPlay.hidden = s.playing;
    ui.iconPause.hidden = !s.playing;
  }

  media.onState(render);
}
