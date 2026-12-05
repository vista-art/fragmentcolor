// SPDX-License-Identifier: Apache-2.0
// Copyright 2019 Google LLC. Turbo colormap polynomial approximation: https://gist.github.com/mikhailov-work/0d177465a8151eb6ede1768d51d476c7
// Colormap design by Anton Mikhailov, GLSL approximation by Ruofei Du.
// Changed by FragmentColor: ported to WGSL in Horner form, with the output clamped to [0, 1].
// Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// gradient/turbo — polynomial fit to Google Turbo colormap (clamped).
fn turbo(t: f32) -> vec3<f32> {
  let x = clamp(t, 0.0, 1.0);
  let r = 0.13572138 + x * (4.61539260 + x * (-42.66032258 + x * (132.13108234 + x * (-152.94239396 + x * 59.28637943))));
  let g = 0.09140261 + x * (2.19418839 + x * (4.84296658 + x * (-14.18503333 + x * (4.27729857 + x * 2.82956604))));
  let b = 0.10667330 + x * (12.64194608 + x * (-60.58204836 + x * (110.36276771 + x * (-89.90310912 + x * 27.34824973))));
  return clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
}
