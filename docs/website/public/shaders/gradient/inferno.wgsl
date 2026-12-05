// SPDX-License-Identifier: MIT
// Data: inferno by Nathaniel J. Smith and Stefan van der Walt (CC0): https://github.com/BIDS/colormap
// Fit to that data by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// gradient/inferno — matplotlib's Inferno polynomial fit.
fn inferno(t: f32) -> vec3<f32> {
  let x = clamp(t, 0.0, 1.0) * 2.0 - 1.0;
  let c0 = vec3<f32>(0.7338731, 0.21131365, 0.32944334);
  let c1 = vec3<f32>(0.7457589, 0.38397688, -0.3597108);
  let c2 = vec3<f32>(-0.335309, 0.6544189, -0.27781263);
  let c3 = vec3<f32>(-0.6823782, 0.8622902, -1.3072977);
  let c4 = vec3<f32>(0.43262866, -2.3126957, -1.5663497);
  let c5 = vec3<f32>(1.3639047, -2.2895496, 6.070789);
  let c6 = vec3<f32>(-1.5186769, 6.4718113, 6.7186613);
  let c7 = vec3<f32>(-1.7460194, 2.5728467, -6.1853786);
  let c8 = vec3<f32>(1.6789553, -7.450704, -8.143572);
  let c9 = vec3<f32>(0.813575, -1.0299734, 2.107256);
  let c10 = vec3<f32>(-0.4965592, 2.9280112, 3.2690244);
  let color = c0 + x * (c1 + x * (c2 + x * (c3 + x * (c4 + x * (c5 + x * (c6 + x * (c7 + x * (c8 + x * (c9 + x * c10)))))))));
  return clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
}
