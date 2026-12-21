//! `RenderContext`: the device, queue, caches and pools one `Renderer` opens,
//! and the calls that open it once for every target and texture of that renderer.

use crate::ErrorKind;
use crate::core::lower_cap;
use crate::core::renderer::checks::shader::check_storage_size;
use crate::core::renderer::device_errors;
use crate::core::renderer::frame::FrameQueue;
use crate::core::renderer::frame::bind_groups::PbrDefaults;
use crate::core::renderer::lights::{self, LightPath};
use crate::core::renderer::pipelines::{ComputePipeline, ComputePipelineKey};
use crate::core::renderer::pipelines::{RenderPipeline, RenderPipelineKey};
use crate::core::renderer::{InitializationError, Renderer, RendererError, checks, device, pools};
use crate::core::renderer::{ReadbackBufferPool, TexturePool, UniformBufferPool};
use crate::core::{RootSize, Sizing, UniformStorage, split_root};
use crate::texture::{TextureId, TextureObject};
use crate::{ShaderError, ShaderHash, ShaderObject};
use dashmap::{DashMap, DashSet};
use parking_lot::{Mutex, RwLock, RwLockUpgradableReadGuard};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

#[derive(Debug)]
/// Draws things on the screen or a texture.
///
/// It owns and manages all GPU resources, serving as the
/// main graphics context provider for the application.
pub(crate) struct RenderContext {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    /// Tells this context from every other one, so a mesh knows which device its
    /// buffers live on. wgpu compares the devices of two instances by an index both reuse.
    pub(crate) id: u64,
    /// The adapter the device came from. A texture checks its format and copies
    /// against what the adapter reports, since GLES and WebGL2 take less than WebGPU.
    pub(crate) adapter: Option<wgpu::Adapter>,

    // Cache for RenderPipelines and ComputePipelines. Shared, so a wasm
    // error that lands after the insert can evict the pipeline it names.
    pub(super) render_pipelines: Arc<DashMap<RenderPipelineKey, RenderPipeline>>,
    pub(super) compute_pipelines: Arc<DashMap<ComputePipelineKey, ComputePipeline>>,

    pub(super) buffer_pool: RwLock<UniformBufferPool>,

    pub(crate) readback_pool: RwLock<ReadbackBufferPool>,
    pub(crate) texture_pool: RwLock<TexturePool>,

    // Texture registry: id -> TextureObject. An entry stays while its
    // `Registration` lives, so it goes with the last handle to the texture.
    pub(super) textures: DashMap<TextureId, Arc<TextureObject>>,
    /// True on backends that reject uniform bindings not aligned to 16
    /// bytes (OpenGL, WebGL2); shaders then compile a padded module.
    pub(super) aligned_uniform_bindings: AtomicBool,
    /// True on the browser's WebGPU, where wgpu hands the browser WGSL that naga
    /// writes without `@size` and `@align`. A shader whose buffer structs use them
    /// then goes as WGSL that keeps its layout (`layout::pick_source`).
    pub(super) writes_wgsl: AtomicBool,

    // Persistent storage buffer registry: root name -> the buffer behind it
    storage_registry: DashMap<String, RootBuffer>,
    /// The storage roots and sizes already warned about, so each pair warns once.
    size_warnings: DashSet<(String, u64)>,
    /// What `check_shader` decided for each shader source on this device,
    /// so a source is checked once, whether it passed or not.
    pub(super) checked: DashMap<ShaderHash, checks::shader::Verdict>,
    /// The device's features, limits and downlevel flags, read once,
    /// since each read crosses into JavaScript on the browser's WebGPU.
    pub(crate) features: wgpu::Features,
    pub(crate) limits: wgpu::Limits,
    pub(crate) downlevel: wgpu::DownlevelFlags,
    /// The adapter's backend, which decides what the GL path can keep.
    pub(super) backend: wgpu::Backend,

    // MSAA sample count negotiated for current target/format
    sample_count: AtomicU32,

    // Lazy-init 1x1 fallback textures for the default PBR shader's glTF
    // texture-map bindings. Populated synchronously on first use inside
    // `process_render_pass`, so `PbrMaterial::new` doesn't need a Renderer.
    pub(super) pbr_defaults: RwLock<Option<Arc<PbrDefaults>>>,

    // Reusable scratch buffers for `build_pass_draws`. Cleared at the
    // start of each call and reused across frames, avoiding the per-frame
    // `Vec` allocations the previous shape paid.
    pub(super) scratch: RwLock<RenderScratch>,

    /// The GPU submissions of the last renders, oldest first.
    /// A render holds this lock from the pool rewind to its last submit, since every render
    /// shares the pools, light sets and scratch, and a native render waits here
    /// for the oldest submission while `FRAMES_IN_FLIGHT` of them are on the GPU.
    pub(super) frames: Mutex<FrameQueue>,

    /// How shaders take their lights on this device: storage roots binned by
    /// a compute pass, or a uniform block. Picked once, when the context opens.
    pub(super) light_path: RwLock<LightPath>,
    /// Each pass's light sets, by pass id and light list. They stay out of the
    /// storage registry and the per-frame pools.
    pub(super) light_sets: RwLock<HashMap<(u64, u64), lights::LightSet>>,
    /// Set when a frame fails, so the next frame packs and bins every light
    /// set again: the failed frame's binning never reached the GPU.
    pub(super) lights_failed: Arc<AtomicBool>,
    /// The light binning pipeline, built on first use.
    pub(super) binning: Arc<RwLock<Option<Arc<lights::BinningPipeline>>>>,
    #[cfg(test)]
    pub(super) light_probe: lights::tests::LightProbe,

    /// Why the device was lost, once it is. The device-lost callback writes it,
    /// and every render, read and create after that refuses with it.
    pub(crate) lost: Arc<OnceLock<String>>,

    /// The first GPU error a wasm error scope caught after its call returned.
    /// The next render, load or readback returns it.
    #[cfg(wasm)]
    pub(crate) late: Arc<device_errors::late::ErrorSlot>,
}

/// How a refusal names the storage root `name`, as `'particles' at @group(0) @binding(1)`.
fn describe_root(storage: &UniformStorage, name: &str) -> String {
    match storage.get(name) {
        Some(root) => {
            let (group, binding) = (root.group, root.binding);
            format!("'{name}' at @group({group}) @binding({binding})")
        }
        None => format!("'{name}'"),
    }
}

/// The persistent buffer behind a storage root, and what tells it from any other.
#[derive(Debug, Clone)]
pub(super) struct RootBuffer {
    buffer: wgpu::Buffer,
    /// The buffer's size, which the root binds whole.
    size: u64,
    /// The strongest claim on that size among the shaders that bound it.
    /// The buffer holds the items that came with it.
    sizing: Sizing,
    /// Tells this buffer from every other one, the one that replaces it included,
    /// so a shader's storage changes know which of its sets this buffer holds.
    /// A buffer keeps it when a runtime-sized array takes another length.
    id: u64,
    /// Lives as long as the registry holds this buffer. A shader's storage
    /// changes keep a weak copy, so they forget a buffer that was replaced or dropped.
    token: Arc<()>,
}

impl RootBuffer {
    /// A zeroed `buffer` of `size` bytes, which no shader claimed yet.
    fn new(buffer: wgpu::Buffer, size: u64) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Self {
            buffer,
            size,
            sizing: Sizing::Unset,
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            token: Arc::new(()),
        }
    }

    /// Whether a shader that asks for `need` binds this buffer as it is.
    /// Declared types take only their own size. A runtime-sized array also takes
    /// the length a claim at least as strong as its own gave the buffer.
    fn fits(&self, need: RootSize) -> bool {
        let follows = need.sizing != Sizing::Declared && self.sizing >= need.sizing;
        self.size == need.size || (follows && self.size >= need.least)
    }
}

/// Frame-local scratch allocations cached on `RenderContext`. Cleared at
/// the start of each `build_pass_draws` invocation and reused across
/// frames so the per-frame draw-queue build doesn't churn allocations.
#[derive(Debug, Default)]
pub(super) struct RenderScratch {
    /// Insertion-ordered opaque groups keyed by `(shader_ptr, mesh_ptr)`.
    /// Each entry carries the byte-packed instance buffer for that group.
    pub(super) opaque_groups: Vec<((usize, usize), Vec<u8>)>,
}

impl RenderContext {
    /// Creates a new Context with the given device and queue.
    pub(crate) fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let buffer_pool = UniformBufferPool::new("Uniform Buffer Pool", &device);
        let readback_pool = ReadbackBufferPool::new("Readback Buffer Pool", 8);
        let limits = device.limits();
        let features = device.features();
        let storage_limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        // The callback holds the flag alone: holding the context would keep the device alive.
        let lost: Arc<OnceLock<String>> = Arc::default();
        let flag = lost.clone();
        device.set_device_lost_callback(move |reason, message| {
            device_errors::uncaptured::report_lost(&flag, reason, &message)
        });

        RenderContext {
            device,
            queue,
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            adapter: None,

            render_pipelines: Arc::default(),
            compute_pipelines: Arc::default(),

            buffer_pool: RwLock::new(buffer_pool),
            readback_pool: RwLock::new(readback_pool),
            texture_pool: RwLock::new(TexturePool::new(16)),

            textures: DashMap::new(),
            aligned_uniform_bindings: AtomicBool::new(false),
            writes_wgsl: AtomicBool::new(false),
            storage_registry: DashMap::new(),
            size_warnings: DashSet::new(),
            checked: DashMap::new(),
            features,
            limits: limits.clone(),
            downlevel: wgpu::DownlevelFlags::all(),
            backend: wgpu::Backend::Noop,
            sample_count: AtomicU32::new(1),
            pbr_defaults: RwLock::new(None),
            scratch: RwLock::new(RenderScratch::default()),
            frames: Mutex::default(),
            // `Renderer::context` picks the path from the adapter once it has one.
            light_path: RwLock::new(LightPath::Clustered {
                limit: storage_limit,
            }),
            light_sets: RwLock::new(HashMap::new()),
            lights_failed: Arc::default(),
            binning: Arc::default(),
            lost,
            #[cfg(test)]
            light_probe: lights::tests::LightProbe::default(),
            #[cfg(wasm)]
            late: Arc::default(),
        }
    }

    /// Sizes and fills the buffer behind each storage root of `shader` before any pass records,
    /// so every pass of a render binds a shared root at one length.
    pub(super) fn size_roots(&self, shader: &ShaderObject) -> Result<(), RendererError> {
        let roots = shader.storage.read().list_roots();
        for name in roots {
            self.storage_buffer(shader, &name)?;
        }
        Ok(())
    }

    /// The persistent buffer behind the storage root `name`, with `shader`'s changes in it.
    ///
    /// It is created with the shader's whole root, in whole words, and the root binds all of it.
    /// After that, it takes only the word ranges `UniformStorage::list_missing` gives this buffer,
    /// so the rest of the root keeps what a compute pass wrote, which a whole upload would lose.
    /// A shader whose claim on the size the buffer doesn't fit gives it another one (`size_root`).
    pub(super) fn storage_buffer(
        &self,
        shader: &ShaderObject,
        name: &str,
    ) -> Result<wgpu::Buffer, RendererError> {
        // An upgradable read blocks a `set` until the upload is recorded, so no change is lost.
        let storage = shader.storage.upgradable_read();
        let need = storage
            .measure_root(name)
            .ok_or_else(|| ShaderError::UniformNotFound(name.into()))?;
        let held = self.storage_registry.get(name).map(|root| root.clone());
        let root = match held {
            Some(root) if root.fits(need) => root,
            held => self.size_root(&storage, name, need, held)?,
        };
        if need.sizing > root.sizing
            && let Some(mut entry) = self.storage_registry.get_mut(name)
        {
            entry.sizing = need.sizing;
        }
        let ranges = storage.list_missing(name, root.id, root.sizing, root.size);
        if let Some(bytes) = storage.get_bytes(name)
            && !ranges.is_empty()
        {
            self.write_ranges(&root.buffer, &pools::pad_bytes(bytes), &ranges);
            RwLockUpgradableReadGuard::upgrade(storage).record_upload(name, root.id, &root.token);
        }
        Ok(root.buffer)
    }

    /// Puts a buffer of the size `need` asks for behind the storage root `name`, in place of `held`,
    /// or refuses a size past the device's limits.
    ///
    /// A runtime-sized array that takes another length carries on in the new buffer: it keeps the
    /// id, the claim and what `held` holds up to the shorter size, except the items `storage`
    /// uploads over it next. Declared types of another size start a buffer of their own.
    fn size_root(
        &self,
        storage: &UniformStorage,
        name: &str,
        need: RootSize,
        held: Option<RootBuffer>,
    ) -> Result<RootBuffer, RendererError> {
        let size = need.size;
        check_storage_size(&describe_root(storage, name), size, &self.limits)?;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("Persistent Storage Buffer: {name}")),
            size,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        if let Some(held) = &held {
            self.warn_size(name, held, need);
        }
        let root = match held {
            Some(held) if need.sizing != Sizing::Declared => {
                let kept = match need.sizing > held.sizing {
                    true => need.head,
                    false => size,
                };
                self.copy_head(&held.buffer, &buffer, kept.min(held.size));
                RootBuffer {
                    buffer,
                    size,
                    ..held
                }
            }
            _ => RootBuffer::new(buffer, size),
        };
        self.storage_registry.insert(name.to_string(), root.clone());
        Ok(root)
    }

    /// Warns once per root and size that two shaders ask for the storage root `name` at sizes
    /// that don't fit one buffer. A newer length of a runtime-sized array is no conflict,
    /// and neither is a buffer whose size no shader asked for.
    fn warn_size(&self, name: &str, held: &RootBuffer, need: RootSize) {
        let resized = matches!(
            (held.sizing, need.sizing),
            (Sizing::Set(_), Sizing::Set(_)) | (Sizing::Unset, _)
        );
        let RootSize { size, .. } = need;
        if !resized && self.size_warnings.insert((name.to_string(), size)) {
            log::warn!(
                "Storage root `{name}` takes {size} bytes here and {} bytes in another shader. \
                 A Renderer keeps one buffer per root name, so it makes a new buffer at each size, \
                 and what a compute pass wrote there is lost. Give each root a name of its own, or declare it at one size.",
                held.size
            );
        }
    }

    /// Copies the first `size` bytes of `from` into `to`.
    fn copy_head(&self, from: &wgpu::Buffer, to: &wgpu::Buffer, size: u64) {
        if size == 0 {
            return;
        }
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Storage Root Resize"),
            });
        encoder.copy_buffer_to_buffer(from, 0, to, 0, size);
        self.queue.submit([encoder.finish()]);
    }

    /// The buffer behind the storage root that `key` names or reaches into, with its size.
    pub(super) fn find_root(&self, key: &str) -> Option<(wgpu::Buffer, u64)> {
        let root = self.storage_registry.get(split_root(key))?;
        Some((root.buffer.clone(), root.size))
    }

    /// Copies each of `ranges` of `bytes` to the same offset in `buffer`.
    ///
    /// The ranges are word-aligned, as buffer copies need.
    /// One range goes through `write_buffer`. More go into one staging buffer, packed,
    /// with one copy each, since each `write_buffer` stages its bytes in a buffer of its own.
    /// The copies are submitted before the frame that binds `buffer`, as `write_buffer` is too.
    fn write_ranges(&self, buffer: &wgpu::Buffer, bytes: &[u8], ranges: &[Range<usize>]) {
        let slices: Vec<(usize, &[u8])> = ranges
            .iter()
            .filter_map(|range| {
                let end = range.end.min(bytes.len());
                bytes
                    .get(range.start..end)
                    .map(|slice| (range.start, slice))
            })
            .filter(|(_, slice)| !slice.is_empty())
            .collect();
        if let [(offset, slice)] = slices[..] {
            self.queue.write_buffer(buffer, offset as u64, slice);
            return;
        }
        let size: usize = slices.iter().map(|(_, slice)| slice.len()).sum();
        if size == 0 {
            return;
        }
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Storage Ranges Staging Buffer"),
            size: size as u64,
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        let Ok(mut view) = staging.slice(..).get_mapped_range_mut() else {
            for (offset, slice) in slices {
                self.queue.write_buffer(buffer, offset as u64, slice);
            }
            return;
        };
        let mut at = 0;
        for (_, slice) in &slices {
            view.slice(at..at + slice.len()).copy_from_slice(slice);
            at += slice.len();
        }
        drop(view);
        staging.unmap();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Storage Ranges Upload"),
            });
        let mut at = 0;
        for (offset, slice) in &slices {
            let len = slice.len() as u64;
            encoder.copy_buffer_to_buffer(&staging, at, buffer, *offset as u64, len);
            at += len;
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Refuses the step `label` with a `DeviceError` once the device is lost.
    pub(crate) fn check_lost(&self, label: &str) -> Result<(), RendererError> {
        match self.lost.get() {
            Some(detail) => Err(RendererError::DeviceError {
                kind: ErrorKind::Internal,
                label: label.to_string(),
                detail: detail.clone(),
            }),
            None => Ok(()),
        }
    }

    pub(crate) fn set_sample_count(&self, count: u32) {
        self.sample_count.store(count.max(1), Ordering::Relaxed);
    }

    pub(crate) fn sample_count(&self) -> u32 {
        self.sample_count.load(Ordering::Relaxed).max(1)
    }
}

impl Renderer {
    /// The wgpu instance, created by the first call that needs one.
    pub(super) async fn instance(&self) -> Arc<wgpu::Instance> {
        if let Some(instance) = self.instance.read().as_ref() {
            return instance.clone();
        }
        let _creating = self.instance_lock.lock().await;
        if let Some(instance) = self.instance.read().as_ref() {
            return instance.clone();
        }
        let instance = Arc::new(device::create_instance().await);
        self.instance.write().replace(instance.clone());
        instance
    }

    /// The context every target and texture of this Renderer shares, created once.
    /// A call that races the first one waits for it and takes its context.
    pub(super) async fn context(
        &self,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Arc<RenderContext>, InitializationError> {
        if let Some(context) = self.context.read().as_ref() {
            return match context.lost.get() {
                Some(detail) => Err(InitializationError::DeviceError(detail.clone())),
                None => Ok(context.clone()),
            };
        }
        let _creating = self.context_lock.lock().await;
        let context = if let Some(context) = self.context.read().as_ref() {
            context.clone()
        } else {
            let instance = self.instance().await;
            let adapter = device::request_adapter(instance.as_ref(), surface).await?;
            let (device, queue) = device::request_device(&adapter).await?;
            let mut context = RenderContext::new(device, queue);
            context.adapter = Some(adapter.clone());
            context.downlevel = adapter.get_downlevel_capabilities().flags;
            context.backend = adapter.get_info().backend;
            let context = Arc::new(context);
            let flags = adapter.get_downlevel_capabilities().flags;
            context.aligned_uniform_bindings.store(
                !flags.contains(wgpu::DownlevelFlags::BUFFER_BINDINGS_NOT_16_BYTE_ALIGNED),
                Ordering::Relaxed,
            );
            let browser = adapter.get_info().backend == wgpu::Backend::BrowserWebGpu;
            context.writes_wgsl.store(browser, Ordering::Relaxed);
            let path = LightPath::pick(&adapter, &context.device);
            *context.light_path.write() = path;
            lower_cap(path.cap());

            self.adapter.write().replace(adapter);
            self.context.write().replace(context.clone());

            context
        };

        Ok(context)
    }
}
