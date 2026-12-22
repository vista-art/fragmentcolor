//! One frame: plan and record each pass, then submit and present.

pub(super) mod bind_groups;
pub(super) mod draws;
mod record;
mod samplers;

#[cfg(not(wasm))]
use crate::core::renderer::MAP_LIMIT;
use crate::core::renderer::checks::pass::check_target;
#[cfg(not(wasm))]
use crate::core::renderer::device_errors::scopes::Origin;
use crate::core::renderer::{RenderContext, Renderable, Renderer, RendererError};
use crate::geometry::{MeshError, MeshObject, Upload};
#[cfg(apple)]
use crate::texture::TextureClass;
#[cfg(apple)]
use crate::{PassObject, UniformData};
use crate::{ShaderObject, SurfaceError, Target, TargetFrame};
use draws::PREVIEW_TRIES;
use std::collections::VecDeque;
use std::sync::atomic::Ordering;

/// Whether a shader of `pass` binds a storage texture with atomic access.
#[cfg(apple)]
fn writes_atomics(pass: &PassObject) -> bool {
    let atomic = |data: &UniformData| match data {
        UniformData::Texture(meta) => {
            matches!(meta.class, TextureClass::Storage { access, .. } if access.atomic)
        }
        _ => false,
    };
    pass.shaders.read().iter().any(|shader| {
        let storage = shader.storage.read();
        storage
            .uniforms
            .values()
            .any(|(_, _, uniform)| atomic(&uniform.data))
    })
}

/// How many renders a context keeps on the GPU before the next one waits.
const FRAMES_IN_FLIGHT: usize = 2;

/// The GPU submissions of a context's last renders, oldest first.
#[derive(Debug, Default)]
pub(crate) struct FrameQueue {
    submitted: VecDeque<wgpu::SubmissionIndex>,
}

impl FrameQueue {
    /// Waits until fewer than `FRAMES_IN_FLIGHT` renders are on the GPU.
    #[cfg(not(wasm))]
    fn wait_for_slot(&mut self, device: &wgpu::Device) -> Result<(), RendererError> {
        while self.submitted.len() >= FRAMES_IN_FLIGHT {
            if let Some(oldest) = self.submitted.pop_front() {
                wait_done(device, Some(oldest))?;
            }
        }
        Ok(())
    }

    /// How many renders may still be on the GPU.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.submitted.len()
    }

    /// Records a render's last submission, keeping the newest `FRAMES_IN_FLIGHT`.
    /// A submission that never reached the driver, and every one on the web, has no index.
    fn push(&mut self, index: Option<wgpu::SubmissionIndex>) {
        let Some(index) = index else {
            return;
        };
        if self.submitted.len() >= FRAMES_IN_FLIGHT {
            self.submitted.pop_front();
        }
        self.submitted.push_back(index);
    }
}

/// Waits until the GPU finishes the submission `index`, for at most `MAP_LIMIT`.
/// With no index, from a submission that never reached the driver, it waits for every one.
#[cfg(not(wasm))]
fn wait_done(
    device: &wgpu::Device,
    index: Option<wgpu::SubmissionIndex>,
) -> Result<(), RendererError> {
    let wait = wgpu::PollType::Wait {
        submission_index: index,
        timeout: Some(MAP_LIMIT),
    };
    match device.poll(wait) {
        Ok(_) => Ok(()),
        Err(error) => Err(RendererError::Error(format!(
            "the GPU did not finish an earlier submission: {error}"
        ))),
    }
}

impl Renderer {
    /// Draws `renderable` into `target` once the checks that need no frame pass.
    pub(super) fn draw(
        &self,
        renderable: &impl Renderable,
        target: &impl Target,
    ) -> Result<(), RendererError> {
        let context = self.context.read().clone();
        if let Some(context) = context.as_ref() {
            context.check_lost("frame")?;
        }
        // On the web a GPU error an earlier frame left comes first.
        #[cfg(wasm)]
        if let Some(context) = context.as_ref() {
            context.late.take()?;
        }
        // What another Renderer made is refused before load uploads into this one.
        check_target(context.as_ref(), renderable, target)?;
        // Native render uploads the Material maps this Renderer lacks. Wasm can't block, so they wait for `load`.
        #[cfg(not(wasm))]
        pollster::block_on(self.load(renderable))?;
        context
            .ok_or(RendererError::NoContext)?
            .render(renderable, target)
    }
}

impl RenderContext {
    /// Renders any `Renderable` (Shader, Pass, or iterable of Pass) to a Target.
    ///
    /// A frame that acquired a surface texture presents it on every path, failed
    /// frames included, since Vulkan takes an acquired image back only through a present.
    /// wgpu clears a texture that no valid submit drew into, so a failed frame shows a cleared image.
    /// A frame submits nothing until every pass recorded, so a pass that fails to record leaves
    /// no pass run, except on macOS and iOS the passes before a texture-atomics wait.
    pub(super) fn render(
        &self,
        renderable: &impl Renderable,
        target: &impl Target,
    ) -> Result<(), RendererError> {
        #[cfg(wasm)]
        self.late.take()?;
        self.check_lost("frame")?;
        let mut frames = self.frames.lock();
        #[cfg(not(wasm))]
        frames.wait_for_slot(&self.device)?;
        let mut acquired = None;
        // A frame that fails drops its binning, so the next one bins again.
        let failed = self.lights_failed.clone();
        let result = self.validate_with(
            "frame",
            || self.submit(renderable, target, &mut acquired, &mut frames),
            move || failed.store(true, Ordering::Relaxed),
        );
        if result.is_err() {
            self.lights_failed.store(true, Ordering::Relaxed);
        }
        if let Some(frame) = acquired
            && frame.auto_present()
        {
            frame.present(&self.queue);
        }
        // The submit that loses the device runs the callback before it returns,
        // so the frame that lost it reports the loss over whatever else failed.
        self.check_lost("frame")?;
        result
    }

    /// Records every pass of `renderable`, submits the commands and adds the submission to `frames`.
    /// The frame they draw into, when a pass draws, goes in `acquired`,
    /// so the caller presents it whether recording succeeds or not.
    fn submit(
        &self,
        renderable: &impl Renderable,
        target: &impl Target,
        acquired: &mut Option<Box<dyn TargetFrame>>,
        frames: &mut FrameQueue,
    ) -> Result<(), RendererError> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Command Encoder"),
            });

        let pass_list = renderable.passes();
        // Compute passes never draw into the target, so a render made only of
        // compute passes neither checks the target nor acquires a frame.
        let draws_frame = pass_list.iter().any(|pass| !pass.is_compute());
        // Planning uploads mesh buffers to this device, so a foreign target is refused first.
        if draws_frame {
            self.check_owner(target)?;
        }
        let mut draws = pass_list
            .iter()
            .map(|pass| match pass.is_compute() {
                true => self.plan_compute(pass),
                false => self.plan_pass(pass),
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.check_lengths(&draws)?;

        if draws_frame {
            *acquired = Some(self.acquire_frame(target)?);
        }
        let frame = acquired.as_deref();

        // Uploads land at the next submit, so every pass recorded
        // before it needs its own pool offsets. Rewind once per render:
        // a rewind per pass makes every pass read the last pass's uniforms.
        self.buffer_pool.write().reset();
        // Only a render that draws ages the texture pool,
        // so compute steps between frames don't free a frame's textures.
        if frame.is_some() {
            self.texture_pool.write().start_render();
            self.start_lights();
        }

        // Nothing refuses the render from here on but the GPU or a target that changed,
        // so only a render that draws touches the storage roots.
        self.settle_roots(&mut draws)?;

        // Metal can run work submitted later, a readback copy or a pass of the next render,
        // before a compute pass's texture atomics land, so it read zeros or a partial count.
        // So on macOS and iOS the commands end after such a pass, and the GPU finishes them
        // before the rest go. Every segment is recorded before the first one is submitted.
        #[cfg(apple)]
        let mut segments = Vec::new();
        for (pass, draws) in pass_list.iter().zip(&draws) {
            let pass = pass.as_ref();
            if pass.is_compute() {
                self.process_compute_pass(&mut encoder, pass, draws)?
            } else if let Some(frame) = frame {
                self.process_render_pass(&mut encoder, pass, frame, draws)?
            }
            #[cfg(apple)]
            if pass.is_compute() && writes_atomics(pass) {
                let next = self
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Command Encoder (Metal texture atomics wait)"),
                    });
                segments.push(std::mem::replace(&mut encoder, next).finish());
            }
        }

        #[cfg(apple)]
        for segment in segments {
            let index = self.queue.submit(Some(segment));
            wait_done(&self.device, index)?;
        }
        frames.push(self.queue.submit(Some(encoder.finish())));

        Ok(())
    }

    /// Uploads the mesh of a quick view whose check passed at `passed`.
    ///
    /// The upload counts only when the mesh's generation stayed at `passed` to its end.
    /// Every mutator moves the generation before it lets the data go, so the pack then
    /// saw the state the check saw. A mesh that changed meanwhile is checked and uploaded
    /// again, and one that keeps changing returns `MeshError::Busy`, so no frame draws
    /// a pack the check didn't see, such as an instance that `clear_instances` removed.
    fn upload_checked(
        &self,
        shader: &ShaderObject,
        mesh: &MeshObject,
        passed: u64,
    ) -> Result<Upload, RendererError> {
        let mut passed = passed;
        for _ in 0..PREVIEW_TRIES {
            let upload = mesh.upload(self)?;
            if mesh.generation() == passed {
                return Ok(upload);
            }
            match shader.check_preview()? {
                Some(again) => passed = again,
                None => return Ok(upload),
            }
        }
        Err(MeshError::Busy(PREVIEW_TRIES).into())
    }

    /// Try to get a frame once, and on Lost/Outdated, retry exactly once.
    /// This is a centralized, generic helper; specific targets may still
    /// perform their own recovery internally (e.g., WindowTarget).
    /// A surface that fails validation sends the details to the device, so on
    /// native the error is marked as the GPU's, and the frame scope reports those details.
    pub(super) fn acquire_frame(
        &self,
        target: &impl Target,
    ) -> Result<Box<dyn TargetFrame>, SurfaceError> {
        let frame = match target.get_current_frame() {
            Err(SurfaceError::Lost) | Err(SurfaceError::Outdated) => {
                // Retry exactly once.
                target.get_current_frame()
            }
            frame => frame,
        };
        #[cfg(not(wasm))]
        if matches!(frame, Err(SurfaceError::Validation)) {
            Origin::Gpu.record();
        }
        frame
    }
}
