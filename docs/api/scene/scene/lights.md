# Scene::lights

Return a snapshot of every [`Light`](https://fragmentcolor.org/api/scene/light)
added to this Scene via [`Scene::add`](https://fragmentcolor.org/api/scene/scene#add),
including Lights the loader instantiated from glTF
`KHR_lights_punctual` nodes (unless you skipped them via the light filter
on [`Scene::load`](https://fragmentcolor.org/api/scene/scene#load)).

Each entry is an Arc-shared clone. Mutating a returned handle
(`set_color`, `set_intensity`, `set_position`, …) reaches every shader
the Light lights at the next render.

If you never add a Light, the default one appears in this list after the first
render, where you can change it instead of replacing it.

## Example

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::Scene;

let scene = Scene::load("path/to/model.glb")?;

// Darken every loaded light to half intensity for a moody pass.
for light in scene.lights() {
    let current = light.intensity();
    light.set_intensity(current * 0.5)?;
}
# Ok(())
# }
```
