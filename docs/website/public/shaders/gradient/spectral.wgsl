// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2002 Cynthia Brewer, Mark Harrower, and The Pennsylvania State University. ColorBrewer: https://colorbrewer2.org
// Ported to WGSL by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// gradient/spectral — ColorBrewer-style rainbow (not perceptually uniform).
// Blends linearly through ColorBrewer's 11 Spectral colors, as matplotlib does.
fn spectral(t: f32) -> vec3<f32> {
  var stops = array<vec3<f32>, 11>(
    vec3<f32>(158.0, 1.0, 66.0),
    vec3<f32>(213.0, 62.0, 79.0),
    vec3<f32>(244.0, 109.0, 67.0),
    vec3<f32>(253.0, 174.0, 97.0),
    vec3<f32>(254.0, 224.0, 139.0),
    vec3<f32>(255.0, 255.0, 191.0),
    vec3<f32>(230.0, 245.0, 152.0),
    vec3<f32>(171.0, 221.0, 164.0),
    vec3<f32>(102.0, 194.0, 165.0),
    vec3<f32>(50.0, 136.0, 189.0),
    vec3<f32>(94.0, 79.0, 162.0)
  );
  let x = clamp(t, 0.0, 1.0) * 10.0;
  let i = min(u32(x), 9u);
  return mix(stops[i], stops[i + 1u], x - f32(i)) / 255.0;
}
