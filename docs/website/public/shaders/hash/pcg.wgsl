// SPDX-License-Identifier: MIT
// Copyright (c) 2014-2019 Melissa O'Neill and the PCG Project contributors. PCG: https://github.com/imneme/pcg-c
// As a GPU hash in Mark Jarzynski and Marc Olano, Hash Functions for GPU Rendering: https://jcgt.org/published/0009/03/02/
// Ported to WGSL by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// pcg — PCG random integer hash, 1D → 1D. Pass the output to successive calls
// to step an RNG, or just use it as a stateless hash.
fn pcg(n: u32) -> u32 {
  var state = n * 747796405u + 2891336453u;
  let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
  return (word >> 22u) ^ word;
}
