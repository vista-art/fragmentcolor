// SPDX-License-Identifier: MIT
// sdf2d/box — axis-aligned rectangle with half-extents `b`.
fn box(p: vec2<f32>, b: vec2<f32>) -> f32 {
  let d = abs(p) - b;
  return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}
