# Mesh::set_instance_count

Override how many instances to draw without providing per-instance attributes.

Use it when your instance data lives in a storage buffer that the vertex
shader indexes with `@builtin(instance_index)`, as in a compute simulation or
a large particle system.

The override is automatically cleared if you later call `add_instance` /
`add_instances` (those carry their own count) or `clear_instances`.

When the shader reads instance attributes, `Renderer.render` returns
`MeshError::InvalidInstance` for a count past the instances the mesh holds.

## Example

```rust
use fragmentcolor::Mesh;
let mut m = Mesh::new();
m.add_vertices([
    [-0.01, -0.01],
    [ 0.01, -0.01],
    [ 0.00,  0.01],
]);
// Draw one million instances, fetching per-particle data from a storage buffer.
m.set_instance_count(1_000_000);
```
