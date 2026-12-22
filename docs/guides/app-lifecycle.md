# Guide: The app lifecycle

FragmentColor runs GPU work only for the calls your app makes. On native one worker thread decodes and uploads textures for the calls that create or load them, and each call waits for it. FragmentColor keeps no timer or loop. You decide when the GPU works and when it rests, in your app's lifecycle handler.

## Leaving the foreground

iOS refuses GPU work from an app in the background, and Android destroys the surface a window target draws on. When the app leaves the foreground, stop calling `render`, the `create_*` calls and the readbacks. The GPU still has to finish the work you gave it, and you should wait for that before the app goes. A readback, such as `get_image` on a `TextureTarget` or `read_storage` on one small key, returns once the GPU has finished every frame submitted before it. A window target can't be read back: its `get_image` returns `TextureError::Readback` at once and waits for nothing, so an app that draws only into a window reads a small key or texture instead.

## A hidden window

A window that is hidden or minimized has no frame to draw on. On macOS `render` then returns `RendererError::SurfaceError(SurfaceError::Occluded)`. On iOS the frame fails with `SurfaceError::Timeout`, and on Vulkan, Android included, with `Timeout`, or with `Outdated` or `Lost` once the one retry FragmentColor makes has failed too. Skip the frame on `Occluded` or `Timeout` and draw the next one. A surface that stays `Outdated` or `Lost` needs a new target.

## Coming back

On Android, create a new target for the new surface. A device can be lost while the app is away, when the system reclaims the GPU or the driver resets. The first render or readback that runs into the loss fails, and from then on every call fails, a create call with `InitializationError::DeviceError`. When a render fails, call `create_texture_target` with a small size to tell a lost device from a frame that failed. Until a render or readback runs into the loss, a create call succeeds. Drop the lost `Renderer` with everything it made, and build them again on a new one.

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{InitializationError, Renderer, RendererError, Shader, SurfaceError, Target};

let mut renderer = Renderer::new();
let target = renderer.create_texture_target([64, 64]).await?;
let shader = Shader::default();

// A frame in the foreground.
match renderer.render(&shader, &target) {
    Ok(()) => {}
    // A hidden window: skip this frame and draw the next one.
    Err(RendererError::SurfaceError(SurfaceError::Occluded | SurfaceError::Timeout)) => {}
    // A lost device refuses even a 1x1 target. Build everything again on a new Renderer.
    Err(error) => match renderer.create_texture_target([1, 1]).await {
        Err(InitializationError::DeviceError(_)) => renderer = Renderer::new(),
        _ => return Err(error.into()),
    },
}

// Leaving the foreground: this returns once the GPU has finished the frame above.
target.get_image().await?;
# let _ = renderer;
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
