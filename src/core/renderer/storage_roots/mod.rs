//! The buffers behind storage roots, one for each root name: how a render settles
//! their sizes, fills them from the shaders' copies and binds them.

mod drafts;

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::RwLockUpgradableReadGuard;

use crate::core::renderer::checks::shader::check_storage_size;
use crate::core::renderer::frame::draws::PassDraws;
use crate::core::renderer::{RenderContext, RendererError, pools};
use crate::core::{Claims, RootSize, Sizing, UniformStorage, align_ranges, split_root};
use crate::{ShaderError, ShaderObject};
use drafts::{Draft, Origin};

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

/// The buffer one shader binds for a storage root in one pass.
#[derive(Debug)]
pub(super) struct BoundRoot {
    /// The shader's id.
    shader: u64,
    name: Arc<str>,
    buffer: wgpu::Buffer,
}

impl BoundRoot {
    /// The buffer `shader` binds for the storage root `name`, among the `roots` of its pass.
    pub(super) fn find<'pass>(
        roots: &'pass [Self],
        shader: &ShaderObject,
        name: &str,
    ) -> Result<&'pass wgpu::Buffer, ShaderError> {
        let bound = roots
            .iter()
            .find(|root| root.shader == shader.id && *root.name == *name);
        match bound {
            Some(root) => Ok(&root.buffer),
            None => Err(ShaderError::UniformNotFound(name.into())),
        }
    }
}

/// One use of a storage root in a render: the pass, and the shader by its index among
/// the ones the render locked.
struct Use<'frame> {
    name: &'frame Arc<str>,
    pass: usize,
    shader: usize,
}

/// A storage root settled for a render: the buffers its shaders bind, not yet filled.
struct Settled<'frame> {
    uses: &'frame [Use<'frame>],
    needs: Vec<RootSize>,
    plan: drafts::Plan,
    /// One buffer for each draft a shader binds.
    buffers: Vec<Option<RootBuffer>>,
    held: Option<RootBuffer>,
}

/// The storages a render holds while it settles their roots, in the order of `shaders`.
type Storages<'frame> = [RwLockUpgradableReadGuard<'frame, UniformStorage>];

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

/// The ranges of each shader's copy that go up to `root`, by the shader's index, in upload order.
///
/// The bytes that replaced the fields or the items all at once go first, from the shader that
/// set them last. Then each of the `users` adds its own changes in the order of the passes,
/// so the rest of the root keeps what a compute pass wrote. A shader is listed once more
/// for its changes alone, so an earlier shader's bytes never land over them.
fn list_uploads(
    name: &str,
    root: &RootBuffer,
    draft: &Draft,
    users: &[(&Use, &RootSize)],
    storages: &Storages,
) -> Vec<(usize, Vec<Range<usize>>)> {
    let claims = draft.claims;
    let mut uploads = Vec::new();
    if claims.fields > root.claims.fields {
        let setter = users
            .iter()
            .find(|(_, need)| need.claims.fields == claims.fields);
        let fields = setter.map(|(used, need)| (used.shader, 0..need.claims.start));
        uploads.extend(fields);
    }
    if claims.sizing > root.claims.sizing && matches!(claims.sizing, Sizing::Set(_)) {
        let setter = users
            .iter()
            .find(|(_, need)| need.claims.sizing == claims.sizing);
        let items = setter.map(|(used, _)| (used.shader, claims.start..root.size as usize));
        uploads.extend(items);
    }
    let mut uploads: Vec<(usize, Vec<Range<usize>>)> = uploads
        .chunk_by(|(one, _), (other, _)| one == other)
        .filter_map(|chunk| {
            let (shader, _) = chunk.first()?;
            let ranges = chunk.iter().map(|(_, range)| range.clone());
            Some((*shader, ranges.collect()))
        })
        .collect();
    let mut listed = HashSet::new();
    for (used, _) in users {
        if !listed.insert(used.shader) {
            continue;
        }
        let Some(ranges) = storages[used.shader].list_missing(name, root.id, claims) else {
            continue;
        };
        match uploads.last_mut() {
            Some((last, list)) if *last == used.shader => list.extend(ranges),
            _ => uploads.push((used.shader, ranges)),
        }
    }
    uploads
}

impl RenderContext {
    /// Refuses a runtime-sized array longer than the device binds, before the render takes a frame.
    /// `check_shader` can't see one, since its verdict covers every length.
    pub(super) fn check_lengths(&self, passes: &[PassDraws]) -> Result<(), RendererError> {
        let limits = &self.limits;
        let max = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let bound: Vec<&Arc<ShaderObject>> =
            passes.iter().flat_map(PassDraws::list_bound).collect();
        let measure = |shader: &ShaderObject, name: &str| shader.storage.read().measure_root(name);
        let mut checked = HashSet::new();
        for shader in &bound {
            for name in &shader.roots {
                let long = measure(shader, name).is_some_and(|need| need.size > max);
                if !long || !checked.insert(name) {
                    continue;
                }
                let needs: Vec<RootSize> = bound
                    .iter()
                    .filter_map(|other| measure(other, name))
                    .collect();
                let plan = drafts::plan(self.measure_held(name), &needs);
                for index in &plan.bound {
                    let size = plan.drafts[*index].size;
                    check_storage_size(&describe_root(&shader.storage.read(), name), size, limits)?;
                }
            }
        }
        Ok(())
    }

    /// The size and the claims of the buffer the registry holds behind the root `name`.
    fn measure_held(&self, name: &str) -> Option<(u64, Claims)> {
        let held = self.storage_registry.get(name)?;
        Some((held.size, held.claims))
    }

    /// Sizes and fills the buffer behind every storage root the `passes` bind, before any records.
    ///
    /// It runs once every pass passed its checks, so a refused render changes no root. It holds
    /// the storage of every shader meanwhile, so all the roots of a render come from one moment,
    /// and a set made on another thread waits for the next render. The locks are taken
    /// in the order of the shaders' ids, so two Renderers that draw the same shaders never deadlock.
    pub(super) fn settle_roots(&self, passes: &mut [PassDraws]) -> Result<(), RendererError> {
        let bound: Vec<Vec<Arc<ShaderObject>>> = passes
            .iter()
            .map(|pass| {
                let shaders = pass.list_bound();
                let reading = shaders.filter(|shader| !shader.roots.is_empty());
                reading.cloned().collect()
            })
            .collect();
        let mut shaders: Vec<&Arc<ShaderObject>> = bound.iter().flatten().collect();
        if shaders.is_empty() {
            return Ok(());
        }
        shaders.sort_unstable_by_key(|shader| shader.id);
        shaders.dedup_by_key(|shader| shader.id);
        let storages: Vec<_> = shaders
            .iter()
            .map(|shader| shader.storage.upgradable_read())
            .collect();

        let mut uses = Vec::new();
        for (pass, list) in bound.iter().enumerate() {
            for user in list {
                let shader = shaders.partition_point(|shader| shader.id < user.id);
                let names = user.roots.iter();
                uses.extend(names.map(|name| Use { name, pass, shader }));
            }
        }
        // The sort is stable, so the uses of one root stay in the order of their passes.
        uses.sort_by_key(|used| used.name);
        let roots = uses
            .chunk_by(|one, other| one.name == other.name)
            .map(|uses| self.settle_root(uses, &storages))
            .collect::<Result<Vec<_>, _>>()?;

        let mut took = Vec::new();
        for root in &roots {
            self.fill_root(root, &storages, &mut took);
            for (used, index) in root.uses.iter().zip(&root.plan.bound) {
                if let Some(Some(root)) = root.buffers.get(*index)
                    && let Some(pass) = passes.get_mut(used.pass)
                {
                    pass.roots.push(BoundRoot {
                        shader: shaders[used.shader].id,
                        name: used.name.clone(),
                        buffer: root.buffer.clone(),
                    });
                }
            }
        }
        for (index, storage) in storages.into_iter().enumerate() {
            let mut own = took
                .iter()
                .filter(|(shader, ..)| *shader == index)
                .peekable();
            if own.peek().is_none() {
                continue;
            }
            let mut storage = RwLockUpgradableReadGuard::upgrade(storage);
            own.for_each(|(_, name, root)| storage.record_upload(name, root.id, &root.token));
        }
        Ok(())
    }

    /// Plans the buffers of one storage root from its `uses`, and creates the ones it lacks.
    /// The registry and the buffers it holds stay as they are.
    fn settle_root<'frame>(
        &self,
        uses: &'frame [Use<'frame>],
        storages: &Storages<'frame>,
    ) -> Result<Settled<'frame>, RendererError> {
        let missing = |used: &Use| ShaderError::UniformNotFound(used.name.to_string());
        let needs = uses
            .iter()
            .map(|used| {
                let need = storages[used.shader].measure_root(used.name);
                need.ok_or_else(|| missing(used))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let (name, storage) = match uses.first() {
            Some(used) => (used.name, &storages[used.shader]),
            None => return Err(ShaderError::UniformNotFound(String::new()).into()),
        };
        let held = self.storage_registry.get(&**name).map(|held| held.clone());
        let plan = drafts::plan(held.as_ref().map(|held| (held.size, held.claims)), &needs);
        let buffers = plan
            .drafts
            .iter()
            .enumerate()
            .map(|(index, draft)| match plan.bound.contains(&index) {
                true => self
                    .create_root(name, storage, draft, held.as_ref())
                    .map(Some),
                false => Ok(None),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Settled {
            uses,
            needs,
            plan,
            buffers,
            held,
        })
    }

    /// The buffer for `draft`: the one the registry `held`, or a new one within the device's limits.
    /// Its claims are the ones it holds before `fill_root`.
    fn create_root(
        &self,
        name: &str,
        storage: &UniformStorage,
        draft: &Draft,
        held: Option<&RootBuffer>,
    ) -> Result<RootBuffer, RendererError> {
        if draft.origin == Origin::Held
            && let Some(held) = held
        {
            return Ok(held.clone());
        }
        let size = draft.size;
        check_storage_size(&describe_root(storage, name), size, &self.limits)?;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("Persistent Storage Buffer: {name}")),
            size,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Ok(match (draft.origin, held) {
            (Origin::Resized, Some(held)) => RootBuffer {
                buffer,
                size,
                ..held.clone()
            },
            _ => RootBuffer {
                buffer,
                size,
                claims: Claims::default(),
                id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
                token: Arc::new(()),
            },
        })
    }

    /// Fills the buffers of a settled root, registers the last one, and adds to `took` each
    /// shader, by its index, whose changes a buffer now holds.
    fn fill_root<'frame>(
        &self,
        settled: &Settled<'frame>,
        storages: &Storages<'frame>,
        took: &mut Vec<(usize, &'frame str, RootBuffer)>,
    ) {
        let Settled {
            uses,
            needs,
            plan,
            buffers,
            held,
        } = settled;
        for (index, (draft, buffer)) in plan.drafts.iter().zip(buffers).enumerate() {
            let Some(root) = buffer else {
                continue;
            };
            let binding = uses.iter().zip(needs).zip(&plan.bound);
            let users: Vec<(&Use, &RootSize)> = binding
                .filter(|(_, bound)| **bound == index)
                .map(|(user, _)| user)
                .collect();
            let Some((Use { name, .. }, _)) = users.first() else {
                continue;
            };
            if let Some(other) = draft.conflict {
                self.warn_size(name, draft.size, other);
            }
            if draft.origin == Origin::Resized
                && let Some(held) = held
            {
                let kept = match draft.claims.sizing > root.claims.sizing {
                    true => pools::align_size(draft.claims.start as u64),
                    false => root.size,
                };
                self.copy_head(
                    &held.buffer,
                    &root.buffer,
                    kept.min(held.size).min(root.size),
                );
            }
            for (shader, ranges) in list_uploads(name, root, draft, &users, storages) {
                let ranges = align_ranges(ranges, root.size as usize);
                if let Some(bytes) = storages[shader].get_bytes(name)
                    && !ranges.is_empty()
                {
                    self.write_ranges(&root.buffer, &pools::pad_bytes(bytes), &ranges);
                }
                took.push((shader, &**name, root.clone()));
            }
            let last = index + 1 == plan.drafts.len();
            if last && (draft.origin != Origin::Held || draft.claims != root.claims) {
                let filled = RootBuffer {
                    claims: draft.claims,
                    ..root.clone()
                };
                self.storage_registry.insert(name.to_string(), filled);
            }
        }
    }

    /// Warns once per root and size that two shaders ask for the storage root `name`
    /// at sizes that don't fit one buffer: `size` here, and `other` in another shader.
    fn warn_size(&self, name: &str, size: u64, other: u64) {
        if self.size_warnings.insert((name.to_string(), size)) {
            log::warn!(
                "Storage root `{name}` takes {size} bytes here and {other} bytes in another shader. \
                 A Renderer keeps one buffer per root name, so it makes a new buffer at each size, \
                 and what a compute pass wrote there is lost. Give each root a name of its own, or declare it at one size."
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
}
