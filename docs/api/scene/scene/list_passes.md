# Scene::list_passes

Return a snapshot of every [`Pass`](https://fragmentcolor.org/api/core/pass)
in the scene, in render order. Each entry is an Arc-shared clone: when you
configure one (`load_previous`, `set_clear_color`, `set_viewport`,
`set_target`), you configure the pass the Scene renders. The returned `Vec` is
a snapshot, and passes you add afterwards don't appear in it.

Use it to combine a loaded scene with the rest of your frame. After
[`Scene::load`](https://fragmentcolor.org/api/scene/scene#load), walk the
passes and call `load_previous`, which makes the scene draw over what is
already there instead of clearing it. Then render the Scene next to your own
passes.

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

// Compose, don't clear: keep whatever the previous pass drew.
for p in scene.list_passes() {
    p.load_previous();
}
# Ok(())
# }
```
