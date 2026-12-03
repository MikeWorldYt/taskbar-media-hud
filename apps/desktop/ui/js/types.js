// Tipos del contrato con el backend (solo JSDoc, sin código).

/**
 * @typedef {Object} MediaState
 * @property {string | null} source  AppUserModelId, p. ej. "Spotify.exe"
 * @property {string} title
 * @property {string} artist
 * @property {string} album
 * @property {boolean} playing
 * @property {string | null} thumbnail  data URL
 * @property {number} sessionCount
 * @property {number} positionMs   posición en el instante updatedAtMs
 * @property {number} durationMs   0 = desconocida
 * @property {number} updatedAtMs  ms Unix
 * @property {boolean} canSeek
 * @property {boolean | null} shuffle  null = la app no permite cambiarlo
 * @property {"none" | "track" | "list" | null} repeat  null = la app no permite cambiarlo
 */

/**
 * Un golpe de ritmo (evento `beat`).
 * @typedef {Object} Beat
 * @property {number} confidence  0–1, seguridad del detector en el tempo
 * @property {number} bpm         tempo estimado
 * @property {boolean} kick       golpe de bombo (ambas patas) o de caja (una)
 */

/**
 * Afinado del detector (`audio_beat::Tuning`).
 * @typedef {Object} Tuning
 * @property {number} offsetMs       desfase; positivo = el gato golpea antes
 * @property {number} minConfidence  por debajo no se emiten golpes
 * @property {number} minBpm
 * @property {number} maxBpm
 * @property {number} preferredBpm   tempo hacia el que tira ante la duda
 */

/**
 * Ajustes guardados en `settings.json`.
 * @typedef {Object} Settings
 * @property {Tuning} tuning
 * @property {string} character  clave de `characters.js`, p. ej. "bongo-cat"
 * @property {"top" | "left" | "right"} position  borde del que sale el panel
 * @property {boolean} launchAtStartup  arrancar con Windows
 * @property {boolean} keepOpen  panel siempre abierto ("Keep panel open")
 */

/**
 * Letra de una pista (comando `get_lyrics`).
 * @typedef {Object} Lyrics
 * @property {{ timeMs: number, text: string }[] | null} synced  líneas con tiempo
 * @property {string | null} plain  texto sin tiempos
 * @property {boolean} instrumental
 */

export {};
