# Scene::new

Build an empty `Scene`. You don't need a `Renderer` yet, and there is nothing
to await. Its GPU resources are created when you first render it.

The first call to
[`Scene::add`](https://fragmentcolor.org/api/scene/scene#add) creates a
default [Pass](https://fragmentcolor.org/api/core/pass) and puts the object in
it. Multiple `SceneObjects` share that one Pass unless you explicitly add more
via [`Scene::add_pass`](https://fragmentcolor.org/api/scene/scene#add_pass).

A clone of a `Scene` is another handle to the same scene. What you change
through one shows in the other.

## Example

```rust
use fragmentcolor::Scene;

let scene = Scene::new();
// scene is empty; add Models / Cameras / Lights with `scene.add(...)`.
# let _ = scene;
```
