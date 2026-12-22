# PbrMaterial::double_sided

Choose whether the material draws back faces. Pass `true` to draw both faces
of every triangle. With `false`, the default, the renderer culls back faces,
the ones whose vertices run clockwise on screen.

Seen from behind, a face lights as the side the camera sees: the shader turns its normal
around, and with it the tangent frame a normal map reads, as glTF asks. On a `Model`
mirrored by a negative scale, whose outer faces wind the other way on screen, those faces
still light as the front.

Mirrors glTF 2.0's `doubleSided`. Use it for thin geometry you can see from
both sides: a leaf card made of a single quad, a cloth banner, decals on an
open mesh, or an asset exported without back faces. Leave it off for closed,
solid geometry, where culling saves about half of the fragment work.

Like `alpha_mode`, this is pipeline state. The renderer keeps one pipeline per
shader, alpha mode and face setting, and reuses it.

## Example

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{AlphaMode, PbrMaterial, Renderer};

let renderer = Renderer::new();
// Leaf cards: thin, single-quad geometry; needs both sides + alpha cut-out.
let leaf = PbrMaterial::new()
    .double_sided(true)
    .alpha_mode(AlphaMode::Mask)
    .alpha_cutoff(0.5)?;

// The default is single-sided, with back-face culling on.
let solid_mesh = PbrMaterial::new().double_sided(false);
# let _ = (leaf, solid_mesh);
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
