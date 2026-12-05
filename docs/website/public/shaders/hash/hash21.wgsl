// SPDX-License-Identifier: MIT
// Copyright (c) 2014 David Hoskins. Hash without Sine: https://www.shadertoy.com/view/4djSRW
// Ported to WGSL by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// hash21 — 1D → 2D float hash in [0, 1).
fn hash21(p: f32) -> vec2<f32> {
  var p3 = fract(vec3<f32>(p) * vec3<f32>(0.1031, 0.1030, 0.0973));
  p3 = p3 + dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}
