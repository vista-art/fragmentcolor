# Shader::set(key: string, value: any)

Sets the value of the uniform identified by the given key.

If the key does not exist or the value format is incorrect, the `set` method throws an exception. The shader remains valid, and if the exception is caught, the shader can still be used with the renderer.

`set` never waits for a draw. When another thread holds the shader's storage, the value is queued and applied before the next draw. A texture can wait a moment while another thread binds a texture to the same shader, or while the renderer applies the shader's queued values, so the latest one wins. A bad value that can't be checked right away is dropped later with a logged warning instead of throwing.

The uniform's declared WGSL type decides how the value is read, so a call behaves the same in every language:

- A number fits an `f32`, `f16`, `i32`, or `u32` uniform. Integer uniforms take whole numbers in range. A float uniform rounds the number to its type, so an `f16` one keeps the nearest `f16`, and NaN, infinities and numbers past the type's range throw.
- A vector takes exactly as many numbers as it has components. A `mat2x2`, `mat3x3`, or `mat4x4` takes 4, 9, or 16.
- A `Texture` created by a `Renderer` binds to a texture uniform, a `texture_external` one included.
- Raw bytes fill any key with a fixed size, in the layout the GPU reads: a whole uniform, storage-buffer or push-constant root, or a field or an item of one. Pass a byte slice in Rust, a `Uint8Array` in JavaScript, `bytes` (or a `bytearray` or `memoryview`) in Python, `Data` in Swift, or a `ByteArray` in Kotlin. The byte count must equal the key's size, and any other length throws. The key keeps its declared type, so a later `set` or `get` with numbers works as before.
- Raw bytes also give a runtime-sized storage array, `array<T>`, its length. Pass whole items to the root, or to the array inside it, as in `"swarm.values"`. 64 bytes hold four items of an `array<vec4<f32>>`. A partial item throws, and so does an empty array, since WebGPU binds one item at least. An item key such as `"swarm.values[3]"` reaches the items the array holds and never makes it longer.

Setting a field or an item of a storage root uploads only its bytes at the next render that binds the root, so the rest of the root keeps what a compute pass wrote there. Several Renderers can draw one shader: each uploads only the sets it hasn't taken yet and keeps what its own passes wrote. Uploads cover whole 4-byte words, so setting one `f16` also writes the `f16` that shares its word, from the shader's copy. Raw bytes on a field upload only that field, raw bytes on the root upload all of it, and so does a render that creates the root's buffer. Raw bytes on a runtime-sized array upload every item, and the fields before it keep what a compute pass wrote, at a new length too.

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{Renderer, Shader};
let r = Renderer::new();
let shader = Shader::new(r#"
enable f16;
@group(0) @binding(0) var<uniform> resolution: vec2<f32>;
@group(0) @binding(1) var<uniform> gain: f16;

struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
  var p = array<vec2<f32>, 3>(vec2<f32>(-1.,-1.), vec2<f32>(3.,-1.), vec2<f32>(-1.,3.));
  var out: VOut;
  out.pos = vec4<f32>(p[i], 0., 1.);
  return out;
}
@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(f32(gain), 0., 0., 1.); }
"#)?;

// Set scalars/vectors on declared uniforms
shader.set("resolution", [800.0, 600.0])?;
shader.set("gain", 0.5)?;
# Ok(())
# }
```
