// Demos the playground offers, in picker order, grouped by category.
// The first one opens the front page.
// The toolbar shows each demo as a chip with a round crop of its thumbnail.
// An optional chip field moves that crop: x and y center it, as fractions of
// the thumbnail's width and height, and zoom magnifies it.

import shapes from "./shapes.js";
import kaleidoscope from "./kaleidoscope.js";
import halftone from "./halftone.js";
import raymarch from "./raymarch.js";
import postfx from "./postfx.js";
import cells from "./cells.js";
import particles from "./particles.js";
import life from "./life.js";
import evolution from "./evolution.js";
import mandelbrot from "./mandelbrot.js";
import model from "./model.js";
import walk from "./walk.js";
import { ARTWORK_DEMOS } from "./artworks.js";
import { supports } from "../../runtime.js";

// A demo that needs a newer FragmentColor than the site loads stays out of the picker.
export const DEMOS = [shapes, kaleidoscope, halftone, raymarch, postfx, cells, particles, life, evolution, mandelbrot, model, walk, ...ARTWORK_DEMOS].filter(
  (demo) => !demo.needs || supports(demo.needs),
);
