// El personaje (Bongo Cat por defecto). Toca como alguien que sigue el ritmo:
// sigue el pulso (no cada nota), golpea con las dos patas en el 1 del compás y
// en los bombos, alterna una y otra en el resto, y las sube enseguida. En cada
// golpe el cuerpo se aplasta un poco (más con las dos patas) y vuelve con un
// rebote, como el cabeceo de una persona. Si un pulso no llega a tiempo, sigue un
// par de pulsos con el tempo que llevaba; después descansa con las patas arriba.
import { audio, settings } from "./api.js";
import { character } from "./characters.js";

/** Cuánto se quedan abajo las patas: esta fracción del pulso, entre un mínimo y un máximo. */
const DOWN_FRACTION = 0.35;
const DOWN_MIN_MS = 70;
const DOWN_MAX_MS = 170;
/** Aplastado del cuerpo: con una pata y con las dos (bombo, el 1 del compás). */
const SQUASH_ONE = { sink: "1px", wide: 1.01, squash: 0.97 };
const SQUASH_BOTH = { sink: "2px", wide: 1.025, squash: 0.93 };
/** Si el pulso se retrasa más que esta fracción del periodo, se golpea igual. */
const LATE_FRACTION = 0.15;
/** Pulsos que se siguen sin noticias del detector antes de descansar. */
const COAST_BEATS = 2;
/** Un pulso que llega tan cerca de un golpe ya dado (fracción del periodo) es ese mismo. */
const SAME_BEAT = 0.4;

const FRAMES = /** @type {const} */ (["up", "left", "right", "down"]);

/**
 * @param {HTMLElement} cat
 * @param {() => boolean} isPlaying  solo golpea si la sesión está sonando
 */
export function mountCat(cat, isPlaying) {
  const imgs = Object.fromEntries(FRAMES.map((f) => [f, cat.querySelector(`.frame-${f}`)]));

  /** @param {string} key */
  function use(key) {
    const c = character(key);
    for (const f of FRAMES) {
      if (imgs[f].getAttribute("src") !== c[f]) imgs[f].src = c[f];
    }
  }
  settings.get().then((s) => use(s.character), (e) => console.error("get_settings", e));
  settings.onChange((s) => use(s.character));

  let period = 0; // ms; 0 = sin tempo
  let lastHit = -Infinity; // performance.now() del último golpe
  let coasted = 0; // golpes seguidos sin pulso del detector
  let barBeat = 0; // tiempo del compás del último golpe
  let lastPaw = "r";
  let lift = 0;
  let coast = 0;

  const rest = () => {
    cat.dataset.paw = "up";
    cat.classList.remove("hit");
  };

  /** @param {boolean} both */
  function hit(both) {
    lastHit = performance.now();
    if (both) {
      cat.dataset.paw = "down";
    } else {
      lastPaw = lastPaw === "l" ? "r" : "l";
      cat.dataset.paw = lastPaw;
    }
    const s = both ? SQUASH_BOTH : SQUASH_ONE;
    cat.style.setProperty("--sink", s.sink);
    cat.style.setProperty("--wide", String(s.wide));
    cat.style.setProperty("--squash", String(s.squash));
    cat.classList.add("hit");
    clearTimeout(lift);
    const down = Math.min(DOWN_MAX_MS, Math.max(DOWN_MIN_MS, period * DOWN_FRACTION));
    lift = setTimeout(rest, down);
    scheduleCoast();
  }

  // Si el detector no manda el siguiente pulso a tiempo, se golpea igual
  // (un par de veces) para no cortar el movimiento.
  function scheduleCoast() {
    clearTimeout(coast);
    if (!period) return;
    coast = setTimeout(() => {
      if (!isPlaying() || coasted >= COAST_BEATS) {
        period = 0;
        return rest();
      }
      coasted++;
      barBeat = (barBeat + 1) % 4;
      hit(barBeat === 0);
    }, period * (1 + LATE_FRACTION));
  }

  audio.onBeat((beat) => {
    if (!isPlaying()) {
      period = 0;
      clearTimeout(coast);
      return rest();
    }
    period = beat.bpm > 0 ? 60000 / beat.bpm : 500;
    coasted = 0;
    barBeat = beat.barBeat;
    // Llega justo después de un golpe que dimos por nuestra cuenta: es el mismo pulso.
    if (performance.now() - lastHit < period * SAME_BEAT) {
      scheduleCoast();
      return;
    }
    hit(beat.kick || beat.barBeat === 0);
  });
}
