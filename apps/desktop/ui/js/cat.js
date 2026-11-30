// El personaje (Bongo Cat por defecto): en cada golpe cambia de pata.
import { audio, settings } from "./api.js";
import { character } from "./characters.js";

/** Duración del pequeño rebote al golpear, en ms. */
const BOUNCE_MS = 90;

/**
 * @param {HTMLElement} cat
 * @param {() => boolean} isPlaying  solo golpea si la sesión está sonando
 */
export function mountCat(cat, isPlaying) {
  const left = cat.querySelector(".frame-l");
  const right = cat.querySelector(".frame-r");
  let timer = 0;

  /** @param {string} key */
  function use(key) {
    const c = character(key);
    if (left.getAttribute("src") !== c.left) left.src = c.left;
    if (right.getAttribute("src") !== c.right) right.src = c.right;
  }

  settings.get().then((s) => use(s.character), (e) => console.error("get_settings", e));
  settings.onChange((s) => use(s.character));

  audio.onBeat(() => {
    if (!isPlaying()) return;
    cat.dataset.paw = cat.dataset.paw === "l" ? "r" : "l";
    cat.classList.add("hit");
    clearTimeout(timer);
    timer = setTimeout(() => cat.classList.remove("hit"), BOUNCE_MS);
  });
}
