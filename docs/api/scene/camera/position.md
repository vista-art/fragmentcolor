# Camera::position

Read the world-space eye position as `[x, y, z]`. This is the value set by
the most recent [`look_at`](https://fragmentcolor.org/api/scene/camera#look_at)
call, or `[0, 0, 0]` if the camera has only been constructed (the default
view is identity, with the eye at the origin).

A shader that needs the eye position, for specular highlights, fresnel or
parallax, reads it from the `camera.position` uniform.
[`Pass::add`](https://fragmentcolor.org/api/core/pass#add) fills that uniform
when you add the Camera.

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::Camera;

let camera = Camera::perspective(1.047, 16.0 / 9.0, 0.1, 100.0)?
    .look_at([3.0, 2.0, 8.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0])?;

let eye = camera.position();
# assert_eq!(eye, [3.0, 2.0, 8.0]);
# Ok(())
# }
```
