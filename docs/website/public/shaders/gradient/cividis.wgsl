// SPDX-License-Identifier: MIT
// Data: cividis by Nuñez, Anderton and Renslow (2018, CC0): https://doi.org/10.1371/journal.pone.0199239
// Fit to that data by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// gradient/cividis — matplotlib's Cividis (color-vision-deficient friendly) fit.
fn cividis(t: f32) -> vec3<f32> {
  let x = clamp(t, 0.0, 1.0) * 2.0 - 1.0;
  let c0 = vec3<f32>(0.48874205, 0.48308688, 0.46342275);
  let c1 = vec3<f32>(0.46355498, 0.37082872, 0.0801385);
  let c2 = vec3<f32>(0.042830817, 0.071098864, -0.0061428226);
  let c3 = vec3<f32>(-0.2740634, -0.050334007, -0.39213282);
  let c4 = vec3<f32>(0.30169243, -0.27670667, -1.9680926);
  let c5 = vec3<f32>(2.2326157, 0.27876738, 0.47301826);
  let c6 = vec3<f32>(-2.2499843, 0.75537515, 7.128338);
  let c7 = vec3<f32>(-5.049291, -0.40118924, -0.6319708);
  let c8 = vec3<f32>(4.8598304, -0.8568181, -9.27075);
  let c9 = vec3<f32>(3.89927, 0.18816437, 0.4295978);
  let c10 = vec3<f32>(-3.7175007, 0.34619185, 3.9093552);
  let color = c0 + x * (c1 + x * (c2 + x * (c3 + x * (c4 + x * (c5 + x * (c6 + x * (c7 + x * (c8 + x * (c9 + x * c10)))))))));
  return clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
}
