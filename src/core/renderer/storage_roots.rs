//! The buffers behind storage roots, one for each root name: how a render claims
//! their sizes, fills them from the shaders' copies and binds them.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::RwLockUpgradableReadGuard;

use crate::core::renderer::checks::shader::check_storage_size;
use crate::core::renderer::frame::draws::PassDraws;
use crate::core::renderer::{RenderContext, RendererError, pools};
use crate::core::{Claims, Place, RootSize, Sizing, UniformStorage, split_root};
use crate::{ShaderError, ShaderObject};

/// The persistent buffer behind a storage root, and what tells it from any other.
#[derive(Debug, Clone)]
pub(super) struct RootBuffer {
    buffer: wgpu::Buffer,
    /// The buffer's size, which the root binds whole.
    size: u64,
    /// The newest bytes the buffer holds, among the sets of every shader that bound it.
    claims: Claims,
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
            claims: Claims {
                sizing: Sizing::Unset,
                fields: Place::default(),
            },
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            token: Arc::new(()),
        }
    }

    /// Whether a shader that asks for `need` binds this buffer as it is.
    /// Declared types take only their own size. A runtime-sized array also takes
    /// the length a claim at least as strong as its own gave the buffer.
    fn fits(&self, need: RootSize) -> bool {
        self.size == need.size || (self.leads(need) && self.size >= need.least)
    }

    /// Whether a runtime-sized array that asks for `need` takes its length from this buffer.
    fn leads(&self, need: RootSize) -> bool {
        need.claims.sizing != Sizing::Declared && self.claims.sizing >= need.claims.sizing
    }
}

/// A storage root one shader binds in one pass: what it asks for, and the buffer it takes.
#[derive(Debug)]
pub(super) struct PlannedRoot {
    shader: Arc<ShaderObject>,
    name: String,
    need: RootSize,
    root: RootBuffer,
}

impl PlannedRoot {
    /// The buffer `shader` binds for the storage root `name`, from the `roots` its pass planned.
    pub(super) fn find<'plan>(
        roots: &'plan [Self],
        shader: &ShaderObject,
        name: &str,
    ) -> Result<&'plan wgpu::Buffer, ShaderError> {
        let planned = roots
            .iter()
            .find(|planned| planned.shader.id == shader.id && planned.name == name);
        match planned {
            Some(planned) => Ok(&planned.root.buffer),
            None => Err(ShaderError::UniformNotFound(name.into())),
        }
    }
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

impl RenderContext {
    /// Claims a buffer for each storage root of `shader`: one of its size, with the items of a
    /// runtime-sized array in it when the shader set them last.
    ///
    /// The plan claims the roots of every pass before `fill_roots` uploads the rest and before
    /// any pass records, so every pass of a render binds a shared root at one length.
    pub(super) fn claim_roots(
        &self,
        shader: &Arc<ShaderObject>,
    ) -> Result<Vec<PlannedRoot>, RendererError> {
        let storage = shader.storage.read();
        let roots = storage.list_roots().into_iter();
        roots
            .map(|name| {
                let (need, root) = self.claim_root(&storage, &name)?;
                let shader = shader.clone();
                Ok(PlannedRoot {
                    shader,
                    name,
                    need,
                    root,
                })
            })
            .collect()
    }

    /// The buffer behind the storage root `name` with the claims of `storage` in it.
    fn claim_root(
        &self,
        storage: &UniformStorage,
        name: &str,
    ) -> Result<(RootSize, RootBuffer), RendererError> {
        let need = storage
            .measure_root(name)
            .ok_or_else(|| ShaderError::UniformNotFound(name.into()))?;
        let held = self.storage_registry.get(name).map(|root| root.clone());
        let mut root = match held {
            Some(root) if root.fits(need) => root,
            held => self.size_root(storage, name, need, held)?,
        };
        if need.claims.sizing > root.claims.sizing
            && let Some(bytes) = storage.get_bytes(name)
        {
            let items = need.head as usize..root.size as usize;
            self.write_ranges(&root.buffer, &pools::pad_bytes(bytes), &[items]);
        }
        let claims = root.claims.merge(need.claims);
        if claims != root.claims {
            root.claims = claims;
            self.storage_registry.insert(name.to_string(), root.clone());
        }
        Ok((need, root))
    }

    /// Puts a buffer of the size `need` asks for behind the storage root `name`, in place of `held`,
    /// or refuses a size past the device's limits.
    ///
    /// A runtime-sized array that takes another length carries on in the new buffer: it keeps the
    /// id, the claims and what `held` holds up to the shorter size, except the items a newer
    /// claim uploads over it next. Declared types of another size start a buffer of their own.
    fn size_root(
        &self,
        storage: &UniformStorage,
        name: &str,
        need: RootSize,
        held: Option<RootBuffer>,
    ) -> Result<RootBuffer, RendererError> {
        // A shader whose items lost to newer ones only needs room for its least binding.
        let leading = held.as_ref().filter(|held| held.leads(need));
        let size = leading.map_or(need.size, |held| held.size.max(need.least));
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
            Some(held) if need.claims.sizing != Sizing::Declared => {
                let kept = match held.leads(need) {
                    true => size,
                    false => need.head,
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
            (held.claims.sizing, need.claims.sizing),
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

    /// Settles the buffer of every storage root the `passes` planned, and uploads what it lacks.
    ///
    /// A claim later in the plan can put another buffer behind a root, so each shader takes the
    /// last one that fits it. Newer bytes can fill less than a shader binds at least, so their
    /// buffer grows first. Shaders whose declared sizes conflict keep the one each claimed.
    pub(super) fn fill_roots(&self, passes: &mut [PassDraws]) -> Result<(), RendererError> {
        for planned in passes.iter().flat_map(|pass| &pass.roots) {
            let held = self.storage_registry.get(&planned.name);
            let short = held.filter(|root| root.leads(planned.need) && !root.fits(planned.need));
            if let Some(short) = short.map(|root| root.clone()) {
                let storage = planned.shader.storage.read();
                self.size_root(&storage, &planned.name, planned.need, Some(short))?;
            }
        }
        for planned in passes.iter_mut().flat_map(|pass| &mut pass.roots) {
            if let Some(root) = self.storage_registry.get(&planned.name)
                && root.fits(planned.need)
            {
                planned.root = root.clone();
            }
            self.fill_root(planned);
        }
        Ok(())
    }

    /// Uploads to the buffer of `planned` only the word ranges `UniformStorage::list_missing` gives,
    /// so the rest of the root keeps what a compute pass wrote, which a whole upload would lose.
    /// A new buffer starts zeroed and takes every range the shader ever set.
    fn fill_root(&self, planned: &PlannedRoot) {
        let PlannedRoot {
            shader,
            name,
            need,
            root,
        } = planned;
        // An upgradable read blocks a `set` until the upload is recorded, so no change is lost.
        let storage = shader.storage.upgradable_read();
        // Bytes set since the claim go up whole with the next render, never in part with this one.
        let claimed = storage.measure_root(name);
        if claimed.is_none_or(|claimed| claimed.claims != need.claims) {
            return;
        }
        let ranges = storage.list_missing(name, root.id, root.claims, root.size);
        if let Some(bytes) = storage.get_bytes(name)
            && !ranges.is_empty()
        {
            self.write_ranges(&root.buffer, &pools::pad_bytes(bytes), &ranges);
            RwLockUpgradableReadGuard::upgrade(storage).record_upload(name, root.id, &root.token);
        }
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
}
