# Guide: The app lifecycle

FragmentColor runs GPU work only inside the calls your app makes. It keeps no thread, timer or loop of its own, so your app's lifecycle handler decides when the GPU works and when it rests.

## Leaving the foreground

iOS refuses GPU work from an app in the background, and Android destroys the surface a window target draws on. When the app leaves the foreground, stop calling `render`, the `create_*` calls and the readbacks. Work the GPU already took keeps running, so wait for it before the app goes: a readback, such as `get_image` on a target or `read_storage` on one small key, returns once the GPU has finished every frame submitted before it.

## A hidden window

A window that is hidden or minimized has no frame to draw on. `render` then returns `RendererError::SurfaceError(SurfaceError::Occluded)`. Skip that frame and draw the next one.

## Coming back

On Android, create a new target for the new surface. A device can be lost while the app is away, when the system reclaims the GPU or the driver resets. A lost device makes every later call fail, and a create call returns `InitializationError::DeviceError`, so one small `create_texture_target` tells a lost device from a frame that failed. Drop that `Renderer` with everything it made, and build them again on a new one.

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{InitializationError, Renderer, RendererError, Shader, SurfaceError, Target};

let mut renderer = Renderer::new();
let target = renderer.create_texture_target([64, 64]).await?;
let shader = Shader::default();

// A frame in the foreground.
match renderer.render(&shader, &target) {
    Err(RendererError::SurfaceError(SurfaceError::Occluded)) => {}
    frame => frame?,
}

// Leaving the foreground: this returns once the GPU has finished the frame above.
target.get_image().await?;

// Back in the foreground: a lost device refuses even a 1x1 target.
if let Err(InitializationError::DeviceError(_)) = renderer.create_texture_target([1, 1]).await {
    renderer = Renderer::new();
}
# let _ = renderer;
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```
