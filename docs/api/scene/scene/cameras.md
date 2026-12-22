# Scene::cameras

Return a snapshot of every [`Camera`](https://fragmentcolor.org/api/scene/camera)
added to this Scene via [`Scene::add`](https://fragmentcolor.org/api/scene/scene#add),
including Cameras the loader instantiated from glTF `camera` nodes
(unless you skipped them via the camera filter on
[`Scene::load`](https://fragmentcolor.org/api/scene/scene#load)).

Each entry is an Arc-shared clone of the original handle.
`camera.look_at(...)` / `camera.set_aspect(...)` on a returned handle works as
it does on the handle you added: every shader the Camera reaches follows.

If you never add a Camera, the default one appears in this list after the
first render. To move it, take `scene.cameras().first()` and call `look_at` on
it.

## Example

```rust,no_run
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::Scene;

let scene = Scene::load("path/to/model.glb")?;

// Animate every camera the glTF shipped per frame instead of supplying
// our own. Most scenes carry a single camera, so the loop body usually
// runs once.
for camera in scene.cameras() {
    camera.look_at([0.0, 1.5, 4.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0])?;
    camera.set_aspect(16.0 / 9.0)?;
}
# Ok(())
# }
```
