//! Checks a shader against the device before any wgpu call:
//! limits, features, entry points and the textures its slots take.

use crate::core::renderer::device::CANDIDATES;
use crate::core::renderer::frame::bind_groups::{PbrDefaults, report_missing};
use crate::core::renderer::lights::LightPath;
use crate::core::renderer::pipelines::PushMode;
use crate::core::renderer::pipelines::layout::{
    Layout, Slot, build_module, describe_texture, plan_layout,
};
use crate::core::renderer::{RenderContext, RendererError};
use crate::core::shader::error::describe;
use crate::core::{LayoutLoss, list_explicit, write_layouts};
use crate::texture::format_features;
use crate::{ShaderObject, TextureObject, UniformData};
use naga::ShaderStage;
use naga::valid::{ModuleInfo, ValidationFlags};
use std::sync::atomic::Ordering;
use wgpu::{BindingType, BufferBindingType, DownlevelFlags, ShaderStages, StorageTextureAccess};
use wgpu_naga_bridge::features_to_naga_capabilities;

/// What `check_shader` decided for a shader source on one device.
#[derive(Debug, Clone)]
pub(in crate::core::renderer) enum Verdict {
    Passed,
    Refused(Refusal),
}

/// A refusal `check_shader` keeps, so the next frame returns it without checking again.
#[derive(Debug, Clone)]
pub(in crate::core::renderer) enum Refusal {
    Limit {
        item: String,
        limit: String,
        value: u64,
        max: u64,
    },
    Feature {
        item: String,
        feature: String,
    },
    Entry {
        stage: String,
    },
}

impl From<Refusal> for RendererError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Limit {
                item,
                limit,
                value,
                max,
            } => RendererError::LimitError {
                item,
                limit,
                value,
                max,
            },
            Refusal::Feature { item, feature } => RendererError::FeatureError { item, feature },
            Refusal::Entry { stage } => RendererError::EntryError { stage },
        }
    }
}

/// The facts about a texture that decide which slots take it.
#[derive(Debug, Clone, Copy)]
pub(in crate::core::renderer) struct TextureFacts {
    pub(in crate::core::renderer) format: wgpu::TextureFormat,
    pub(in crate::core::renderer) usage: wgpu::TextureUsages,
    pub(in crate::core::renderer) dimension: wgpu::TextureViewDimension,
    pub(in crate::core::renderer) samples: u32,
    pub(in crate::core::renderer) levels: u32,
}

impl TextureFacts {
    /// The facts about `texture` and the view `TextureObject::create_view` makes of it.
    pub(in crate::core::renderer) fn read(texture: &TextureObject) -> Self {
        let dimension = match texture.inner.dimension() {
            wgpu::TextureDimension::D1 => wgpu::TextureViewDimension::D1,
            wgpu::TextureDimension::D2 => match texture.inner.depth_or_array_layers() {
                1 => wgpu::TextureViewDimension::D2,
                _ => wgpu::TextureViewDimension::D2Array,
            },
            wgpu::TextureDimension::D3 => wgpu::TextureViewDimension::D3,
        };
        Self {
            format: texture.format(),
            usage: texture.usage,
            dimension,
            samples: texture.inner.sample_count(),
            levels: texture.inner.mip_level_count(),
        }
    }

    /// The 1x1 default an unset PBR map binds.
    const PBR_DEFAULT: Self = Self {
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING.union(wgpu::TextureUsages::COPY_DST),
        dimension: wgpu::TextureViewDimension::D2,
        samples: 1,
        levels: 1,
    };
}

impl RenderContext {
    /// Refuses a shader this device can't run, before it takes a frame or builds a pipeline.
    ///
    /// - Groups, bindings and buffers past the device's limits.
    /// - Too many bindings of a kind in one stage.
    /// - A vertex input at a location past `max_vertex_attributes`.
    /// - Storage the device can't bind, and an external texture without `EXTERNAL_TEXTURE`.
    /// - A missing entry point.
    /// - A compute shader on a device without compute, or a workgroup past its limits.
    /// - An explicit layout the backend can't keep.
    /// - Light roots measured with `arrayLength` where lights come through a uniform block.
    /// - A feature the device lacks, named by its wgpu flag.
    /// - Anything else the device's shader validator refuses.
    ///
    /// The verdict stays by source hash, passed or refused, so a source is checked once per context.
    pub(in crate::core::renderer) fn check_shader(
        &self,
        shader: &ShaderObject,
    ) -> Result<(), RendererError> {
        if let Some(verdict) = self.checked.get(&shader.hash) {
            return match verdict.value() {
                Verdict::Passed => Ok(()),
                Verdict::Refused(refusal) => Err(refusal.clone().into()),
            };
        }
        let verdict = match self.judge_shader(shader)? {
            Ok(()) => Verdict::Passed,
            Err(refusal) => Verdict::Refused(refusal),
        };
        self.checked.insert(shader.hash, verdict.clone());
        match verdict {
            Verdict::Passed => Ok(()),
            Verdict::Refused(refusal) => Err(refusal.into()),
        }
    }

    /// Checks `shader` against the device. The outer error is one no verdict keeps,
    /// such as a lowering that fails, and the inner one is the device's refusal.
    fn judge_shader(&self, shader: &ShaderObject) -> Result<Result<(), Refusal>, RendererError> {
        let compute = shader.is_compute();
        let lights = (!compute).then(|| self.light_path());
        let layout = plan_layout(shader, self, lights);
        let inputs = match compute {
            true => Vec::new(),
            false => shader.reflect_vertex_inputs()?,
        };
        let judged = || -> Result<(), Refusal> {
            for slot in &layout.slots {
                let name = describe_slot(&layout, slot);
                check_slot(&name, slot, &self.limits)?;
                self.check_storage(&name, slot)?;
                self.check_external(&name, slot)?;
            }
            check_counts(&layout.slots, &self.limits)?;
            if !compute {
                check_entries(shader)?;
            }
            // Inputs come sorted by location, each location once,
            // so the last one also keeps the count within the limit.
            if let Some(input) = inputs.last() {
                let item = format!(
                    "shader input '{}' @location({})",
                    input.name, input.location
                );
                let max = u64::from(self.limits.max_vertex_attributes);
                check_limit(
                    &item,
                    "max_vertex_attributes",
                    u64::from(input.location) + 1,
                    max,
                )?;
            }
            Ok(())
        };
        if let Err(refusal) = judged() {
            return Ok(Err(refusal));
        }
        let (module, info) = match self.check_module(shader, &layout, lights)? {
            Ok(checked) => checked,
            Err(refusal) => return Ok(Err(refusal)),
        };
        if compute && let Err(refusal) = self.check_compute_stage(&module, &info) {
            return Ok(Err(refusal));
        }
        Ok(Ok(()))
    }

    /// Refuses a texture uniform with no texture, or with a texture its slot can't take.
    /// An unset PBR map in a render shader takes its 1x1 default, when its slot takes that.
    /// So does a Material map this context holds no copy of, which anywhere else is refused.
    pub(in crate::core::renderer) fn check_textures(
        &self,
        shader: &ShaderObject,
    ) -> Result<(), RendererError> {
        let compute = shader.is_compute();
        let storage = shader.storage.read();
        for (_, _, uniform) in storage.uniforms.values() {
            let UniformData::Texture(meta) = &uniform.data else {
                continue;
            };
            if uniform.name.contains('.') {
                continue;
            }
            let slot = describe_texture(meta);
            match self.get_texture(&meta.id) {
                Some(texture) => {
                    let facts = TextureFacts::read(&texture);
                    check_texture(&uniform.name, &slot, &facts, self.features)?
                }
                // A map with no copy here draws its PBR default where the default fits the slot.
                None if shader.has_map(&uniform.name) => {
                    let facts = TextureFacts::PBR_DEFAULT;
                    let fits = !compute
                        && PbrDefaults::has_slot(&uniform.name)
                        && check_texture(&uniform.name, &slot, &facts, self.features).is_ok();
                    if !fits {
                        return Err(refuse_unloaded(&uniform.name));
                    }
                }
                // An unset PBR map takes its default, which a compute pass never binds.
                // One set to a texture this context doesn't hold, removed or from another
                // Renderer, is refused.
                None if !compute && meta.id.id == 0 && PbrDefaults::has_slot(&uniform.name) => {
                    let facts = TextureFacts::PBR_DEFAULT;
                    check_texture(&uniform.name, &slot, &facts, self.features)?
                }
                None => return Err(report_missing(&uniform.name, meta)),
            }
        }
        Ok(())
    }

    /// Refuses storage the device can't bind: a storage texture format or access it lacks,
    /// a storage buffer the vertex stage reads, and storage the fragment stage writes.
    pub(in crate::core::renderer) fn check_storage(
        &self,
        name: &str,
        slot: &Slot,
    ) -> Result<(), Refusal> {
        let visibility = slot.entry.visibility;
        let writes = match slot.entry.ty {
            BindingType::Buffer {
                ty: BufferBindingType::Storage { read_only },
                ..
            } => {
                if visibility.contains(ShaderStages::VERTEX) {
                    require(name, self.downlevel, DownlevelFlags::VERTEX_STORAGE)?;
                }
                !read_only
            }
            BindingType::StorageTexture { access, format, .. } => {
                self.check_storage_format(name, format, access)?;
                access != StorageTextureAccess::ReadOnly
            }
            _ => return Ok(()),
        };
        if writes && visibility.contains(ShaderStages::FRAGMENT) {
            require(
                name,
                self.downlevel,
                DownlevelFlags::FRAGMENT_WRITABLE_STORAGE,
            )?;
        }
        Ok(())
    }

    /// Refuses an external texture slot on a device without `EXTERNAL_TEXTURE`.
    fn check_external(&self, name: &str, slot: &Slot) -> Result<(), Refusal> {
        let BindingType::ExternalTexture = slot.entry.ty else {
            return Ok(());
        };
        let missing = wgpu::Features::EXTERNAL_TEXTURE - self.features;
        if missing.is_empty() {
            return Ok(());
        }
        Err(Refusal::Feature {
            item: name.to_string(),
            feature: missing.to_string(),
        })
    }

    /// Refuses a storage texture `format` the device can't bind with `access`. A feature
    /// it lacks comes first, `TEXTURE_ATOMIC` for atomic access included, and is named by its flag.
    fn check_storage_format(
        &self,
        name: &str,
        format: wgpu::TextureFormat,
        access: StorageTextureAccess,
    ) -> Result<(), Refusal> {
        let needed = match access {
            StorageTextureAccess::Atomic => {
                format.required_features() | wgpu::Features::TEXTURE_ATOMIC
            }
            _ => format.required_features(),
        };
        let missing = needed - self.features;
        if !missing.is_empty() {
            return Err(Refusal::Feature {
                item: name.to_string(),
                feature: format!("{missing} for a {format:?} storage texture"),
            });
        }
        let features = format_features(self, format);
        let flag = match access {
            StorageTextureAccess::WriteOnly => wgpu::TextureFormatFeatureFlags::STORAGE_WRITE_ONLY,
            StorageTextureAccess::ReadOnly => wgpu::TextureFormatFeatureFlags::STORAGE_READ_ONLY,
            StorageTextureAccess::ReadWrite => wgpu::TextureFormatFeatureFlags::STORAGE_READ_WRITE,
            StorageTextureAccess::Atomic => wgpu::TextureFormatFeatureFlags::STORAGE_ATOMIC,
        };
        let binds = features
            .allowed_usages
            .contains(wgpu::TextureUsages::STORAGE_BINDING);
        if !binds || !features.flags.contains(flag) {
            return Err(Refusal::Feature {
                item: name.to_string(),
                feature: format!("{access:?} storage access to {format:?}"),
            });
        }
        Ok(())
    }

    /// Refuses a shader module this device can't compile.
    /// GL layouts and measured light roots read the shader's own module,
    /// before padding renames a struct. The validator reads the module the pipeline compiles,
    /// and the browser layouts read it with its overrides at their defaults, as `pick_source`
    /// writes it. It comes back in that form, with its validation.
    fn check_module(
        &self,
        shader: &ShaderObject,
        layout: &Layout,
        lights: Option<LightPath>,
    ) -> Result<Result<(naga::Module, ModuleInfo), Refusal>, RendererError> {
        let pad = self.aligned_uniform_bindings.load(Ordering::Relaxed);
        let uniform_lights = lights.and_then(|path| path.uniform_lights());
        if let Err(refusal) = self.check_layouts(&shader.module) {
            return Ok(Err(refusal));
        }
        if let Err(refusal) = check_measured(shader, uniform_lights) {
            return Ok(Err(refusal));
        }
        let module = build_module(shader, layout, pad, uniform_lights)?;
        let mut validator = wgpu_naga_bridge::create_validator(
            self.features,
            self.downlevel,
            ValidationFlags::all(),
        );
        let info = match validator.validate(&module) {
            Ok(info) => info,
            Err(error) => return Ok(Err(self.refuse_invalid(&module, &error))),
        };
        let constants = naga::back::PipelineConstants::default();
        let (module, info) = match naga::back::pipeline_constants::process_overrides(
            &module, &info, None, &constants,
        ) {
            Ok((resolved, info)) => (resolved.into_owned(), info.into_owned()),
            Err(error) => return Ok(Err(refuse_module(&error))),
        };
        if self.writes_wgsl.load(Ordering::Relaxed)
            && let Err(loss) = write_layouts(&module, &info)
        {
            return Ok(Err(refuse_layout(loss)));
        }
        Ok(Ok((module, info)))
    }

    /// The refusal of `module`, which the device's validator refused with `error`:
    /// the candidate features the device lacks that let it pass, named as wgpu flags,
    /// or naga's report when no candidate the device lacks would make the module pass.
    fn refuse_invalid(&self, module: &naga::Module, error: &dyn std::error::Error) -> Refusal {
        let missing = find_missing(module, self.features, self.downlevel);
        if missing.is_empty() {
            return refuse_module(error);
        }
        Refusal::Feature {
            item: "the shader".into(),
            feature: missing.to_string(),
        }
    }

    /// Refuses on a GL backend a buffer struct whose layout `@size` or `@align` sets.
    /// naga writes such a struct into a std140 block member by member, at the offsets its
    /// member types give, so its explicit layout can't hold there.
    fn check_layouts(&self, module: &naga::Module) -> Result<(), Refusal> {
        if self.backend != wgpu::Backend::Gl {
            return Ok(());
        }
        match list_explicit(module)
            .ok()
            .and_then(|names| names.into_iter().next())
        {
            Some(name) => Err(Refusal::Feature {
                item: format!("struct `{name}`"),
                feature: "@size and @align offsets in a std140 block".into(),
            }),
            None => Ok(()),
        }
    }

    /// Refuses a compute shader on a device without compute, a workgroup past the limits,
    /// and more workgroup memory than the device holds. `module` has its overrides set,
    /// so an override that sizes a workgroup or its memory is checked too.
    fn check_compute_stage(&self, module: &naga::Module, info: &ModuleInfo) -> Result<(), Refusal> {
        require(
            "the compute shader",
            self.downlevel,
            DownlevelFlags::COMPUTE_SHADERS,
        )?;
        let compute = |(_, entry): &(usize, &naga::EntryPoint)| entry.stage == ShaderStage::Compute;
        let Some((index, entry)) = module.entry_points.iter().enumerate().find(compute) else {
            return Ok(());
        };
        let item = format!("`{}`", entry.name);
        let limits = &self.limits;
        let maxes = [
            (
                limits.max_compute_workgroup_size_x,
                "max_compute_workgroup_size_x",
            ),
            (
                limits.max_compute_workgroup_size_y,
                "max_compute_workgroup_size_y",
            ),
            (
                limits.max_compute_workgroup_size_z,
                "max_compute_workgroup_size_z",
            ),
        ];
        for (size, (max, limit)) in entry.workgroup_size.iter().zip(maxes) {
            check_limit(&item, limit, u64::from(*size), u64::from(max))?;
        }
        let invocations = entry
            .workgroup_size
            .iter()
            .map(|&size| u64::from(size))
            .product();
        let max = u64::from(limits.max_compute_invocations_per_workgroup);
        check_limit(
            &item,
            "max_compute_invocations_per_workgroup",
            invocations,
            max,
        )?;
        let memory = measure_workgroup(module, info.get_entry_point(index));
        let max = u64::from(limits.max_compute_workgroup_storage_size);
        check_limit(&item, "max_compute_workgroup_storage_size", memory, max)
    }
}

/// Refuses a shader that measures its light roots with `arrayLength` on a device that
/// takes lights through a uniform block of `uniform_lights`, where nothing can measure them.
fn check_measured(shader: &ShaderObject, uniform_lights: Option<u32>) -> Result<(), Refusal> {
    let measured = shader
        .light_roots
        .as_ref()
        .is_some_and(|roots| roots.is_measured());
    if uniform_lights.is_none() || !measured {
        return Ok(());
    }
    Err(Refusal::Feature {
        item: "a shader that measures `lights` or `light_grid` with `arrayLength`".into(),
        feature: "clustered lights in storage buffers".into(),
    })
}

/// The bytes of workgroup memory the entry point `uses` reaches, each variable
/// rounded up to 16 bytes, as WebGPU counts them.
fn measure_workgroup(module: &naga::Module, uses: &naga::valid::FunctionInfo) -> u64 {
    let mut layouter = naga::proc::Layouter::default();
    if layouter.update(module.to_ctx()).is_err() {
        return 0;
    }
    module
        .global_variables
        .iter()
        .filter(|(handle, global)| {
            global.space == naga::AddressSpace::WorkGroup && !uses[*handle].is_empty()
        })
        .map(|(_, global)| wgpu::util::align_to(u64::from(layouter[global.ty].size), 16))
        .sum()
}

/// Refuses a value past the device's `max` for `limit`.
fn check_limit(item: &str, limit: &str, value: u64, max: u64) -> Result<(), Refusal> {
    if value <= max {
        return Ok(());
    }
    Err(Refusal::Limit {
        item: item.to_string(),
        limit: limit.to_string(),
        value,
        max,
    })
}

/// Refuses `item` on a device whose downlevel flags `downlevel` lack `flag`.
fn require(item: &str, downlevel: DownlevelFlags, flag: DownlevelFlags) -> Result<(), Refusal> {
    if downlevel.contains(flag) {
        return Ok(());
    }
    let names: Vec<&str> = flag.iter_names().map(|(name, _)| name).collect();
    Err(Refusal::Feature {
        item: item.to_string(),
        feature: names.join(" | "),
    })
}

/// The refusal of a module the device's shader validator refused with `error`.
fn refuse_module(error: &dyn std::error::Error) -> Refusal {
    Refusal::Feature {
        item: "the shader".into(),
        feature: format!(
            "what the device's shader validator refuses: {}",
            describe(error)
        ),
    }
}

/// The candidate features missing from `features` that let `module` pass,
/// each of them needed, or none at all when even every candidate falls short.
/// The walk drops the last declared flag first, so `SUBGROUP_VERTEX`, whose naga capability
/// holds `SUBGROUP`'s, stays only for a vertex stage, and that order decides which set is kept.
fn find_missing(
    module: &naga::Module,
    features: wgpu::Features,
    downlevel: DownlevelFlags,
) -> wgpu::Features {
    let passes = |extra: wgpu::Features| {
        wgpu_naga_bridge::create_validator(features | extra, downlevel, ValidationFlags::all())
            .validate(module)
            .is_ok()
    };
    let mut missing = (CANDIDATES - features)
        .iter()
        .filter(|flag| !features_to_naga_capabilities(*flag, DownlevelFlags::empty()).is_empty())
        .fold(wgpu::Features::empty(), |set, flag| set | flag);
    if missing.is_empty() || !passes(missing) {
        return wgpu::Features::empty();
    }
    let flags: Vec<wgpu::Features> = missing.iter().collect();
    for flag in flags.into_iter().rev() {
        if passes(missing - flag) {
            missing.remove(flag);
        }
    }
    missing
}

/// The refusal for a module whose explicit layouts the WGSL the browser's WebGPU gets can't keep.
/// It names the struct as the GL refusal does, and says where that text moves it.
pub(in crate::core::renderer) fn refuse_layout(loss: LayoutLoss) -> Refusal {
    match loss {
        LayoutLoss::Moved { name, reason } => Refusal::Feature {
            item: format!("struct `{name}`"),
            feature: format!(
                "@size and @align offsets in the WGSL wgpu writes for the browser ({reason})"
            ),
        },
        other => Refusal::Feature {
            item: "the shader".into(),
            feature: format!(
                "WGSL that naga can write for the browser ({})",
                describe(&other)
            ),
        },
    }
}

/// How a refusal names `slot`: by its root, and as a lowered uniform for an immediate root.
fn describe_slot(layout: &Layout, slot: &Slot) -> String {
    let (group, binding) = (slot.group, slot.entry.binding);
    match &layout.push {
        Some(PushMode::Fallback {
            group: lowered,
            bindings,
        }) if *lowered == group && bindings.contains_key(&slot.name) => {
            format!(
                "immediate root '{}' as a uniform at @group({group}) @binding({binding})",
                slot.name
            )
        }
        _ => format!("'{}' at @group({group}) @binding({binding})", slot.name),
    }
}

/// Refuses a slot past the device's groups, bindings or buffer sizes.
pub(in crate::core::renderer) fn check_slot(
    name: &str,
    slot: &Slot,
    limits: &wgpu::Limits,
) -> Result<(), Refusal> {
    let groups = u64::from(slot.group) + 1;
    check_limit(
        name,
        "max_bind_groups",
        groups,
        u64::from(limits.max_bind_groups),
    )?;
    let bindings = u64::from(slot.entry.binding) + 1;
    let max = u64::from(limits.max_bindings_per_bind_group);
    check_limit(name, "max_bindings_per_bind_group", bindings, max)?;
    let BindingType::Buffer {
        ty,
        min_binding_size: Some(size),
        ..
    } = slot.entry.ty
    else {
        return Ok(());
    };
    match ty {
        // The uniform pool binds each upload padded to the device's offset alignment.
        BufferBindingType::Uniform => {
            let align = u64::from(limits.min_uniform_buffer_offset_alignment.max(16));
            let bound = wgpu::util::align_to(size.get(), align);
            let max = limits.max_uniform_buffer_binding_size;
            check_limit(name, "max_uniform_buffer_binding_size", bound, max)
        }
        BufferBindingType::Storage { .. } => check_storage_size(name, size.get(), limits),
    }
}

/// Refuses a storage root of `size` bytes past the device's binding or buffer size.
pub(in crate::core::renderer) fn check_storage_size(
    name: &str,
    size: u64,
    limits: &wgpu::Limits,
) -> Result<(), Refusal> {
    let max = limits.max_storage_buffer_binding_size;
    check_limit(name, "max_storage_buffer_binding_size", size, max)?;
    check_limit(name, "max_buffer_size", size, limits.max_buffer_size)
}

/// The kinds of binding a stage counts against its limits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    UniformBuffer,
    StorageBuffer,
    SampledTexture,
    Sampler,
    StorageTexture,
}

impl Kind {
    /// How many bindings of this kind `ty` counts as, as wgpu counts them:
    /// an external texture is four sampled textures, a sampler and a uniform buffer.
    fn count(self, ty: &BindingType) -> u64 {
        let kind = match ty {
            BindingType::ExternalTexture => {
                return match self {
                    Kind::SampledTexture => 4,
                    Kind::Sampler | Kind::UniformBuffer => 1,
                    Kind::StorageBuffer | Kind::StorageTexture => 0,
                };
            }
            BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                ..
            } => Kind::UniformBuffer,
            BindingType::Buffer { .. } => Kind::StorageBuffer,
            BindingType::Texture { .. } => Kind::SampledTexture,
            BindingType::Sampler(_) => Kind::Sampler,
            BindingType::StorageTexture { .. } => Kind::StorageTexture,
            _ => return 0,
        };
        u64::from(kind == self)
    }

    /// The limit on this kind in one stage, and its name.
    fn limit(self, limits: &wgpu::Limits) -> (u32, &'static str) {
        match self {
            Kind::UniformBuffer => (
                limits.max_uniform_buffers_per_shader_stage,
                "max_uniform_buffers_per_shader_stage",
            ),
            Kind::StorageBuffer => (
                limits.max_storage_buffers_per_shader_stage,
                "max_storage_buffers_per_shader_stage",
            ),
            Kind::SampledTexture => (
                limits.max_sampled_textures_per_shader_stage,
                "max_sampled_textures_per_shader_stage",
            ),
            Kind::Sampler => (
                limits.max_samplers_per_shader_stage,
                "max_samplers_per_shader_stage",
            ),
            Kind::StorageTexture => (
                limits.max_storage_textures_per_shader_stage,
                "max_storage_textures_per_shader_stage",
            ),
        }
    }
}

/// Refuses more bindings of one kind in a stage than the device takes.
/// Each binding counts in every stage it is visible to, as wgpu counts it,
/// and buffers of both kinds count together, an external texture's uniform buffer included.
fn check_counts(slots: &[Slot], limits: &wgpu::Limits) -> Result<(), Refusal> {
    let stages = [
        (ShaderStages::VERTEX, "the vertex stage"),
        (ShaderStages::FRAGMENT, "the fragment stage"),
        (ShaderStages::COMPUTE, "the compute stage"),
    ];
    let kinds = [
        Kind::UniformBuffer,
        Kind::StorageBuffer,
        Kind::SampledTexture,
        Kind::Sampler,
        Kind::StorageTexture,
    ];
    for (stage, item) in stages {
        let visible: Vec<&BindingType> = slots
            .iter()
            .filter(|slot| slot.entry.visibility.contains(stage))
            .map(|slot| &slot.entry.ty)
            .collect();
        let count = |kind: Kind| -> u64 { visible.iter().map(|ty| kind.count(ty)).sum() };
        for kind in kinds {
            let (max, limit) = kind.limit(limits);
            check_limit(item, limit, count(kind), u64::from(max))?;
        }
        let buffers = count(Kind::UniformBuffer) + count(Kind::StorageBuffer);
        let max = u64::from(limits.max_buffers_and_acceleration_structures_per_shader_stage);
        check_limit(
            item,
            "max_buffers_and_acceleration_structures_per_shader_stage",
            buffers,
            max,
        )?;
    }
    Ok(())
}

/// Refuses a render shader without the vertex and fragment entry points a render pass runs.
fn check_entries(shader: &ShaderObject) -> Result<(), Refusal> {
    for (stage, name) in [
        (ShaderStage::Vertex, "@vertex"),
        (ShaderStage::Fragment, "@fragment"),
    ] {
        if shader.find_entry_point(stage).is_none() {
            return Err(Refusal::Entry { stage: name.into() });
        }
    }
    Ok(())
}

/// Refuses the Material map in slot `name`, which this Renderer holds no copy of
/// and whose PBR default can't stand in. The web's `render` uploads nothing, so `load`
/// comes first there. Native `render` loads first, so it meets only a map set during it.
fn refuse_unloaded(name: &str) -> RendererError {
    let found = match cfg!(wasm) {
        true => "a map this Renderer hasn't loaded yet; call load first",
        false => "a map set while this render ran, which the next render uploads",
    };
    RendererError::BindingError {
        uniform: name.to_string(),
        expected: "a texture".into(),
        found: found.into(),
    }
}

/// Refuses a texture the slot `name` can't take, by the rules wgpu binds it with.
pub(in crate::core::renderer) fn check_texture(
    name: &str,
    slot: &BindingType,
    texture: &TextureFacts,
    features: wgpu::Features,
) -> Result<(), RendererError> {
    let wrong = |expected: String, found: String| RendererError::BindingError {
        uniform: name.to_string(),
        expected,
        found,
    };
    let TextureFacts {
        format,
        usage,
        dimension,
        samples,
        levels,
    } = *texture;
    match *slot {
        BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled,
        } => {
            if !usage.contains(wgpu::TextureUsages::TEXTURE_BINDING) {
                let expected = "a texture with TEXTURE_BINDING usage".into();
                return Err(wrong(expected, format!("usage {usage:?}")));
            }
            check_view(name, view_dimension, dimension)?;
            if multisampled != (samples > 1) {
                let expected = match multisampled {
                    true => "a multisampled texture",
                    false => "a single-sampled texture",
                };
                return Err(wrong(expected.into(), format!("{samples} samples")));
            }
            let found = format.sample_type(None, Some(features));
            if !fits_sample_type(sample_type, found) {
                let found = match found {
                    Some(found) => format!("{format:?}, which samples as {found:?}"),
                    None => format!("{format:?}, which no texture slot samples"),
                };
                return Err(wrong(
                    format!("a texture that samples as {sample_type:?}"),
                    found,
                ));
            }
            Ok(())
        }
        BindingType::StorageTexture {
            format: declared,
            view_dimension,
            ..
        } => {
            if !usage.contains(wgpu::TextureUsages::STORAGE_BINDING) {
                let expected = "a texture with STORAGE_BINDING usage".into();
                return Err(wrong(expected, format!("usage {usage:?}")));
            }
            if format != declared {
                return Err(wrong(format!("{declared:?}"), format!("{format:?}")));
            }
            check_view(name, view_dimension, dimension)?;
            if levels != 1 {
                return Err(wrong(
                    "one mip level".into(),
                    format!("{levels} mip levels"),
                ));
            }
            Ok(())
        }
        // The slot binds the base level alone, so a texture of any mip count fits.
        BindingType::ExternalTexture => {
            if !usage.contains(wgpu::TextureUsages::TEXTURE_BINDING) {
                let expected = "a texture with TEXTURE_BINDING usage".into();
                return Err(wrong(expected, format!("usage {usage:?}")));
            }
            check_view(name, wgpu::TextureViewDimension::D2, dimension)?;
            if samples != 1 {
                let expected = "a single-sampled texture".into();
                return Err(wrong(expected, format!("{samples} samples")));
            }
            if !EXTERNAL_FORMATS.contains(&format) {
                let expected = "an Rgba8Unorm, Bgra8Unorm or Rgba16Float texture".into();
                return Err(wrong(expected, format!("{format:?}")));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The formats wgpu binds in an external texture slot.
const EXTERNAL_FORMATS: [wgpu::TextureFormat; 3] = [
    wgpu::TextureFormat::Rgba8Unorm,
    wgpu::TextureFormat::Bgra8Unorm,
    wgpu::TextureFormat::Rgba16Float,
];

/// Refuses a texture whose view has another dimension than the slot. A FragmentColor
/// texture's view is a 1D, 2D or 3D view of all of it, so a cube or array slot takes none.
fn check_view(
    name: &str,
    slot: wgpu::TextureViewDimension,
    view: wgpu::TextureViewDimension,
) -> Result<(), RendererError> {
    if slot == view {
        return Ok(());
    }
    use wgpu::TextureViewDimension as View;
    let expected = match slot {
        View::Cube | View::CubeArray | View::D2Array => {
            format!("a {slot:?} view, which no FragmentColor texture makes yet")
        }
        _ => format!("a {slot:?} texture"),
    };
    Err(RendererError::BindingError {
        uniform: name.to_string(),
        expected,
        found: format!("a {view:?} texture"),
    })
}

/// Whether a texture that samples as `found` fills a slot that samples as `slot`.
/// An unfilterable float slot also takes filterable floats and depth.
fn fits_sample_type(slot: wgpu::TextureSampleType, found: Option<wgpu::TextureSampleType>) -> bool {
    use wgpu::TextureSampleType as Sample;
    matches!(
        (slot, found),
        (Sample::Uint, Some(Sample::Uint))
            | (Sample::Sint, Some(Sample::Sint))
            | (Sample::Depth, Some(Sample::Depth))
            | (
                Sample::Float { filterable: false },
                Some(Sample::Float { .. })
            )
            | (Sample::Float { filterable: false }, Some(Sample::Depth))
            | (
                Sample::Float { filterable: true },
                Some(Sample::Float { filterable: true })
            )
    )
}
