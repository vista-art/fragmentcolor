# Renderer::create_texture

Create a [Texture](https://fragmentcolor.org/api/texture/texture) from bytes, a file path, a URL, a KTX2 container, or a pre-built [Mipmap](https://fragmentcolor.org/api/texture/mipmap).

## Raw pixels or an encoded image

When you pass a `size`, the bytes are treated as raw pixels in the chosen format. Without a size, the bytes (or the file/URL contents) are decoded as PNG, JPEG, BMP, HDR, etc. A size applies to bytes only: a path, a URL, a KTX2 file and a `Mipmap` carry their own, so a size with one is an `InvalidInput` error, raised before any file read or fetch. An empty byte list, path or URL holds nothing to read, and is an `InvalidInput` error too.

## Invalid sizes

A size with a side of zero, or one past the device's limits, is an error that reaches no GPU call. So is an image larger than the device takes, which is checked from its header before the pixels decode. Each language reports it in its own form:

- **Rust:** `TextureError::InvalidInput` inside `RendererError::TextureError`.
- **JavaScript:** a thrown `Error` named `InvalidInputError`.
- **Python:** `InvalidInputError`, a `FragmentColorError`.
- **Swift:** `FragmentColorError`.
- **Kotlin:** `FragmentColorException`.

## Where decoding runs

Decode and mipmap generation run on a background worker on native platforms. On the web they run inline on the caller's thread; move heavy decode into a Web Worker if you need parallelism.

## Per-language shapes

- **Rust:** `create_texture(input)`. `input` accepts bare bytes, `(bytes, [w, h])`, `(bytes, format)`, `(bytes, options)`, a path or a URL string, alone or as `(path, format)` or `(path, options)`, a `Texture`, a `Mipmap`, alone or as `(chain, options)`, or a KTX2 input. A string that starts with `http://` or `https://` is a URL; any other string is a path.
- **JS:** `await renderer.createTexture(input, options?)`. `input` is `Uint8Array` / `ArrayBuffer` / URL string / CSS selector / `HTMLImageElement` / `HTMLCanvasElement` / `OffscreenCanvas` / `ImageData` / a `Texture` / a `Mipmap`. `options` is `{ size?, format?, mipmaps?, sampler?, usage? }`; when `size` is set, `input` is read as raw pixel bytes. `ImageData` and canvases bring their own size and RGBA pixels, so their options may repeat that size and pick an 8-bit RGBA or BGRA format, and anything else throws. The options object takes the size under `size`, and a `width` or `height` beside another option throws. A `Texture` keeps the options it was created with, so options beside one throw an `InvalidInputError`.
- **Python:** `renderer.create_texture(input, size=None, format=None, mipmaps=None, sampler=None, usage=None)`. `input` is `bytes` / `bytearray` / `memoryview` / a list or tuple of ints / a path or URL `str` / `os.PathLike` / uint8 numpy `ndarray[H, W, C]` / `Texture` / `Mipmap`. Numpy arrays fill in `size` for you, and a `size` that differs from the array's raises `InvalidInputError`, as does any keyword beside a `Texture`, which keeps the options it was created with. An array is raw bytes in the named format: one whose channels match the format's bytes per pixel uploads as it is, such as an `(H, W)` array as `R8Unorm` or a 4-channel array as `Bgra8Unorm` with no swap, and one with 1 or 3 channels gains an opaque alpha for an 8-bit RGBA or BGRA format. Any other shape raises `InvalidInputError`.
- **Swift / Kotlin:** `try await renderer.createTexture(bytes)`, `createTexture(bytes, format)`, `createTexture(bytes, [w, h])`, `createTexture(bytes, size)`, `createTexture(bytes, options)`, `createTexture(path)`, `createTexture(path, format)`, `createTexture(path, options)`, `createTexture(chain)` or `createTexture(chain, options)`. Bytes are `Data`, `[UInt8]` or `[Int]` in Swift and `ByteArray` or `List<Int>` in Kotlin, in every bytes form, and an `Int` outside 0 to 255 throws. The bytes forms without `options` also take an optional `usage`.

## How the discriminator works

| Form | Treatment |
|------|-----------|
| `bytes` (no size) | Encoded image; decoded internally (PNG, JPEG, BMP, HDR, etc.). |
| `(bytes, size)` / options with `size` set | Raw pixel bytes; exactly `bpp(format) * width * height * depth` long, no decode, and any other length is an `InvalidInput` error. The default `Rgba` format uploads them as linear `Rgba8Unorm`. |
| `(bytes, format)` / options with `format` set | Encoded image reinterpreted as `format` (e.g. `Rgba8Unorm` for normal-map data, `R16Unorm` for 16-bit grayscale, `Rgba32Float` for full float precision). |
| `path` / `URL` | File or HTTP fetch, then decoded. A size with it is an error. |
| `Mipmap` | Pre-built CPU mip chain; GPU-only upload, in the format it was built in. Build via [Mipmap::build](https://fragmentcolor.org/api/texture/mipmap#build) on a worker thread. A `format` option may pick that format's sRGB twin, which reads the same bytes, and any other format is an `InvalidInput` error that names `create_texture`. |
| `Texture` | Returned as it is. It keeps the options it was created with, so any option beside it is an `InvalidInput` error that names the call. |
| `Ktx2Bytes` / `Ktx2Path` / `Ktx2Url` | KTX2 container (BC / ETC2 / ASTC / uncompressed), found by its identifier in plain bytes or a plain path too; the file's declared format and pre-baked mip chain win. A `format` option may pick that format's sRGB twin, which reads the same bytes, and any other format is an `InvalidInput` error that names `create_texture`. |

## Mipmaps

A full mipmap chain is generated by default (`options.mipmaps = true`), for source images and for raw bytes in a color format, `Rgba16Float` or `Rgba32Float`. Set to `false` to skip the CPU work for textures that won't be sampled at distance, and for any texture you update in parts with `write_region`, which refuses a partial write into a chain. Raw bytes upload as given at level 0, and the levels below it are resampled from them. An integer format or `R32Float` takes its raw bytes as one level, with no chain.

## HDR images

An HDR image decodes into `Rgba16Float`. A value past the half float range saturates at 65504, or -65504, and never becomes infinity, the way Three.js converts it. An explicit `Rgba32Float` keeps the full range, and a linear sampler filters it where the device has `FLOAT32_FILTERABLE`. Every mip level of a float texture averages the f32 values of the level above it with a box filter, so values below 0 and above 1 keep their size at every level. For `Rgba16Float` those are the values before the level is stored as half floats, and only storing a level saturates it.

## Channel order and formats

A decoded image, an `ImageData` or a canvas holds RGBA by definition, so it uploads into `Bgra8Unorm` blue first and its colors sample right. Every path that takes an `ImageData` or a canvas does this: `createTexture`, the Material texture setters, `Texture.write` and `writeRegion`, `Mipmap.build` and the `createStorageTexture` seed. Raw bytes, a NumPy array among them, are texels in the named format and upload as given, never swapped.

A decoded image fills the 8-bit and 16-bit color formats and `Rgba16Float` or `Rgba32Float`. Any other format, such as `Rgba32Uint`, `R32Uint`, `R32Float` or `Depth32Float`, is an `InvalidInput` error: pass raw bytes with a size for an integer or `R32Float` texture, and draw into a depth texture.

## Usage flags

`options.usage` adds `TextureUsage` flags to the `TEXTURE_BINDING | COPY_DST` every texture made from data has, such as `COPY_SRC` to read it back. A bit outside the five `TextureUsage` flags is an `InvalidInput` error.

## Example

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
# let image = std::fs::read("examples/assets/logo.png")?;
# /*[js]
# const image = new Uint8Array(await (await fetch("/healthcheck/public/favicon.png")).arrayBuffer());
# */
# /*[python]
# image = open("examples/assets/logo.png", "rb").read()
# */
# /*[swift]
# import Foundation
# let image = try Data(contentsOf: URL(fileURLWithPath: "examples/assets/logo.png"))
# */
# /*[kotlin]
# val image = java.io.File("examples/assets/logo.png").readBytes()
# */
use fragmentcolor::Renderer;
let renderer = Renderer::new();
let tex = renderer.create_texture(&image).await?;
# _ = tex.size();
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
