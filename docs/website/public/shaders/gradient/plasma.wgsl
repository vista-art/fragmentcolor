// SPDX-License-Identifier: MIT
// Data: plasma by Nathaniel J. Smith and Stefan van der Walt (CC0): https://github.com/BIDS/colormap
// Fit to that data by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// gradient/plasma — matplotlib's Plasma polynomial fit.
fn plasma(t: f32) -> vec3<f32> {
  let x = clamp(t, 0.0, 1.0) * 2.0 - 1.0;
  let c0 = vec3<f32>(0.79714, 0.27951267, 0.47347227);
  let c1 = vec3<f32>(0.47203642, 0.5386579, -0.47563118);
  let c2 = vec3<f32>(-0.26269093, -0.0653458, -0.02367928);
  let c3 = vec3<f32>(0.03857806, 0.6035063, 0.3859508);
  let c4 = vec3<f32>(0.12228927, 0.6124971, 0.23902503);
  let c5 = vec3<f32>(0.002267912, -2.6785743, -0.5726073);
  let c6 = vec3<f32>(-0.5347381, 0.03189151, -2.473872);
  let c7 = vec3<f32>(-0.30907816, 3.4746194, 0.97099274);
  let c8 = vec3<f32>(0.7281995, -0.8047234, 4.049169);
  let c9 = vec3<f32>(0.24014437, -1.4684086, -0.50420135);
  let c10 = vec3<f32>(-0.35500067, 0.44864842, -1.9344648);
  let color = c0 + x * (c1 + x * (c2 + x * (c3 + x * (c4 + x * (c5 + x * (c6 + x * (c7 + x * (c8 + x * (c9 + x * c10)))))))));
  return clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
}
