// SPDX-License-Identifier: MIT
// wang — Wang hash u32 → u32. Old but sturdy.
fn wang(n: u32) -> u32 {
  var x = n;
  x = (x ^ 61u) ^ (x >> 16u);
  x = x + (x << 3u);
  x = x ^ (x >> 4u);
  x = x * 0x27d4eb2du;
  x = x ^ (x >> 15u);
  return x;
}
