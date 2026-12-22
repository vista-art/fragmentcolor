# PbrMaterial::shader

Borrow the underlying `Shader`. Use it when the material's setters don't cover
what you need, such as a uniform of your own or a raw texture binding.

It's the same `Shader` the material draws with. A change reaches every Model
that uses the material, and every clone of it. For a variant with its own
state, build a fresh `PbrMaterial::new()` instead of cloning.

For the camera and the lights, add a
[Camera](https://fragmentcolor.org/api/scene/camera) and
[Lights](https://fragmentcolor.org/api/scene/light) to the
[Pass](https://fragmentcolor.org/api/core/pass) that draws the material,
rather than setting `camera.*` by hand. They keep the shader up to date.

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::PbrMaterial;

// Direct uniform access for a custom field that isn't covered by the
// PbrMaterial setters or by Camera / Light.
let material = PbrMaterial::new();
material.shader().set("material.alpha_cutoff", 0.25)?;
# Ok(())
# }
```
