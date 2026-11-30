// Bongo Cat: en cada golpe cambia de pata (izquierda/derecha).
import { audio } from "./api.js";

/** Duración del pequeño rebote al golpear, en ms. */
const BOUNCE_MS = 90;

/**
 * @param {HTMLElement} cat
 * @param {() => boolean} isPlaying  solo golpea si la sesión está sonando
 */
export function mountCat(cat, isPlaying) {
  let timer = 0;

  audio.onBeat(() => {
    if (!isPlaying()) return;
    cat.dataset.paw = cat.dataset.paw === "l" ? "r" : "l";
    cat.classList.add("hit");
    clearTimeout(timer);
    timer = setTimeout(() => cat.classList.remove("hit"), BOUNCE_MS);
  });
}
