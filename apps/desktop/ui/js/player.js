// Componente del panel: pinta el estado, conecta los botones y anima la bajada.
import { media, panel } from "./api.js";
import { sourceName } from "./sources.js";
import { mountTimeline } from "./timeline.js";
import { mountCat } from "./cat.js";

/** @param {HTMLElement} root */
export function mountPlayer(root) {
  const el = (sel) => root.querySelector(sel);
  const ui = {
    backdrop: el("#backdrop"),
    cover: el("#cover"),
    badge: el("#badge"),
    source: el("#source"),
    sourceName: el("#source-name"),
    title: el("#title"),
    artist: el("#artist"),
    iconPlay: el("#icon-play"),
    iconPause: el("#icon-pause"),
  };
  const timeline = mountTimeline(el("#timeline"), () => root.classList.contains("open"));
  mountCat(el("#cat"), () => root.classList.contains("playing"));

  el("#play").addEventListener("click", media.togglePlayPause);
  el("#next").addEventListener("click", media.next);
  el("#prev").addEventListener("click", media.previous);
  ui.source.addEventListener("click", media.cycleSource);

  /** @param {import("./types.js").MediaState} s */
  function render(s) {
    const has = Boolean(s.source);
    root.classList.toggle("idle", !has);
    root.classList.toggle("playing", s.playing);

    ui.title.textContent = s.title || (has ? sourceName(s.source) : "Nada sonando");
    ui.artist.textContent = s.artist || (has ? "" : "Abre Spotify, YouTube Music…");
    ui.sourceName.textContent = has ? sourceName(s.source) : "Sin fuentes";

    if (s.thumbnail) {
      if (ui.cover.getAttribute("src") !== s.thumbnail) ui.cover.src = s.thumbnail;
      ui.backdrop.style.backgroundImage = `url("${s.thumbnail}")`;
    } else {
      ui.cover.removeAttribute("src");
      ui.backdrop.style.backgroundImage = "";
    }

    // Si hay más de una app con audio, el badge muestra cuántas.
    ui.badge.textContent = s.sessionCount > 1 ? String(s.sessionCount) : "";
    ui.source.title = s.sessionCount > 1 ? "Clic para cambiar de fuente" : "";

    // Los <svg> no tienen la propiedad `.hidden`: hay que tocar el atributo.
    ui.iconPlay.toggleAttribute("hidden", s.playing);
    ui.iconPause.toggleAttribute("hidden", !s.playing);

    timeline.update(s);
  }

  media.onState(render);
  panel.onToggle((open) => {
    root.classList.toggle("open", open);
    if (open) timeline.wake();
  });
}
