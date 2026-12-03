// Ventana de ajustes: tempo en vivo y afinado del detector. Los cambios se
// aplican al momento; el backend los guarda y avisa a todas las ventanas.
import { audio, settings } from "./api.js";
import { CHARACTERS } from "./characters.js";

/** Campos de `Tuning` que tienen un slider con el mismo id. */
const TUNING_FIELDS = ["offsetMs", "minConfidence", "minBpm", "maxBpm", "preferredBpm"];
/** Sin golpes durante este tiempo, el BPM se muestra como "—". */
const STALE_MS = 3000;
const FLASH_MS = 100;

const $ = (id) => document.getElementById(id);
const ui = {
  dot: $("dot"),
  bpm: $("bpm"),
  confidence: $("confidence"),
  character: $("character"),
  launchAtStartup: $("launchAtStartup"),
  keepOpen: $("keepOpen"),
  reset: $("reset"),
};

for (const [key, c] of Object.entries(CHARACTERS)) {
  ui.character.add(new Option(c.name, key));
}

/** @param {string} id @param {number} value */
function format(id, value) {
  return id === "minConfidence" ? value.toFixed(2) : String(Math.round(value));
}

/** @param {HTMLInputElement} input */
function showValue(input) {
  const out = document.querySelector(`output[for="${input.id}"]`);
  out.textContent = format(input.id, Number(input.value)) + (out.dataset.unit ?? "");
}

/** @param {import("./types.js").Settings} s */
function render(s) {
  for (const id of TUNING_FIELDS) {
    const input = $(id);
    // No mover el slider que el usuario está arrastrando.
    if (input !== document.activeElement) input.value = String(s.tuning[id]);
    showValue(input);
  }
  const radio = document.querySelector(`input[name="position"][value="${s.position}"]`);
  if (radio) radio.checked = true;
  ui.launchAtStartup.checked = s.launchAtStartup;
  ui.keepOpen.checked = s.keepOpen;
  if (!(s.character in CHARACTERS)) ui.character.add(new Option(s.character, s.character));
  ui.character.value = s.character;
}

/** @returns {import("./types.js").Settings} */
function read() {
  const tuning = Object.fromEntries(TUNING_FIELDS.map((id) => [id, Number($(id).value)]));
  const position = /** @type {HTMLInputElement | null} */ (
    document.querySelector('input[name="position"]:checked')
  )?.value ?? "top";
  return {
    tuning,
    character: ui.character.value,
    position,
    launchAtStartup: ui.launchAtStartup.checked,
    keepOpen: ui.keepOpen.checked,
  };
}

/** Últimos ajustes confirmados por el backend (ya saneados). */
let last = /** @type {import("./types.js").Settings | null} */ (null);

/** @param {import("./types.js").Settings} s */
function apply(s) {
  last = s;
  render(s);
}

for (const id of TUNING_FIELDS) {
  const input = $(id);
  input.addEventListener("input", () => {
    showValue(input);
    settings.set(read());
  });
  // Al soltar, mostrar el valor ya saneado por el backend.
  input.addEventListener("change", () => {
    input.blur();
    if (last) render(last);
  });
}
ui.character.addEventListener("change", () => settings.set(read()));
ui.launchAtStartup.addEventListener("change", () => settings.set(read()));
ui.keepOpen.addEventListener("change", () => settings.set(read()));
for (const radio of document.querySelectorAll('input[name="position"]')) {
  radio.addEventListener("change", () => settings.set(read()));
}

// ── Pestañas ──────────────────────────────────────────────────────

for (const btn of document.querySelectorAll('[role="tab"]')) {
  btn.addEventListener("click", () => {
    for (const b of document.querySelectorAll('[role="tab"]')) {
      b.setAttribute("aria-selected", String(b === btn));
    }
    for (const panel of document.querySelectorAll(".tab")) {
      panel.hidden = panel.dataset.tab !== btn.dataset.tab;
    }
  });
}
ui.reset.addEventListener("click", () => settings.set({}));

settings.onChange(apply);
settings.get().then(apply, (e) => console.error("get_settings", e));

// ── Tempo en vivo ─────────────────────────────────────────────────

let flashTimer = 0;
let staleTimer = 0;

audio.onBeat((beat) => {
  ui.bpm.textContent = beat.bpm > 0 ? String(Math.round(beat.bpm)) : "—";
  ui.confidence.textContent = `confidence ${beat.confidence.toFixed(2)}`;

  ui.dot.classList.add("on");
  clearTimeout(flashTimer);
  flashTimer = setTimeout(() => ui.dot.classList.remove("on"), FLASH_MS);

  clearTimeout(staleTimer);
  staleTimer = setTimeout(() => {
    ui.bpm.textContent = "—";
    ui.confidence.textContent = "";
  }, STALE_MS);
});
