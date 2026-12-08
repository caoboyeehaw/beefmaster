// Anthro² palette: Claude-app warm darks, Clawd-orange bots, teal = verification.
// Shared by the Pixi scene and (as CSS variables) the DOM UI.
export const C = {
  // Surfaces/text: the Claude desktop app's warm dark neutrals (keep in sync with styles.css).
  ink: 0x1f1e1d,
  floorA: 0x21201f,
  floorB: 0x252423,
  wall: 0x2a2927,
  wallTrim: 0x3b3a37,
  panel: 0x1a1918,
  line: 0x3b3a37,
  cream: 0xf0eee6,
  dim: 0x9c9a92,
  coral: 0xd97757,
  coralHi: 0xe8957a,
  coralLo: 0xa8553b,
  teal: 0x3fa7a0,
  tealHi: 0x76d3c6,
  tealLo: 0x23706b,
  amber: 0xd97757,
  gold: 0xf7d154,
  green: 0x7cc46a,
  red: 0xe0645a,
  screen: 0x141413,
  wood: 0x5e4636,
  woodHi: 0x7a5b45,
  pit: 0x0d0d0c,
  /** Clawd orange, the one body colour every bot shares. */
  clawd: 0xd77757,
} as const;
