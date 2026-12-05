# Texture

A GPU texture resource. Public API wrapper that holds a shareable reference to the internal TextureObject and a numeric handle used by uniforms.

- Construct via [Renderer::create_texture(input)](https://fragmentcolor.org/api/core/renderer#create_texture). `input` accepts bytes, `(bytes, [w, h])`, `(bytes, format)`, a path, a URL, a KTX2 container, or a prepared chain.
- Bind to a shader with `shader.set("key", &texture)`.
- The texture owns its sampler; tweak filtering and wrapping via `set_sampler_options`.
- A texture a pass draws into, such as a depth texture, takes a new size with `resize`, and every clone of the handle follows.

### Downscaling

A linear sampler reads the 2x2 texels around each tap and blends them. Halving a texture therefore takes one tap per output pixel, at the corner where its four source texels meet, which is the output pixel's own center in UV. A pass that shrinks further in one step skips texels, and fine detail flickers as it moves. Halve in a chain of passes, one target each, or take a grid of linear taps that covers the whole footprint. To shrink by 4, four taps read the 16 texels under each output pixel:

```wgsl
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;

fn shrink_by_four(uv: vec2<f32>) -> vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    var sum = vec4<f32>(0.0);
    for (var y = -1.0; y <= 1.0; y += 2.0) {
        for (var x = -1.0; x <= 1.0; x += 2.0) {
            sum += textureSampleLevel(source, bilinear, uv + vec2<f32>(x, y) * texel, 0.0);
        }
    }
    return sum * 0.25;
}
```

A texture's sampler filters linearly unless `set_sampler_options` turns `smooth` off. To read a large target back at a smaller size, draw the shrink pass into a small `TextureTarget` that samples the large one's `texture()`, and call `get_image` on the small one. A [Mipmap](https://fragmentcolor.org/api/texture/mipmap) holds every halved size at once, for a texture that many draws read at many sizes.

## How to use

Create a [Texture](https://fragmentcolor.org/api/texture/texture) and set it on a [Shader](https://fragmentcolor.org/api/core/shader)

## Example

In your WGSL, declare a sampler in the same group as your texture

```wgsl
// must be in the same group
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
```

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {

use fragmentcolor::{Renderer, Shader, Size};
let renderer = Renderer::new();
let shader = Shader::new(r#"
@group(0) @binding(0) var my_texture: texture_2d<f32>;
@group(0) @binding(1) var my_sampler: sampler;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn main() -> @location(0) vec4<f32> { return vec4f(1.,1.,1.,1.); }
"#)?;

// 1x1 white pixel. Passing a size tells create_texture to read the bytes
// as raw pixels; the default format, Rgba, uploads them as linear Rgba8Unorm.
let pixels: &[u8] = &[255, 255, 255, 255];
let texture = renderer.create_texture((pixels, [1, 1])).await?;

// Bind the texture to the uniform name declared in WGSL.
shader.set("my_texture", &texture)?;

# _ = shader;
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
