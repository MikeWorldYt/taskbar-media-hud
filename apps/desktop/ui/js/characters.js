// Personajes que golpean al ritmo. Cada uno tiene cuatro fotogramas en
// ui/characters/<clave>/: ambas patas arriba (`up`), solo la izquierda abajo
// (`left`), solo la derecha (`right`) y ambas abajo (`down`). La clave es la
// que se guarda en los ajustes.

export const DEFAULT_CHARACTER = "bongo-cat";

/** @typedef {{ name: string, up: string, left: string, right: string, down: string }} Character */

/** @type {Record<string, Character>} */
export const CHARACTERS = {
  "bongo-cat": {
    name: "Bongo Cat",
    up: "characters/bongo-cat/up.png",
    left: "characters/bongo-cat/left.png",
    right: "characters/bongo-cat/right.png",
    down: "characters/bongo-cat/down.png",
  },
};

/** Devuelve el personaje pedido o el de por defecto si no existe. */
export function character(key) {
  return CHARACTERS[key] ?? CHARACTERS[DEFAULT_CHARACTER];
}
