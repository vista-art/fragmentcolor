# Scene::no_defaults

Turn off both default-Camera and default-Light injection. By default a Scene
carrying Models but no Camera or Light injects a stock perspective camera and
a white directional light at first render, which gives a first scene something
to show. When you drive `view_proj` and the lights yourself, call
`no_defaults` to leave the pass graph exactly as you built it.

To turn off only one of them, use
[`no_default_camera`](https://fragmentcolor.org/api/scene/scene#no_default_camera)
or
[`no_default_light`](https://fragmentcolor.org/api/scene/scene#no_default_light).
To keep injection on but swap the stock values for your own, use
[`set_default_camera`](https://fragmentcolor.org/api/scene/scene#set_default_camera)
and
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

// The host overrides every uniform, so suppress FC's stock camera + light.
scene.no_defaults();
for p in scene.list_passes() {
    p.load_previous();
}
# Ok(())
# }
```
