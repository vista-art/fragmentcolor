# Texture::get_image()

Read back the mip-0 contents of this texture as tightly-packed bytes in the texture's native format.

- On the web the call yields until the browser maps the copy. On native it blocks the thread that awaits it until the GPU finishes the copy, for at most 10 seconds, and fails after that, also where the call is async, in Rust, Swift and Kotlin. In the standard Python build the call holds the GIL meanwhile, so other Python threads wait too. The free-threaded build lets them run, though any garbage collection that starts before the call returns pauses them all until it does.
- For multi-layer textures, layers come first in the byte layout (layer-major).
- The texture must have `COPY_SRC` usage. Creation helpers like `create_storage_texture` enable it by default.
- GLES and WebGL2 can't copy a depth texture to a buffer, and reading one back there returns `TextureError::Readback`. So does a texture whose readback needs a buffer past the device's largest, `max_buffer_size`.
- A block-compressed texture, such as one loaded from a BC7 or ASTC KTX2 file, has no size per pixel, and reading it back is an `InvalidInput` error.
- Python returns the same bytes as a uint8 NumPy array shaped `(height, width, bytes per pixel)`, with a leading layer axis for array textures. A float format reads as floats through a view: `image.view(numpy.float16)` for `Rgba16Float`, the format an HDR file decodes into, and `image.view(numpy.float32)` for `Rgba32Float` and `R32Float`. A 32-bit integer format reads through `image.view(numpy.uint32)` for `R32Uint` and `Rgba32Uint`, and `image.view(numpy.int32)` for `R32Sint` and `Rgba32Sint`.
- In JavaScript, `getImage` first waits for the frames rendered before it to report their GPU errors and throws the first one, as [`Renderer::render`](https://fragmentcolor.org/api/core/renderer#render) describes.

## Example
```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{Renderer, TextureFormat};
let renderer = Renderer::new();
let texture = renderer.create_storage_texture(([64, 64], TextureFormat::Rgba)).await?;
texture.write(&vec![0; 64 * 64 * 4])?;

let bytes = texture.get_image().await?;
# assert_eq!(bytes.len(), 64 * 64 * 4);
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
