// SPDX-License-Identifier: MIT
// Copyright (c) Inigo Quilez. Distance functions: https://iquilezles.org/articles/distfunctions/
// Ported to WGSL by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// sdf/ellipsoid — approximate signed distance (gradient is not unit length but close).
fn ellipsoid(p: vec3<f32>, r: vec3<f32>) -> f32 {
  let k0 = length(p / r);
  let k1 = length(p / (r * r));
  return k0 * (k0 - 1.0) / k1;
}
