// SPDX-License-Identifier: MIT
// sdf/op_smooth_union — quadratic polynomial smooth union; `k` is blend radius.
fn op_smooth_union(a: f32, b: f32, k: f32) -> f32 {
  let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
  return mix(b, a, h) - k * h * (1.0 - h);
}
