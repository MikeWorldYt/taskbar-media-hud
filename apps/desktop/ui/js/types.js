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
 */

export {};
