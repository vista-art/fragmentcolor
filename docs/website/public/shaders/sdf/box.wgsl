// SPDX-License-Identifier: MIT
// sdf/box — signed distance to an axis-aligned box with half-extents `b`.
fn box(p: vec3<f32>, b: vec3<f32>) -> f32 {
  let q = abs(p) - b;
  return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}
