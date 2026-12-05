// SPDX-License-Identifier: MIT
// sdf/op_subtract — boolean subtraction (a - b).
fn op_subtract(a: f32, b: f32) -> f32 { return max(a, -b); }
