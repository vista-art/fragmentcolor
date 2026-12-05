// SPDX-License-Identifier: MIT
// Data: viridis by Stefan van der Walt, Nathaniel J. Smith and Eric Firing (CC0): https://github.com/BIDS/colormap
// Fit to that data by FragmentColor. Notices: https://github.com/vista-art/fragmentcolor/blob/main/THIRD_PARTY_NOTICES.md
// gradient/viridis — matplotlib's Viridis polynomial fit.
fn viridis(t: f32) -> vec3<f32> {
  let x = clamp(t, 0.0, 1.0) * 2.0 - 1.0;
  let c0 = vec3<f32>(0.12569627, 0.5641295, 0.55349964);
  let c1 = vec3<f32>(-0.13221517, 0.46836847, -0.084844135);
  let c2 = vec3<f32>(0.616119, 0.052448094, -0.4592543);
  let c3 = vec3<f32>(1.6889362, -0.005162943, -0.4271936);
  let c4 = vec3<f32>(0.61466676, -0.6209886, 1.1099504);
  let c5 = vec3<f32>(-3.2342453, -0.015625691, 0.6746798);
  let c6 = vec3<f32>(-1.8342843, 1.2551141, -3.4500086);
  let c7 = vec3<f32>(3.3320472, -0.037551228, -0.709968);
  let c8 = vec3<f32>(1.6459289, -1.2910198, 3.7666996);
  let c9 = vec3<f32>(-1.2940894, 0.041594874, 0.45719028);
  let c10 = vec3<f32>(-0.53800064, 0.4958323, -1.2842112);
  let color = c0 + x * (c1 + x * (c2 + x * (c3 + x * (c4 + x * (c5 + x * (c6 + x * (c7 + x * (c8 + x * (c9 + x * c10)))))))));
  return clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
}
