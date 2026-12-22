# Vertex::create_instance

Create an `Instance` that inherits this vertex's attributes. Use it when an
instance mostly matches a vertex you already have, then call `set` on the
result to change the rest.

## Example

```rust
use fragmentcolor::Vertex;
let v = Vertex::new([0.0, 0.0]);
let inst = v.create_instance();
# _ = inst;
```
