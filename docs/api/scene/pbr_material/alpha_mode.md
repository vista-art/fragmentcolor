# PbrMaterial::alpha_mode

Set how the renderer interprets the alpha channel of the material's output.
Mirrors the glTF 2.0 `alphaMode` semantics.

The three variants:

- `AlphaMode::Opaque` (default): depth-test is on, blending is off. Alpha is
  written out but ignored by the framebuffer. Pick this for solid surfaces.
  It's the cheapest option.
- `AlphaMode::Mask`: depth-test is on, blending is off, but the fragment
  shader `discard`s any pixel whose `material.base_color.a` falls below
  `material.alpha_cutoff`. Use it for foliage, chain-link fences or decals
  with hard edges. It costs what opaque geometry costs and needs no sorting.
  Tune the cut-off with `PbrMaterial::alpha_cutoff`.
- `AlphaMode::Blend`: depth-test stays on but depth-write turns off, and the
  color target uses standard `SrcAlpha / OneMinusSrcAlpha` over-blend. Use for
  glass, smoke, fades, decals that need soft edges. The renderer sorts blend
  Models on the Pass back-to-front by eye-space Z before drawing, using the
  Camera attached via `Pass::add(&camera)`. You don't have to order the Models
  yourself, even when they use different materials. The sort goes by the
  center of each Model's bounding box, and you can still see artifacts where
  translucent meshes cross each other or themselves. Blending needs a color
  target that blends and a shader that writes a `vec4`. A format that never
  blends, such as an integer one, and an output without alpha return
  `PassError::InvalidColorTarget` on every device. Whether `Rgba32Float`
  blends depends on the device: the renderer asks for float32 blending
  wherever the GPU offers it, and a device without it returns
  `RendererError::FeatureError`. `Rgba16Float` and the 8-bit unorm formats
  blend everywhere.

This is pipeline state. The renderer builds a pipeline the first time you use
a mode with a shader, and keeps it. You can switch modes from frame to frame,
but avoid doing it for every draw inside one.

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{AlphaMode, PbrMaterial};

let foliage = PbrMaterial::new()
    .alpha_mode(AlphaMode::Mask)
    .alpha_cutoff(0.3)?;

let glass = PbrMaterial::new()
    .base_color([0.9, 0.95, 1.0, 0.25])?
    .alpha_mode(AlphaMode::Blend);

let solid = PbrMaterial::new().alpha_mode(AlphaMode::Opaque);
# let _ = (foliage, glass, solid);
# Ok(())
# }
```
