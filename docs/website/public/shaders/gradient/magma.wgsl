// SPDX-License-Identifier: MIT
// Data: magma by Nathaniel J. Smith and Stefan van der Walt (CC0): https://github.com/BIDS/colormap
// Fit to that data by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// gradient/magma — matplotlib's Magma polynomial fit.
fn magma(t: f32) -> vec3<f32> {
  let x = clamp(t, 0.0, 1.0) * 2.0 - 1.0;
  let c0 = vec3<f32>(0.7131132, 0.21292795, 0.4749476);
  let c1 = vec3<f32>(0.83958966, 0.23258032, -0.22903812);
  let c2 = vec3<f32>(-0.03784104, 0.27974042, -0.5808532);
  let c3 = vec3<f32>(-1.0622166, 1.9186368, -0.15437347);
  let c4 = vec3<f32>(-1.4770107, 0.4871297, 2.9367876);
  let c5 = vec3<f32>(2.0141668, -5.4546003, 3.5900936);
  let c6 = vec3<f32>(3.0671923, -0.70296496, -6.6699386);
  let c7 = vec3<f32>(-2.0531, 6.401464, -4.71247);
  let c8 = vec3<f32>(-2.6371512, 0.009421074, 6.356674);
  let c9 = vec3<f32>(0.75594366, -2.6066806, 1.8774966);
  let c10 = vec3<f32>(0.8659552, 0.20969784, -2.1359324);
  let color = c0 + x * (c1 + x * (c2 + x * (c3 + x * (c4 + x * (c5 + x * (c6 + x * (c7 + x * (c8 + x * (c9 + x * c10)))))))));
  return clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
}
