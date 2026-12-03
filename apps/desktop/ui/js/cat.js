// El personaje (Bongo Cat por defecto). En reposo tiene ambas patas arriba; en
// cada golpe baja las dos si es de bombo o una (alternando) si es de caja, y
// enseguida las vuelve a subir.
import { audio, settings } from "./api.js";
import { character } from "./characters.js";

/** Duración del pequeño rebote al golpear, en ms. */
const BOUNCE_MS = 90;
/** Cuánto se quedan abajo las patas: esta fracción del pulso, con un máximo. */
const DOWN_FRACTION = 0.45;
const DOWN_MAX_MS = 180;

const FRAMES = /** @type {const} */ (["up", "left", "right", "down"]);

/**
 * @param {HTMLElement} cat
 * @param {() => boolean} isPlaying  solo golpea si la sesión está sonando
 */
export function mountCat(cat, isPlaying) {
  const imgs = Object.fromEntries(FRAMES.map((f) => [f, cat.querySelector(`.frame-${f}`)]));
  let bounce = 0;
  let lift = 0;
  let lastPaw = "r";

  /** @param {string} key */
  function use(key) {
    const c = character(key);
    for (const f of FRAMES) {
      if (imgs[f].getAttribute("src") !== c[f]) imgs[f].src = c[f];
    }
  }

  settings.get().then((s) => use(s.character), (e) => console.error("get_settings", e));
  settings.onChange((s) => use(s.character));

  const rest = () => (cat.dataset.paw = "up");

  audio.onBeat((beat) => {
    if (!isPlaying()) return rest();
    if (beat.kick) {
      cat.dataset.paw = "down";
    } else {
      lastPaw = lastPaw === "l" ? "r" : "l";
      cat.dataset.paw = lastPaw;
    }
    cat.classList.add("hit");
    clearTimeout(bounce);
    bounce = setTimeout(() => cat.classList.remove("hit"), BOUNCE_MS);
    clearTimeout(lift);
    const pulse = beat.bpm > 0 ? 60000 / beat.bpm : 500;
    lift = setTimeout(rest, Math.min(DOWN_MAX_MS, pulse * DOWN_FRACTION));
  });
}
