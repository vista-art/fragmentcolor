// SPDX-License-Identifier: MIT
// easing/in_sine — 1 - cos(t * pi/2).
fn in_sine(t: f32) -> f32 { return 1.0 - cos(t * 1.5707963); }
