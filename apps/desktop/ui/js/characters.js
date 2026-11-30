// Personajes que golpean al ritmo. Cada uno tiene un fotograma por pata en
// ui/characters/<clave>/. La clave es la que se guarda en los ajustes.

export const DEFAULT_CHARACTER = "bongo-cat";

/** @type {Record<string, { name: string, left: string, right: string }>} */
export const CHARACTERS = {
  "bongo-cat": {
    name: "Bongo Cat",
    left: "characters/bongo-cat/left.png",
    right: "characters/bongo-cat/right.png",
  },
};

/** Devuelve el personaje pedido o el de por defecto si no existe. */
export function character(key) {
  return CHARACTERS[key] ?? CHARACTERS[DEFAULT_CHARACTER];
}
