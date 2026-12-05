# Guide: Headless rendering on Linux

FragmentColor draws into a `TextureTarget` with no window, no display server and no GPU. On a Linux server or a CI runner without a GPU, Mesa's lavapipe driver gives Vulkan a device that runs on the CPU. Render passes, compute passes and readbacks all work on it, more slowly than on a GPU.

## Install the driver

On Debian and Ubuntu, lavapipe ships in the `mesa-vulkan-drivers` package:

```bash
sudo apt-get install mesa-vulkan-drivers
```

## Render without a window

`create_texture_target` opens the device and returns a target that lives in GPU memory. `get_image` copies its pixels back as RGBA8 bytes, row by row from the top left.

```rust
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
use fragmentcolor::{Renderer, Shader, Target};

let renderer = Renderer::new();
let target = renderer.create_texture_target([256, 256]).await?;
let shader = Shader::default();
renderer.render(&shader, &target)?;

let pixels = target.get_image().await?;
assert_eq!(pixels.len(), 256 * 256 * 4);
# Ok(())
# }
# fn main() -> Result<(), Box<dyn std::error::Error>> { pollster::block_on(run()) }
```

## Choose the device

wgpu reads its backend from the environment, and the Vulkan loader reads its driver list:

- `WGPU_BACKEND=vulkan` keeps wgpu on Vulkan when the host also offers OpenGL.
- `VK_DRIVER_FILES` names the Vulkan drivers to load. On a host with a GPU, point it at lavapipe's manifest, such as `/usr/share/vulkan/icd.d/lvp_icd.x86_64.json`, and set `WGPU_BACKEND=vulkan` too, to render on the CPU anyway, for tests whose output must not depend on the GPU. The variable limits only the Vulkan loader, so without `WGPU_BACKEND` wgpu still finds the GPU through OpenGL and prefers it.

## Many devices at once

Each `Renderer` opens a device of its own. A test suite that opens many from parallel threads can crash a Vulkan loader older than 1.4.345, which names a device's objects under one lock while another thread destroys the device under another. `WGPU_DEBUG=0` keeps wgpu from naming its objects, and the crash goes away.

## Catch GPU errors

A GPU error that no call returns goes to the log, through the `log` crate. Set `FC_GPU_ERROR_LOG` to a file path, and FragmentColor also appends each one to that file, with the cause of a lost device. A test runner can read it after each test and fail the one that raised an error.
