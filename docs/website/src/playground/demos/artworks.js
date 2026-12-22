// The artworks as playground demos. Each is one fragment shader built from
// library slugs and the shared prelude; the gestures that drive them in the
// gallery (hold, click, drag, scroll) are sliders here.

import { ARTWORKS } from "../../demos/artworks/index.js";
import { PRELUDE } from "../../demos/prelude.js";

const SUMMARIES = {
  nebula: "Fractal noise folded over itself until it ignites. Your pointer is a gravity well, which you can feed with press and pulse.",
  swirl: "A cosine palette folded over rings and radar arms. Move the pointer across to add arms, or up and down to wind them into a spiral. Try drag to spin them and press to tighten the rings.",
  rosewindow: "Living stained glass. Move the pointer across to refold the symmetry, or up and down to twist the light. For a full bloom, raise press and pulse.",
  plankton: "Bioluminescent cells adrift in a dark tide. You can push them aside with the pointer and make them glow with press and pulse.",
  monolith: "An obsidian body carved from signed distance fields and orbited by three moons. Orbit it with drag, get closer with zoom, and charge the core with press.",
  signal: "A late broadcast curving across old glass. Tune it with the pointer, or add interference with press and pulse.",
};

// Chip crops for the artworks that read better magnified (see index.js).
const CHIPS = {
  plankton: { x: 0.35, y: 0.45, zoom: 3 },
  monolith: { x: 0.5, y: 0.56, zoom: 1.8 },
};

// Starting values that replace the shared ones for one artwork. Monolith opens at
// 60% of every slider, and Rose Window in full bloom with its pulse near the top.
const VALUES = {
  monolith: { "u.drag": [0.6, 0.6], "u.zoom": 1.64, "u.press": 0.6, "u.pulse": 0.84 },
  rosewindow: { "u.press": 0.85, "u.pulse": 1.3 },
};

export const ARTWORK_DEMOS = ARTWORKS.map((artwork) => ({
  id: artwork.id,
  title: artwork.title,
  summary: SUMMARIES[artwork.id] ?? artwork.caption,
  category: "Artworks",
  thumbnail: `/playground/thumbs/${artwork.id}.webp`,
  chip: CHIPS[artwork.id],
  kind: "fragment",
  library: artwork.slugs,
  values: { "u.drag": [0.55, 0.32], "u.zoom": 1, "u.press": 0, "u.pulse": 0, ...VALUES[artwork.id] },
  frame: { time: "u.time", resolution: "u.resolution", pointer: "u.mouse" },
  files: { "shader.wgsl": `${artwork.source.trim()}\n\n${PRELUDE.trim()}\n` },
}));
