# Camera::set_aspect

Update the camera's aspect ratio (width / height) in place. Every shader the
Camera reaches gets the new projection, and so does the renderer when it sorts
transparent Models. You don't have to create the Camera again.

Call it from your window's resize handler, as
`camera.set_aspect(width as f32 / height as f32)`, to keep the next frame free
of distortion.

Returns a handle to the same Camera for chaining. An aspect of 0, NaN or
infinity returns `Err(CameraError::Aspect)` and leaves the projection as it
was. A minimized window reports a width or height of 0. Skip the call until
the window has an area again.

Behavior by projection kind:

- **Perspective**: rebuilds from `fovy_radians / near / far` with the
  new aspect. The vertical FOV is preserved, horizontal grows or
  shrinks.
- **Orthographic**: keeps the current vertical extent and rescales the
  horizontal extents so `(right - left) / (top - bottom)` matches the
  new aspect, centered on the existing horizontal midpoint. The frustum
  height stays put; the width tracks the window.

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::Camera;

let camera = Camera::perspective(1.047, 1.0, 0.1, 100.0)?;

// Window resize: 1920×1080 → wide-screen aspect.
camera.set_aspect(1920.0 / 1080.0)?;
# Ok(())
# }
```
