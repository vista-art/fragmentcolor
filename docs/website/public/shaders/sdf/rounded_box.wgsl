// SPDX-License-Identifier: MIT
// sdf/rounded_box — box with rounded corners of radius `r` (subtracted).
fn rounded_box(p: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
  let q = abs(p) - b + vec3<f32>(r);
  return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - r;
}
