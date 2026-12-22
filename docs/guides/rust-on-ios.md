# Guide: Rust on iOS

A Rust app on iOS uses the same `Renderer` as a Rust app on the desktop, and draws through Metal. It needs no Cargo feature to compute or render headless. Below you'll build a Rust library that an Xcode app links, compute without a view, and draw into a view of your own.

## Build a static library

Xcode links Rust as a static library. Set the crate type, and build for the device and for the simulator:

```toml
[lib]
crate-type = ["staticlib"]

[dependencies]
fragmentcolor = "0.12"
pollster = "0.4"
```

```bash
IPHONEOS_DEPLOYMENT_TARGET=16.0 cargo build --release --target aarch64-apple-ios
IPHONEOS_DEPLOYMENT_TARGET=16.0 cargo build --release --target aarch64-apple-ios-sim
```

FragmentColor's own iOS builds target iOS 16. Texture atomics need iOS 17 at run time: on iOS 16, `render` refuses a shader that uses them with `RendererError::FeatureError`.

On iOS and Android the crate also builds the uniffi layer that its Swift and Kotlin bindings call. A Rust app links it and never calls it.

## Compute without a view

The first target a `Renderer` creates opens its device, and a 1x1 `TextureTarget` is enough for compute. A render whose passes are all compute passes draws into no target.

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{Pass, Renderer, Shader};

let renderer = Renderer::new();
let target = renderer.create_texture_target([1, 1]).await?;

let shader = Shader::new(
    r#"
    @group(0) @binding(0) var<storage, read_write> values: array<f32, 4>;

    @compute @workgroup_size(4)
    fn main(@builtin(global_invocation_id) id: vec3<u32>) {
        values[id.x] = f32(id.x) * 2.0;
    }
    "#,
)?;
let pass = Pass::compute("double");
pass.set_compute_dispatch(1, 1, 1);
pass.add_shader(&shader)?;
renderer.render(&pass, &target)?;

let bytes = renderer.read_storage(&shader, "values").await?;
# let values: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
# assert_eq!(values, [0.0, 2.0, 4.0, 6.0]);
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```

## Draw into a view

`Renderer::create_target` takes a window that implements raw-window-handle's `HasWindowHandle` and `HasDisplayHandle`, plus FragmentColor's `HasDisplaySize`. FragmentColor implements `HasDisplaySize` for a winit `Window` only on the desktop, so on iOS wrap the window, or the `UIView` you draw into, in a type of your own that forwards the two handle traits and returns the view's size in pixels from `size()`. Call `create_target` on the main thread, since wgpu reads the view's layer through UIKit, and wait for it there with `pollster::block_on`. The Swift binding's `createTarget(metalLayerPtr:)` wraps a `CAMetalLayer` for Swift, and a Rust app doesn't need it.

## Calls that block

These calls can hold their thread on native, iOS included:

- `render` uploads the `Material` maps the `Renderer` lacks before the first frame that draws them. Await `Renderer::load` on the renderable beforehand to keep that out of a frame.
- `read_storage`, `read_texture` and `get_image` wait until the GPU finishes the copy, for at most 10 seconds.
- `render` waits for the oldest frame to finish once two are already on the GPU.
- On iOS and macOS, `render` waits for each compute pass that writes texture atomics to finish on the GPU, for at most 10 seconds, before it submits the passes after it.

Keep the readbacks off the main thread, or read every few frames, so the view keeps drawing while the GPU catches up.
