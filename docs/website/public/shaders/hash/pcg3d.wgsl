// SPDX-License-Identifier: MIT
// Copyright (c) 2020 Mark Jarzynski and Marc Olano. Hash Functions for GPU Rendering: https://jcgt.org/published/0009/03/02/
// Ported to WGSL by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// pcg3d — Mark Jarzynski's 3D PCG hash, u32x3 → u32x3.
fn pcg3d(v: vec3<u32>) -> vec3<u32> {
  var p = v * vec3<u32>(1664525u) + vec3<u32>(1013904223u);
  p.x = p.x + p.y * p.z;
  p.y = p.y + p.z * p.x;
  p.z = p.z + p.x * p.y;
  p = p ^ (p >> vec3<u32>(16u));
  p.x = p.x + p.y * p.z;
  p.y = p.y + p.z * p.x;
  p.z = p.z + p.x * p.y;
  return p;
}
