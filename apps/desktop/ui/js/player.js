// Componente del panel: pinta el estado, conecta los botones y anima la bajada.
import { media, panel, settings } from "./api.js";
import { sourceName } from "./sources.js";
import { mountTimeline } from "./timeline.js";
import { mountCat } from "./cat.js";
import { mountLyrics } from "./lyrics.js";

/** Tras cambiar de página se ignora la rueda un momento (inercia del touchpad). */
const WHEEL_LOCK_MS = 450;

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
    shuffle: el("#shuffle"),
    repeat: el("#repeat"),
  };
  const timeline = mountTimeline(el("#timeline"), () => root.classList.contains("open"));
  mountCat(el("#cat"), () => root.classList.contains("playing"));
  const body = el("#body");

  // Borde del que sale el panel: cambia el layout (horizontal arriba, vertical a los lados).
  /** @param {import("./types.js").Settings} s */
  const place = (s) => (root.dataset.pos = s.position || "top");
  settings.get().then(place, (e) => console.error("get_settings", e));
  settings.onChange(place);
  const lyricsPage = mountLyrics(el("#lyrics"), {
    position: timeline.position,
    isAnimating: () => root.classList.contains("open") && root.classList.contains("playing"),
  });

  // Rueda abajo: la letra sustituye a la info. Rueda arriba: vuelve.
  let lockedUntil = 0;
  /** @param {boolean} on */
  function showLyrics(on) {
    if (body.classList.contains("show-lyrics") === on) return;
    body.classList.toggle("show-lyrics", on);
    lyricsPage.setVisible(on);
    lockedUntil = performance.now() + WHEEL_LOCK_MS;
  }
  root.addEventListener(
    "wheel",
    (e) => {
      if (Math.abs(e.deltaY) < 1) return;
      const down = e.deltaY > 0;
      const onLyrics = body.classList.contains("show-lyrics");
      // La letra sin tiempos se desplaza sola; solo se sale al llegar arriba.
      if (onLyrics && (down ? lyricsPage.canScrollDown() : lyricsPage.canScrollUp())) return;
      e.preventDefault();
      if (performance.now() < lockedUntil) return;
      showLyrics(down);
    },
    { passive: false },
  );

  el("#play").addEventListener("click", media.togglePlayPause);
  el("#next").addEventListener("click", media.next);
  el("#prev").addEventListener("click", media.previous);
  // Aleatorio y repetir: por GSMTC si la app los da; si no (navegadores), con
  // los botones de la página de YouTube Music.
  /** @type {{ shuffle: boolean, repeat: "none" | "track" | "list" | null }} */
  let page = { shuffle: false, repeat: null };
  let pageKey = "";
  let pageBusy = false;
  const needsPage = (s) => Boolean(s?.source) && (s.shuffle == null || s.repeat == null);
  async function refreshPage() {
    if (pageBusy || !needsPage(current)) return;
    pageBusy = true;
    try {
      page = await media.pageControls();
    } finally {
      pageBusy = false;
    }
    paintToggles();
  }
  ui.shuffle.addEventListener("click", async () => {
    if (current?.shuffle != null) return media.toggleShuffle();
    if (await media.pressPageControl("shuffle")) setTimeout(refreshPage, 400);
  });
  ui.repeat.addEventListener("click", async () => {
    if (current?.repeat != null) return media.cycleRepeat();
    if (await media.pressPageControl("repeat")) setTimeout(refreshPage, 400);
  });

  function paintToggles() {
    const s = current;
    if (!s) return;
    const shuffle = s.shuffle ?? (page.shuffle ? false : null);
    const repeat = s.repeat ?? page.repeat;
    ui.shuffle.disabled = shuffle == null;
    ui.shuffle.classList.toggle("on", Boolean(shuffle));
    ui.repeat.disabled = repeat == null;
    ui.repeat.classList.toggle("on", repeat === "list" || repeat === "track");
    ui.repeat.classList.toggle("track", repeat === "track");
    ui.repeat.title = { track: "Repeat: track", list: "Repeat: all" }[repeat] ?? "Repeat";
  }
  ui.source.addEventListener("click", media.cycleSource);

  // El título lleva a la app (o pestaña) donde suena, p. ej. para darle "me gusta".
  /** @type {import("./types.js").MediaState | null} */
  let current = null;
  ui.title.addEventListener("click", () => {
    if (current?.source) media.focusSource(current.source, current.title);
  });

  /** @param {import("./types.js").MediaState} s */
  function render(s) {
    current = s;
    const has = Boolean(s.source);
    root.classList.toggle("idle", !has);
    root.classList.toggle("playing", s.playing);

    ui.title.textContent = s.title || (has ? sourceName(s.source) : "Nothing playing");
    ui.artist.textContent = s.artist || (has ? "" : "Open Spotify, YouTube Music…");
    ui.sourceName.textContent = has ? sourceName(s.source) : "No sources";
    ui.title.title = has ? `Open in ${sourceName(s.source)}` : "";

    if (s.thumbnail) {
      if (ui.cover.getAttribute("src") !== s.thumbnail) ui.cover.src = s.thumbnail;
      ui.backdrop.style.backgroundImage = `url("${s.thumbnail}")`;
    } else {
      ui.cover.removeAttribute("src");
      ui.backdrop.style.backgroundImage = "";
    }

    // Si hay más de una app con audio, el badge muestra cuántas.
    ui.badge.textContent = s.sessionCount > 1 ? String(s.sessionCount) : "";
    ui.source.title = s.sessionCount > 1 ? "Click to switch source" : "";

    // Los <svg> no tienen la propiedad `.hidden`: hay que tocar el atributo.
    ui.iconPlay.toggleAttribute("hidden", s.playing);
    ui.iconPause.toggleAttribute("hidden", !s.playing);

    // Aleatorio y repetir: apagados si ni la app ni la página dejan cambiarlos.
    const key = `${s.source}\u0000${s.title}`;
    if (key !== pageKey) {
      pageKey = key;
      page = { shuffle: false, repeat: null };
      if (root.classList.contains("open")) refreshPage();
    }
    paintToggles();

    timeline.update(s);
    lyricsPage.update(s);
  }

  media.onState(render);
  panel.onToggle((open) => {
    root.classList.toggle("open", open);
    if (open) {
      timeline.wake();
      lyricsPage.wake();
      refreshPage();
    }
  });
}
