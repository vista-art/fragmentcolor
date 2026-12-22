# Renderer::read_storage

Round-trip the GPU-side bytes of a [`Shader`](https://fragmentcolor.org/api/core/shader)'s
storage binding back to the CPU. Submits any pending uploads, copies the
storage buffer into a pooled readback staging buffer, maps it, and returns
the bytes.

`binding` names a storage root, or a field or an item of one, as a
[`Shader::set`](https://fragmentcolor.org/api/core/shader#set) key does,
such as `"swarm.values[1]"`. A field or an item copies only the 4-byte words
that hold it and returns only its own bytes. A runtime-sized array reads back
at the length its buffer has, whichever shader set it.

This is the only way to observe what a compute pass *wrote* into a storage
binding. [`Shader::get`](https://fragmentcolor.org/api/core/shader) returns
what was last set on the CPU side, so GPU writes don't show up through it.
A [`Shader::set`](https://fragmentcolor.org/api/core/shader#set) on a field
or an item of the root uploads only the 4-byte words that hold it at the next
render that binds it, so the rest of the root keeps what a compute pass wrote
there. Setting one `f16` also writes the `f16` that shares its word, from the
shader's copy. When two Renderers draw one shader, each uploads only the sets
it hasn't taken yet and keeps what its own passes wrote. The whole root goes
up, over what the pass wrote, when raw bytes replace it, and when the render
creates the buffer or recreates it at a new size, as two shaders that declare
the root at different sizes make it do. A new length for a runtime-sized
array uploads its items alone, so the fields before the array keep what the
pass wrote. Two shaders that declare the root at the same size share one
buffer. The first render of either on a buffer the other created uploads each
field and item it ever set, except what newer bytes on a shared runtime-sized
array replaced.

`read_storage` returns a Promise in JS, is `async` in Swift and `suspend`
in Kotlin, and blocks until the bytes arrive in Python. Only the web yields
while it waits, until the browser maps the copy. On native the call blocks
the thread that awaits it until the GPU finishes the copy, for at most 10
seconds, and fails after that. In the standard Python build the call holds
the GIL meanwhile, so other Python threads wait too. The free-threaded
build lets them run, though any garbage collection that starts before the
call returns pauses them all until it does.

The result holds exactly as many bytes as the key spans, also for a key
of `f16` values, which can span 2 or 6 bytes and reads back as 2-byte
IEEE halves.

The bytes follow the shader's layout, little-endian. Each language reads
them as numbers its own way. Rust copies them with
`bytemuck::pod_collect_to_vec::<u8, f32>(&bytes)`, which never fails on
alignment, where `cast_slice` can. JavaScript views them as
`new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4)`,
and Python as `numpy.frombuffer(bytes, dtype=numpy.float32)`. Swift reads
`bytes.withUnsafeBytes { Array($0.bindMemory(to: Float.self)) }`, and
Kotlin `ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer()`.

Returns `RendererError::StorageBindingNotFound` when the shader declares
no storage root of that name, when no render pass has bound the root yet
(storage buffers are created on first bind), or when the last render bound
it at another size. A field the root doesn't have, or an item past the
array's end, throws the `ShaderError` that `Shader::set` throws for it.

In JavaScript, `readStorage` waits for the frames rendered before it to
report their GPU errors and throws the first one, as
[`Renderer::render`](https://fragmentcolor.org/api/core/renderer#render)
describes. An error throws only once, so when another call, such as the next
`render`, has already thrown it, `readStorage` returns the bytes the failed
frame left behind.

## Example

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
# let values = [1.0f32, 2.0, 3.0, 4.0].map(f32::to_le_bytes).concat();
# /*[js]
# const values = new Uint8Array(new Float32Array([1, 2, 3, 4]).buffer);
# */
# /*[python]
# import struct
# values = struct.pack("<4f", 1, 2, 3, 4)
# */
# /*[swift]
# import Foundation
# let values = [Float(1), 2, 3, 4].withUnsafeBytes { Data($0) }
# */
# /*[kotlin]
# val values = java.nio.ByteBuffer.allocate(16).order(java.nio.ByteOrder.LITTLE_ENDIAN)
#     .putFloat(1f).putFloat(2f).putFloat(3f).putFloat(4f).array()
# */
use fragmentcolor::{Pass, Renderer, Shader};

let renderer = Renderer::new();
let target = renderer.create_texture_target([16, 16]).await?;

let compute = Shader::new(
    r#"
    struct Swarm { gain: f32, values: array<f32> };
    @group(0) @binding(0) var<storage, read_write> swarm: Swarm;
    @compute @workgroup_size(1) fn main() {
        for (var i = 0u; i < arrayLength(&swarm.values); i++) {
            swarm.values[i] *= swarm.gain;
        }
    }
    "#,
)?;

// `values` holds the bytes of four floats, so the array takes four items.
compute.set("swarm.values", values)?;
compute.set("swarm.gain", 10.0)?;

let pass = Pass::compute("amplify");
pass.set_compute_dispatch(1, 1, 1);
pass.add_shader(&compute)?;
renderer.render(&pass, &target)?;

let bytes = renderer.read_storage(&compute, "swarm").await?;
let second = renderer.read_storage(&compute, "swarm.values[1]").await?;
# assert_eq!(bytes.len(), 20);
# let floats: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
# assert_eq!(floats, [10.0, 10.0, 20.0, 30.0, 40.0]);
# let second: Vec<f32> = bytemuck::pod_collect_to_vec(&second);
# assert_eq!(second, [20.0]);
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
