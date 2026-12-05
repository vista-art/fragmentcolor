// SPDX-License-Identifier: MIT
// Copyright (c) 2020 Mark Jarzynski and Marc Olano. Hash Functions for GPU Rendering: https://jcgt.org/published/0009/03/02/
// Ported to WGSL by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// pcg2d — Mark Jarzynski's 2D PCG hash, u32x2 → u32x2. High-quality, cheap.
fn pcg2d(v: vec2<u32>) -> vec2<u32> {
  var p = v * vec2<u32>(1664525u) + vec2<u32>(1013904223u);
  p.x = p.x + p.y * 1664525u;
  p.y = p.y + p.x * 1664525u;
  p = p ^ (p >> vec2<u32>(16u));
  p.x = p.x + p.y * 1664525u;
  p.y = p.y + p.x * 1664525u;
  p = p ^ (p >> vec2<u32>(16u));
  return p;
}
