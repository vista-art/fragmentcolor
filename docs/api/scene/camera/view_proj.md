# Camera::view_proj

Read the combined `proj * view` matrix as its four columns of four numbers,
the `[[f32; 4]; 4]` Rust returns, and four lists of four in every other
language (four `Float32Array`s in JavaScript). The columns match WGSL's
`mat4x4<f32>` storage. If you need direct control, pass the result to
`Shader::set` as `camera.view_proj`. Otherwise add the Camera with
[`Pass::add`](https://fragmentcolor.org/api/core/pass#add), which fills
`camera.view_proj` and `camera.position` on every Material of the pass and
keeps them in sync.

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::Camera;

let camera = Camera::perspective(1.047, 16.0 / 9.0, 0.1, 100.0)?
    .look_at([0.0, 0.0, 5.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0])?;

let view_proj = camera.view_proj();
# // Column 3 (translation) reflects the eye offset baked into the view matrix.
# assert!(view_proj[3][2] != 0.0);
# let _view_proj = view_proj;
# Ok(())
# }
```
