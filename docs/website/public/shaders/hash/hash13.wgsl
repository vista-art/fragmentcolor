// SPDX-License-Identifier: MIT
// Copyright (c) 2014 David Hoskins. Hash without Sine: https://www.shadertoy.com/view/4djSRW
// Ported to WGSL by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// hash13 — 3D → 1D float hash in [0, 1).
fn hash13(p: vec3<f32>) -> f32 {
  var p3 = fract(p * 0.1031);
  p3 = p3 + dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
