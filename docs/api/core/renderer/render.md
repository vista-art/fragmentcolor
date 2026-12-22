# Renderer::render(renderable, target)

Renders the given object to the given [Target](https://fragmentcolor.org/api/targets/target).

`renderable` can be a `Shader`, a `Pass`, a `Mesh`, a `Scene`, or any iterable of `Pass` (`Vec<Pass>`, `&[Pass]`, `&[&Pass]`). Passes in an iterable render in order, each after the passes it [requires](https://fragmentcolor.org/api/core/pass#require). A render runs each pass once, at the first place a list, a `Scene` or a `require` puts it. With `b.require(&a)`, the calls `render(&vec![a, b])`, `render(&vec![b])` and `render(&b)` all run `a`, then `b`.

## Meshes

A shader that reads `@location` vertex inputs needs a mesh. Without one, `render` returns `ShaderError::InvalidKey` naming the input. The inputs are the `@location` arguments of the vertex entry point and the `@location` members of its struct arguments, and each one reads the mesh attribute of its own name. An input past `max_vertex_attributes` returns `RendererError::LimitError` instead, because the checks on the shader and its textures come first.

Each mesh a shader draws is checked against the device, and a mesh past one of its limits returns `RendererError::LimitError`, as a shader does: a vertex or instance stride past `max_vertex_buffer_array_stride`, and mesh data that needs a buffer past `max_buffer_size`. Its `item` names the stride or the buffer. WebGL2 takes strides up to 255 bytes.

A mesh draws with every `Renderer` that renders it, each from buffers of its own. These checks, and the mesh's own, apply only to the meshes the frame draws: the mesh of a hidden `Model`, or of a `Model` in another pass, isn't checked.

## A mesh on its own

`render(mesh)` draws the mesh with a shader of its own, built from its first vertex. That shader reads `position`, and `color` when the first vertex sets it as four numbers.

It checks the mesh again on every render that draws it after the mesh changed, a render of a pass that requires the mesh included, and adds nothing that vertices must hold for the mesh's other shaders. The types it gives plain numbers stay for as long as the mesh lives, as any shader's do: once it reads `color` as four floats, a shader that reads `color` as `vec4<u32>` fails to attach with `ShaderError::AttributeConflict`.

A mesh it refuses returns the error an attach would, such as `ShaderError::AttributeMismatch` for a vertex without `color`, where a shader the mesh is attached to returns `MeshError::InvalidVertex`. It draws only what its check saw, and a mesh that another thread keeps changing through each of its tries returns `MeshError::Busy`.

## Shader and texture checks

Before it takes a frame, `render` checks each shader against the device and each texture uniform against its slot. Every language returns these errors from the call that caused them, the web included, each with its fields:

- `RendererError::LimitError` for a group, binding, binding count, buffer size or workgroup past the device's limits, or a vertex input at a location past `max_vertex_attributes`.
- `RendererError::FeatureError` for a feature the device lacks.
- `RendererError::BindingError` for a texture uniform that was never set, or whose texture its slot can't take.
- `RendererError::EntryError` for a render shader without its vertex or fragment entry point.

An unset PBR map slot binds its 1x1 default instead of failing, when the slot takes a 2D float texture. A texture `unregister_texture` removed, or one from another `Renderer`, returns `RendererError::TextureNotFoundError`, in a PBR map slot too. The [Shader](https://fragmentcolor.org/api/core/shader) page lists the checks and each language's form of these errors.

## Targets

A `Renderer` draws only into the targets it created. A target from another `Renderer` returns `RendererError::ForeignTarget`, unless every pass is a compute pass, which draws into no target, and a pass target or texture uniform from another `Renderer` returns `RendererError::TextureNotFoundError`.

A `Material` map set from bytes, a path, a URL or a `Mipmap` belongs to no `Renderer`: each one draws it from a copy of its own. These checks come before `render` uploads a map, and a refused render changes nothing. A `Renderer` that has opened no device yet returns `RendererError::NoContext` for a target without an owner.

Each pass is checked against what it draws into before it records. It needs:

- a [depth target](https://fragmentcolor.org/api/core/pass#set_depth_target) of the color attachment's size and sample count
- shader outputs and blending that the [target](https://fragmentcolor.org/api/core/pass#set_target)'s format takes
- a [viewport](https://fragmentcolor.org/api/core/pass#set_viewport) and a [compute dispatch](https://fragmentcolor.org/api/core/pass#set_compute_dispatch) that the device takes
- no texture that the pass both writes and reads

A render pass can't bind a texture it draws into, and no pass can read a texture one of its bindings writes. A compute dispatch that samples a texture and stores into it returns `PassError::TextureConflict` too.

## Hidden windows

A window that is hidden or minimized has no frame to draw on. `render` then returns `RendererError::SurfaceError(SurfaceError::Occluded)`, which Python raises as `OccludedSurfaceError`, a `FragmentColorError`, Swift throws as `FragmentColorError.OccludedSurface` and Kotlin as `FragmentColorException.OccludedSurface`. Skip that frame and draw the next one.

## Opening the device

A `Renderer` opens its device when it creates its first target or texture, when it reads storage, or when `load` uploads a `Material` map. `render` never opens it. On a `Renderer` with no device it returns `RendererError::NoContext`, or `RendererError::ForeignTarget` when a pass draws into a target another `Renderer` made.

A program that only computes creates a small target first, such as `create_texture_target([1, 1])`, and passes it to each `render`. A render whose passes are all compute passes draws into no target and takes no frame from it.

## GPU errors

`render` also returns what the GPU rejects. When a pipeline fails to build or a frame's commands fail, it returns a [DeviceError](https://fragmentcolor.org/api/errors#deviceerror), `RendererError::DeviceError` in Rust.

Its `kind` tells validation errors, internal errors such as a shader the backend compiler refuses, and running out of memory apart. Its `label` names the step that failed: a render, compute or light binning pipeline, the frame, or a bind group or texture view inside the frame. When one error causes another, `render` returns the first. In Rust, Python, Swift and Kotlin, a pipeline that failed is never kept, and the next frame builds it again and returns the same error.

## What a failed frame shows

A frame that fails is still presented. wgpu clears an image that no valid command drew into, and after a GPU error you usually see a cleared frame.

`render` records every pass before it submits any. On macOS and iOS the commands end after a compute pass whose shader binds a storage texture with atomic access, and `render` waits for the GPU to finish them before the rest go. A readback, a later pass and the next `render` all see the pass's counts. A GPU error in a pass after that point leaves what the earlier passes drew on the image.

These fail before `render` takes a frame, and the window keeps its last image:

- a shader without its mesh
- an instance count past the mesh's instances
- a mesh the device's limits or its own checks refuse
- a shader or texture the device checks refuse
- a target from another `Renderer`
- a pass target that is missing
- a viewport past the device's 2D limit
- a pass whose own target or compute dispatch fails its checks

## Renders on several threads

Renders on one `Renderer` take turns, since they share its uniform and texture pools: a render that another thread starts waits for the one before it to submit. On native a `Renderer` keeps at most two renders on the GPU, and the third waits for the oldest to finish before it plans. After 10 seconds of that wait it returns an error.

## A lost device

A device can be lost, when the driver resets or the GPU goes away. From then on:

- `render` and `read_storage` return a `DeviceError` whose `detail` says why
- a texture readback returns `TextureError::Readback` with the same cause
- a call that creates a target or texture returns `InitializationError::DeviceError`, which `create_texture` and `create_storage_texture` wrap in `RendererError::InitializationError`

The other languages raise that last one as the base `FragmentColorError`, `Other` in Swift and Kotlin. The `Renderer` and what it made stay lost. A new `Renderer` opens a new device, and shaders and passes render on it into the targets and textures it creates.

## GPU errors on the web

JavaScript gets the GPU's errors late, because WebGPU reports them after `render` has returned. Each error logs a `console.error` when it lands, and the next `render` still throws the first one, as an `Error` named `DeviceError`, with `kind`, `label` and `detail` properties, before doing any work. The label names a render, compute or light binning pipeline, or the frame.

`load`, `readTexture`, `readStorage`, and `getImage` on a `Texture` or `TextureTarget` wait for the frames before them to report, and throw a frame's error even when you call them right after it. A call that waits throws only the error of a frame rendered before it began: the error of a frame rendered while it waits, even one rendered in the same task right after the call, stays for the next call. Only the first error to land throws, and only once; the ones that land after it, before a call takes it, only log.

A pipeline that failed stays in the cache until its error lands, and a frame that draws with it before then reports a frame error. Once the error lands, the pipeline leaves the cache. In a loop that renders each frame, the next `render` throws the error before doing any work, and the one after it builds the pipeline again and reports the same error.

## Example

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {

use fragmentcolor::{Renderer, Shader};

let renderer = Renderer::new();
let target = renderer.create_texture_target([10, 10]).await?;
let shader = Shader::default();

renderer.render(&shader, &target)?;

# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
