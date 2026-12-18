# TextureTarget::get_image()

Returns the current contents of the target as a byte array in RGBA8 format.

Rows run from top to bottom with no padding, so the pixel at `(x, y)` starts at byte `(y * width + x) * 4`.

Python returns a NumPy array of shape `(height, width, 4)`, indexed `image[y, x]`. That is the layout `Renderer.create_texture` reads, so `renderer.create_texture(target.get_image())` uploads the same image.

On the web `get_image` yields until the browser maps the copy. On native it blocks the thread that awaits it until the GPU finishes the copy, for at most 10 seconds, and fails after that. In the standard Python build the call holds the GIL meanwhile, so other Python threads wait too. The free-threaded build lets them run, though any garbage collection that starts before the call returns pauses them all until it does.

A readback that fails or times out, or that needs a buffer past the device's largest, returns an error: a thrown `Error` named `FragmentColorError` in JavaScript, a `FragmentColorError` in Python and Swift, and a `FragmentColorException` in Kotlin.

In JavaScript, `getImage` also throws the GPU error of a frame rendered before it. It waits for that frame to report first, so a call right after a failed `render` throws, as [`Renderer::render`](https://fragmentcolor.org/api/core/renderer#render) describes.

## Example

```rust
use fragmentcolor::{Renderer, Target, Shader};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {

let renderer = Renderer::new();
let target = renderer.create_texture_target([16, 16]).await?;
renderer.render(&Shader::default(), &target)?;

let image = target.get_image().await?;

# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
