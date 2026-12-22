# Building Apps with FragmentColor

FragmentColor's render API (`Renderer`, `Pass`, `Scene`, `Material`,
`Mesh`, `Camera`, `Light`) is identical across every runtime. What
differs is how the **render loop** ticks: each runtime has its own
ownership model for the event loop and its own conventions for window /
canvas / surface management.

Here you'll find a pattern for each supported runtime. Every page has the
same five sections, and you can compare one runtime with another:

1. Wire the renderer to a window / canvas / surface
2. Run async setup (load textures, build the Scene, create targets)
3. Per-frame draw callback
4. Event handlers (resize, input, lifecycle)
5. Drive the render loop

The calls into FragmentColor stay the same. Only the loop and the event
handling follow each runtime's idiom.

## Per-platform tutorials

| Runtime | Loop driver | FragmentColor entry point |
| ------- | ----------- | ------------------------- |
| [Rust (with `App`)](./rust-with-app.md) | winit `EventLoop` | `App` (recommended) |
| Rust (raw winit) | winit `EventLoop` | `ApplicationHandler` impl |
| Python | `RenderCanvas.request_draw_callback` | `Renderer.render` |
| JavaScript | `requestAnimationFrame` | `Renderer.render` |
| Kotlin (Android) | `GLSurfaceView.onDrawFrame` | `Renderer.render` |
| Swift (iOS) | `MTKView.draw(in:)` | `Renderer.render` |

Only the Rust page exists so far. Pages for Python (RenderCanvas),
JavaScript (RAF), Kotlin (GLSurfaceView), and Swift (MTKView) are planned.

## Where the cross-platform parts live

The Renderer / Pass / Scene / Material / Mesh / Camera / Light surface
is documented in [`docs/api/`](../../api/). The platforms differ on:

- **Loop driver**: `EventLoop::run` (Rust), browser RAF (JS),
  `request_draw_callback` (Python), `onDrawFrame` (Android),
  `draw(in:)` (iOS).
- **Surface creation**: winit `Window` (Rust), `<canvas>` (JS),
  `RenderCanvas` (Python), `GLSurfaceView` (Android), `MTKView` (iOS).
- **State management**: Rust uses owned structs or App's typed registry;
  JS / Python idiomatically close over their state in callbacks; Android
  and iOS lean on the framework's view-controller / activity lifecycle.

You write everything else the same way in every runtime, from building a
`Scene` and its materials to loading glTF.
