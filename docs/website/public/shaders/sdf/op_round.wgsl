// SPDX-License-Identifier: MIT
// sdf/op_round — uniformly inflates/rounds any SDF by `r`.
fn op_round(d: f32, r: f32) -> f32 {
  return d - r;
}
