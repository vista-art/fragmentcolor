# Scene::no_default_light

Turn off default-Light injection while leaving the default Camera in place. By
default a Scene with Models but no Light injects a white directional light at
first render to keep the geometry from drawing black. Call this when you set
up the lights yourself and the stock light would only add to them.

To turn off both kinds at once, use
[`no_defaults`](https://fragmentcolor.org/api/scene/scene#no_defaults). To
keep injection on but supply your own light, use
[`set_default_light`](https://fragmentcolor.org/api/scene/scene#set_default_light).

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{Mesh, Model, PbrMaterial, Scene, Vertex};

let mesh = Mesh::new();
mesh.add_vertices([
    Vertex::pbr([0.0, 0.5, 0.0]).set(Vertex::UV0, [0.5, 1.0]),
    Vertex::pbr([-0.5, -0.5, 0.0]).set(Vertex::UV0, [0.0, 0.0]),
    Vertex::pbr([0.5, -0.5, 0.0]).set(Vertex::UV0, [1.0, 0.0]),
]);
let scene = Scene::new();
scene.add(&Model::new(mesh, PbrMaterial::new()))?;

scene.no_default_light();
# Ok(())
# }
```
