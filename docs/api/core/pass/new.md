# Pass::new(name: &str) -> Self

Creates a new render Pass.

The name is required. You'll see it as the pass's label in graphics debuggers,
and you can look the pass up by it with
[`Scene::find_pass`](https://fragmentcolor.org/api/scene/scene#find_pass).

## Example

```rust
use fragmentcolor::Pass;

let pass = Pass::new("first pass");

# _ = pass;
```
