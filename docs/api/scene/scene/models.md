# Scene::models

Return a snapshot of every [`Model`](https://fragmentcolor.org/api/scene/model)
added to this Scene via [`Scene::add`](https://fragmentcolor.org/api/scene/scene#add),
including Models the loader instantiated from glTF `mesh` nodes.

Each entry is an Arc-shared clone of the original handle. When you change one
(`set_visible`, `translate`, `set_transform`, …), you'll see it at the next
render. The returned `Vec` is a snapshot, and Models you add afterwards don't
appear in it.

Order: insertion order. Loader-produced Models appear in glTF node-walk
order; user-added Models appear after.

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
let model = Model::new(mesh, PbrMaterial::new());

let scene = Scene::new();
scene.add(&model)?;

// LOD switch: hide every model the user just loaded, based on a
// camera-distance heuristic the caller computes elsewhere.
for m in scene.models() {
    m.set_visible(false);
}
# Ok(())
# }
```
