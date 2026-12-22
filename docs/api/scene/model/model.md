# Model

A `Model` pairs a [Mesh](https://fragmentcolor.org/api/geometry/mesh) with a
[Material](https://fragmentcolor.org/api/scene/material) and adds a per-Model
4×4 transform. It's what you add to a `Pass` to render 3D content. The Mesh
holds the geometry and the Material the shading, while the Model places them
in the world.

Each `Model::new` takes ownership of the material it's given. Cloning the
material before passing it in is cheap: a clone shares the handle and copies
nothing. The per-Model transform is *not* a material uniform. The
renderer reads it at draw time and feeds it to the vertex stage as four
`vec4<f32>` instance attributes, `model_0` to `model_3`, the columns of a
`mat4x4<f32>`. The PBR shader reads them at locations 3 to 6.

Models that share a Material and a Mesh draw together. On every render, the
renderer packs the transforms of the visible `Opaque` and `Mask` Models with
the same Shader and Mesh into one instance buffer and draws them in one
instanced call. `Blend` Models draw one at a time, back to front, since
their order matters.

To draw many items with one Material, share the Mesh and the Material between their Models:

```text
template = PbrMaterial::new().base_color(...)
for each item:
  model = Model::new(item.mesh, template.clone())
  model.set_transform(item.matrix)
  pass.add(&model)
```

Each step runs as rarely as it can: one pipeline per shader, one set of bind
groups per pass and one draw per Mesh. To draw every Model in one call, give
them all the same `mesh.clone()`, which shares the handle. If you change a
transform after `pass.add(&model)`, you'll see it on the next render without
adding the Model again.

## Methods

| name           | what it does                                       |
| -------------- | -------------------------------------------------- |
| `new`          | construct a Model from a Mesh + Material          |
| `mesh`         | borrow the Mesh                                    |
| `material`     | borrow the Material                                |
| `transform`    | read the current 4×4 (column-major)                |
| `set_transform`| replace the 4×4                                    |
| `translate`    | pre-multiply by a world-space translation         |
| `rotate`       | post-multiply by a local-space axis-angle rotation |
| `scale`        | post-multiply by a local-space per-axis scale     |
| `visible`      | read whether the Model draws                       |
| `set_visible`  | show or hide the Model without removing it         |

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{Mesh, Model, PbrMaterial, Vertex};

let mesh = Mesh::new();
mesh.add_vertices([
    Vertex::pbr([0.0, 0.5, 0.0]).set(Vertex::UV0, [0.5, 1.0]),
    Vertex::pbr([-0.5, -0.5, 0.0]).set(Vertex::UV0, [0.0, 0.0]),
    Vertex::pbr([0.5, -0.5, 0.0]).set(Vertex::UV0, [1.0, 0.0]),
]);

let mat = PbrMaterial::new().base_color([0.3, 0.6, 1.0, 1.0])?;
let model = Model::new(mesh, mat);
model.translate([2.0, 0.0, 0.0])?;
model.scale([1.5, 1.5, 1.5])?;

# Ok(())
# }
```
