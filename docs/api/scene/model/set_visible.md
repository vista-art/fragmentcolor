# Model::set_visible

Toggle the Model in or out of the next frame. The renderer skips hidden
Models, opaque or blended, and you don't have to rebuild the Pass. Hiding a
Model hides what its Material draws. The skip holds per shader and Mesh: a
shader that draws any of the pass's Models skips the hidden Model's Mesh,
unless a visible Model of the pass draws the same Mesh through the same
shader, as Models that share a Mesh and a Material do. A shader of your own
that draws none of the pass's Models, such as an outline, still draws the Mesh
when it reads no Model columns (`model_0` to `model_3`). One that reads them
makes `Renderer::render` return `MeshError::InvalidInstance`, which names the
columns it reads, whether the Model is hidden or not.

You'll see the change at the next `Renderer::render`, and it costs next to
nothing.

Typical uses:

- Hide whole sets of detail Models at a distance.
- Swap which part of a Scene renders between levels, without rebuilding the
  Scene.
- Hide editor gizmos, debug helpers, or selection highlights for a while.

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{Mesh, Model, PbrMaterial, Vertex};

let mesh = Mesh::new();
mesh.add_vertices([
    Vertex::pbr([0.0, 0.5, 0.0]),
    Vertex::pbr([-0.5, -0.5, 0.0]),
    Vertex::pbr([0.5, -0.5, 0.0]),
]);
let detail = Model::new(mesh, PbrMaterial::new());

// Far from the camera, hide the detail Model.
detail.set_visible(false);
// Closer again, show it.
detail.set_visible(true);
# Ok(())
# }
```
