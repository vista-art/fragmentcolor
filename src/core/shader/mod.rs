//! `Shader`, and `ShaderObject`, the module, uniforms and meshes a shader keeps.

mod alpha_mode;
pub use alpha_mode::AlphaMode;
pub(crate) mod error;
use crate::geometry::MeshObject;
use crate::texture::{Registration, TextureId};
use crate::{Mesh, PassObject, Renderable, Vertex};
use dashmap::DashMap;
pub use error::{Diagnostic, ShaderError, SourceLocation};
use lsp_doc::lsp_doc;
use naga::{
    Module,
    valid::{Capabilities, ValidationFlags, Validator},
};
use parking_lot::{Mutex, RwLock};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

#[cfg(python)]
use pyo3::prelude::*;
#[cfg(wasm)]
use wasm_bindgen::prelude::*;

mod source;
use source::defaults::*;
use source::joined::Joined;
pub(crate) mod uniforms;
pub(crate) use uniforms::bytes::{Claims, Place, RootSize, Sizing, UniformStorage};
pub(crate) use uniforms::bytes::{align_ranges, split_root};
pub(crate) use uniforms::*;
pub use uniforms::{
    ArrayElement, PushEntry, StorageAccess, StorageEntry, StructField, StructShape, UniformData,
};

pub use source::{ShaderInput, ShaderPart};

pub(crate) use uniforms::input::{UniformInput, is_whole_in, refuse_shape};

mod mesh_attach;
use mesh_attach::Preview;
mod pushes;
mod reflection;
mod set_queue;
use reflection::{check_samplers, hash, parse_uniforms};
pub(crate) use reflection::{create_validator, parse_wgsl, validate_module};
use set_queue::{PendingUpdate, SetQueue};
mod vertex_inputs;
use vertex_inputs::build_wgsl_from_vertex;

mod rewrites;
pub(crate) use rewrites::immediates::lower_immediates;
pub(crate) use rewrites::struct_layouts::{LayoutLoss, list_explicit, name_entries, write_layouts};
pub(in crate::core) mod lights;
use lights::roots::LightRoots;
pub(crate) use lights::{ShaderLights, lower_cap, share_light};
mod platform;
#[cfg(wasm)]
pub(crate) use platform::web::read_alpha_mode;
use uniforms::bytes::*;

/// The hash of a shader source.
pub type ShaderHash = [u8; 32];

/// The key of the ambient term in both light root shapes.
const AMBIENT_KEY: &str = "lights.ambient";

#[cfg_attr(wasm, wasm_bindgen)]
#[cfg_attr(python, pyclass(from_py_object))]
#[cfg_attr(mobile, derive(uniffi::Object))]
#[derive(Debug, Clone)]
#[lsp_doc("docs/api/core/shader/shader.md")]
pub struct Shader {
    pub(crate) pass: Arc<PassObject>,
    pub(crate) object: Arc<ShaderObject>,
}

crate::impl_fc_kind!(Shader, "Shader");

impl Default for Shader {
    #[lsp_doc("docs/api/core/shader/default.md")]
    fn default() -> Self {
        Self::new(DEFAULT_SHADER).expect("SAFETY: DEFAULT_SHADER is built-in")
    }
}

impl From<Arc<ShaderObject>> for Shader {
    fn from(object: Arc<ShaderObject>) -> Self {
        let pass = Arc::new(PassObject::from(object.clone()));
        Self { pass, object }
    }
}

impl Shader {
    #[lsp_doc("docs/api/core/shader/new.md")]
    pub fn new(input: impl Into<ShaderInput>) -> Result<Self, ShaderError> {
        Ok(Self::from(source::blocking::resolve(input.into())?))
    }

    /// Async constructor: resolve each part of `input` by fetching URLs and
    /// registry slugs over the network, reading file paths, or using raw WGSL
    /// source verbatim. Parts are deduplicated by source hash and concatenated
    /// in order before being compiled.
    ///
    /// Use this method when one or more parts of the shader must be fetched
    /// from the network. On WASM this is the *only* way to compose shaders
    /// from remote URLs because constructors cannot be async. Python blocks
    /// the calling thread (via `pollster::block_on`); Swift and Kotlin
    /// await it as a uniffi async method.
    #[lsp_doc("docs/api/core/shader/fetch.md")]
    pub async fn fetch(input: impl Into<ShaderInput>) -> Result<Self, ShaderError> {
        Ok(Self::from(source::resolve(input.into()).await?))
    }

    #[lsp_doc("docs/api/core/shader/set.md")]
    pub fn set(&self, key: &str, value: impl Into<UniformData>) -> Result<(), ShaderError> {
        self.object.set(key, value)
    }

    #[lsp_doc("docs/api/core/shader/get.md")]
    pub fn get<T: From<UniformData>>(&self, key: &str) -> Result<T, ShaderError> {
        Ok(self.object.get_uniform_data(key)?.into())
    }

    #[lsp_doc("docs/api/core/shader/list_uniforms.md")]
    pub fn list_uniforms(&self) -> Vec<String> {
        self.object.list_uniforms()
    }

    #[lsp_doc("docs/api/core/shader/list_keys.md")]
    pub fn list_keys(&self) -> Vec<String> {
        self.object.list_keys()
    }

    #[lsp_doc("docs/api/core/shader/from_vertex.md")]
    pub fn from_vertex(vertex: &Vertex) -> Result<Self, ShaderError> {
        Ok(Self::from(Arc::new(ShaderObject::from_vertex(vertex)?)))
    }

    #[lsp_doc("docs/api/core/shader/from_mesh.md")]
    pub fn from_mesh(mesh: &Mesh) -> Result<Self, ShaderError> {
        Ok(Self::from(Arc::new(ShaderObject::from_mesh(mesh)?)))
    }

    #[lsp_doc("docs/api/core/shader/add_mesh.md")]
    pub fn add_mesh(&self, mesh: &Mesh) -> Result<(), ShaderError> {
        self.object.add_mesh(mesh.object.clone())
    }

    #[lsp_doc("docs/api/core/shader/remove_mesh.md")]
    pub fn remove_mesh(&self, mesh: &Mesh) {
        self.object.remove_mesh(&mesh.object);
    }

    #[lsp_doc("docs/api/core/shader/remove_meshes.md")]
    pub fn remove_meshes<'list, I>(&self, list: I)
    where
        I: IntoIterator<Item = &'list Mesh>,
    {
        for mesh in list {
            self.object.remove_mesh(&mesh.object);
        }
    }

    #[lsp_doc("docs/api/core/shader/clear_meshes.md")]
    pub fn clear_meshes(&self) {
        self.object.clear_meshes();
    }

    #[lsp_doc("docs/api/core/shader/validate_mesh.md")]
    pub fn validate_mesh(&self, mesh: &Mesh) -> Result<(), ShaderError> {
        self.object.validate_mesh(&mesh.object)
    }

    #[lsp_doc("docs/api/core/shader/is_compute.md")]
    pub fn is_compute(&self) -> bool {
        self.object.is_compute()
    }

    #[lsp_doc("docs/api/core/shader/set_registry.md")]
    pub fn set_registry(base_url: &str) {
        source::registry::set_registry(base_url);
    }

    #[lsp_doc("docs/api/core/shader/alpha_mode.md")]
    pub fn alpha_mode(&self, mode: AlphaMode) -> Self {
        self.object.set_alpha_mode(mode);
        self.clone()
    }

    #[lsp_doc("docs/api/core/shader/double_sided.md")]
    pub fn double_sided(&self, value: bool) -> Self {
        self.object.set_double_sided(value);
        self.clone()
    }
}

/// FragmentColor's Shader internal implementation.
///
/// The ShaderObject is wrapped in an Arc and managed by the Shader struct.
/// This allows it to be shared between multiple passes and render pipelines.
///
/// `alpha_mode` and `double_sided` are pipeline state.
/// `Shader::alpha_mode` and `Shader::double_sided` set them,
/// as do the material setters of the same names. The renderer reads both
/// into the `RenderPipelineKey`, which gives each combination a pipeline of its own.
#[derive(Debug)]
pub(crate) struct ShaderObject {
    /// Tells this shader from every other one, so a mesh keeps
    /// what each attached shader reads apart from the others.
    pub(crate) id: u64,
    pub(crate) hash: ShaderHash,
    pub(crate) module: Module,
    /// WGSL text the module was parsed from. Feeds the uniform padding
    /// pass, which rewrites declarations by source span.
    pub(crate) source: String,
    /// Module with uniform bindings padded to 16-byte multiples, built on
    /// first use by a backend that requires it. `None` when no binding
    /// needs padding or the rewrite fails.
    padded: OnceLock<Option<Module>>,
    pub(crate) storage: RwLock<UniformStorage>,
    /// The names of the storage roots, in order.
    pub(crate) roots: Box<[Arc<str>]>,
    pub(crate) total_bytes: u64,
    /// The sets made while the storage was busy. Its lock is taken last, for one call.
    pub(crate) pending: Mutex<SetQueue>,
    pub(crate) meshes: RwLock<Vec<Arc<MeshObject>>>,
    pub(crate) alpha_mode: RwLock<AlphaMode>,
    pub(crate) double_sided: RwLock<bool>,
    /// The `lights` and `light_grid` roots the renderer fills, when the shader declares them.
    pub(crate) light_roots: Option<LightRoots>,
    /// The lights that reach this shader and its ambient term.
    pub(crate) lights: RwLock<ShaderLights>,
    /// Modules with the light roots lowered to a uniform block, by light count and padding.
    lowered: RwLock<HashMap<(u32, bool), Module>>,
    /// The texture uniforms filled from a source the shader keeps, such as the Material's
    /// lazy maps. Nothing drains them: each Renderer that loads one uploads a copy of its own.
    pub(crate) maps: RwLock<Vec<uniforms::texture_maps::TextureMap>>,
    /// The explicit textures bound to texture uniforms, by uniform name. Holding their
    /// registrations keeps them in the registry after their handles drop. A key is here
    /// or in `maps`, never in both.
    pub(crate) bound_textures: DashMap<String, Arc<Registration>>,
    /// Held while a texture uniform is written, made a map or bound, and while a flush
    /// applies the queue, so a setter call lands before or after each of those, never between.
    pub(crate) texture_writes: Mutex<()>,
    /// The mesh the quick view draws with this shader, and the mesh generation that
    /// last passed this shader's checks.
    preview: Mutex<Option<Preview>>,
    /// The values `push` kept because their keys can't hold them, by key,
    /// which every render reports until a value of the key lands.
    refused: RwLock<BTreeMap<String, UniformInput>>,
}

impl Drop for ShaderObject {
    /// Each mesh this shader holds stops checking for what it reads.
    fn drop(&mut self) {
        for mesh in self.meshes.get_mut().iter() {
            mesh.detach(self.id);
        }
    }
}

/// What a texture write lets go of: the bound registration and the map's texture.
/// The caller drops it after `texture_writes`, so no GPU copy is freed under that lock.
type Released = (
    Option<Arc<Registration>>,
    Option<Arc<uniforms::texture_maps::MapTexture>>,
);

impl Default for ShaderObject {
    fn default() -> Self {
        Self::new(DEFAULT_SHADER).expect("SAFETY: DEFAULT_SHADER is a known-good built-in")
    }
}

impl ShaderObject {
    /// Create a Shader object from a WGSL source string.
    /// (alias to `ShaderObject::wgsl(shader_source)`).
    ///
    /// GLSL is also supported, but you need to provide both vertex and fragment shaders:
    /// `Shader::glsl(vertex_source, fragment_source)`.
    pub fn new(source: &str) -> Result<Self, ShaderError> {
        Self::wgsl(source)
    }

    /// Sets a uniform value through `set_input`, which shapes and checks it against the key's
    /// declared type, so every caller gets the rules `Shader::set` gives. A whole struct, array,
    /// buffer shape or sampler has no loose form, and is refused: set a struct one field at a time.
    pub fn set(&self, key: &str, value: impl Into<UniformData>) -> Result<(), ShaderError> {
        match UniformInput::try_from(value.into()) {
            Ok(input) => self.set_input(key, input),
            Err(shape) => Err(refuse_shape(key, &shape)),
        }
    }

    /// Writes `value` under `key`, or queues it in `pending` when the storage is busy.
    fn write_slot(&self, key: &str, value: UniformData) -> Result<(), ShaderError> {
        if let Some(mut storage) = self.storage.try_write() {
            self.pending.lock().remove(key);
            storage.update(key, &value, Place::now(false))?;
        } else {
            let update = PendingUpdate::Value(value);
            self.pending.lock().push(key, update, false);
        }
        Ok(())
    }

    /// Sets a uniform from a loose value, shaped to the key's declared WGSL type,
    /// and ends the refusal `push` kept for the key. A texture waits on `texture_writes`,
    /// which a texture write and a flush hold, and so does a set that applies the queue.
    /// Nothing waits for the storage: when
    /// it's busy the update is queued, shaped when a read lock is free, so a type error
    /// still surfaces here in the common case. A set that finds the storage free applies
    /// the queue first, so the sets of one thread land in the order it made them.
    pub(crate) fn set_input(&self, key: &str, input: UniformInput) -> Result<(), ShaderError> {
        if self.routes_ambient(key) {
            let UniformData::Vec3(color) = input.resolve(key, &UniformData::Vec3(vec![0.0; 3]))?
            else {
                return Err(ShaderError::TypeMismatch(AMBIENT_KEY.into()));
            };
            let [red, green, blue] = color[..] else {
                return Err(ShaderError::TypeMismatch(AMBIENT_KEY.into()));
            };
            self.set_ambient([red, green, blue]);
            self.end_refusal(key);
            return Ok(());
        }
        let texture = match &input {
            UniformInput::Texture(id) => Some(*id),
            _ => None,
        };
        let bytes = matches!(input, UniformInput::Bytes(_));
        let writing = texture.map(|_| self.texture_writes.lock());
        if let Some(id) = texture {
            self.check_bind(key, id)?;
        }
        if let Some(mut storage) = self.storage.try_write() {
            // A texture key overlaps no other key, and `writing` holds the lock a flush takes.
            if texture.is_none() {
                self.apply_updates(&mut storage, |_| {});
            }
            let value = storage.shape_input(key, input)?;
            self.pending.lock().remove(key);
            // The storage is held here, so the places of one shader's sets rise in the order they land.
            let place = Place::now(bytes && storage.can_grow(key));
            storage.update(key, &value, place)?;
        } else {
            let storage = self.storage.try_read();
            let own = bytes && storage.as_ref().is_none_or(|storage| storage.can_grow(key));
            let update = match storage {
                Some(storage) if self.awaits_item(&storage, key) => PendingUpdate::Input(input),
                Some(storage) => PendingUpdate::Value(storage.shape_input(key, input)?),
                None => PendingUpdate::Input(input),
            };
            self.pending.lock().push(key, update, own);
        }
        let released = texture.map(|id| self.bind_texture(key, id));
        drop(writing);
        drop(released);
        self.end_refusal(key);
        Ok(())
    }

    /// Whether `key` names an item past the end of a runtime-sized array
    /// that a queued set may make longer.
    fn awaits_item(&self, storage: &UniformStorage, key: &str) -> bool {
        matches!(
            storage.shape(key),
            Err(ShaderError::IndexOutOfBounds { .. })
        ) && storage.can_grow(key)
            && !self.pending.lock().is_empty()
    }

    /// Shapes `input` to `key`'s declared type, as `set_input` does, and writes nothing.
    /// It waits for a write on another thread, as `get_uniform_data` does.
    pub(crate) fn check_input(&self, key: &str, input: &UniformInput) -> Result<(), ShaderError> {
        let storage = self.storage.read();
        self.shape_input(&storage, key, input)
    }

    /// Drops the value `push` kept for `key`, once a value of the key lands.
    fn end_refusal(&self, key: &str) {
        if self.refused.read().contains_key(key) {
            self.refused.write().remove(key);
        }
    }

    /// Shapes `input` to `key` in `storage`, or to the ambient term the light roots keep.
    fn shape_input(
        &self,
        storage: &UniformStorage,
        key: &str,
        input: &UniformInput,
    ) -> Result<(), ShaderError> {
        if self.routes_ambient(key) {
            let ambient = UniformData::Vec3(vec![0.0; 3]);
            return input.clone().resolve(key, &ambient).map(drop);
        }
        storage.shape_input(key, input.clone()).map(drop)
    }

    /// Whether `key` is the ambient term of light roots, which the shader keeps beside its lights.
    fn routes_ambient(&self, key: &str) -> bool {
        key == AMBIENT_KEY && self.light_roots.is_some()
    }

    /// Holds the texture `id` names for `key` and ends the key's map, unless `id` is
    /// that map's own. Returns the registration bound before and the texture of the map it ended.
    fn bind_texture(&self, key: &str, id: TextureId) -> Released {
        let bound = match Registration::find(id) {
            Some(registration) => self.bound_textures.insert(key.to_string(), registration),
            None => self
                .bound_textures
                .remove(key)
                .map(|(_, registration)| registration),
        };
        (bound, self.remove_map(key, id))
    }

    // getters
    /// List all the uniforms in the shader.
    pub fn list_uniforms(&self) -> Vec<String> {
        // Blocking read to avoid empty lists under contention; writers use try_write
        let storage = self.storage.read();
        storage.list()
    }

    /// List all available keys in the shader.
    pub fn list_keys(&self) -> Vec<String> {
        if let Some(storage) = self.storage.try_read() {
            storage.keys()
        } else {
            log::warn!("Shader storage is busy, returning empty uniform keys list");
            Vec::new()
        }
    }

    /// Create a basic Shader from a vertex.
    pub fn from_vertex(vertex: &Vertex) -> Result<Self, ShaderError> {
        Self::new(&build_wgsl_from_vertex(vertex))
    }

    /// Create a shader from a mesh's first vertex, with the mesh attached.
    /// An empty mesh, and a mesh the shader refuses, fail.
    pub fn from_mesh(mesh: &Mesh) -> Result<Self, ShaderError> {
        let first = mesh.object.verts.read().first().cloned();
        let Some(vertex) = first else {
            return Err(ShaderError::InvalidKey(
                "Mesh has no vertices, and Shader::from_mesh builds a shader from the first one"
                    .into(),
            ));
        };
        let shader = Self::from_vertex(&vertex)?;
        shader.add_mesh(mesh.object.clone())?;
        Ok(shader)
    }

    /// Sets the alpha mode this shader's pipelines use.
    /// `Shader::alpha_mode` and the materials' `alpha_mode` call it,
    /// and the renderer reads it into the `RenderPipelineKey`. See [`AlphaMode`].
    pub(crate) fn set_alpha_mode(&self, mode: AlphaMode) {
        *self.alpha_mode.write() = mode;
    }

    /// Set the pipeline-state double-sided flag for this shader. Called by
    /// `Shader::double_sided` and the materials' `double_sided`; the renderer reads it to flip the
    /// `cull_mode` and key it into the pipeline cache.
    pub(crate) fn set_double_sided(&self, value: bool) {
        *self.double_sided.write() = value;
    }

    /// Reads the current value of `key` from the CPU-side bytes, in the key's declared shape.
    ///
    /// Takes a blocking read lock, which waits briefly for any in-flight `set`.
    /// The lock is released before returning, so `let v = get(); set(v)` is safe.
    /// Structs, arrays, and buffer roots read as raw bytes. See [`UniformData::decode`].
    pub fn get_uniform_data(&self, key: &str) -> Result<UniformData, ShaderError> {
        if self.routes_ambient(key) {
            return Ok(UniformData::Vec3(self.ambient().to_vec()));
        }
        let storage = self.storage.read();
        let slot = storage.shape(key)?;
        let bytes = storage
            .get_bytes(key)
            .ok_or_else(|| ShaderError::InvalidKey(key.into()))?;
        Ok(slot.decode(bytes))
    }

    /// The bytes `key` covers in the buffer of `size` bytes behind its storage root.
    pub(crate) fn locate_storage(
        &self,
        key: &str,
        size: Option<u64>,
    ) -> Result<Option<StorageSlice>, ShaderError> {
        self.storage.read().locate_storage(key, size)
    }

    /// The entry point a pipeline runs for `stage`: the first one declared.
    pub(crate) fn find_entry_point(&self, stage: naga::ShaderStage) -> Option<&naga::EntryPoint> {
        self.module
            .entry_points
            .iter()
            .find(|entry_point| entry_point.stage == stage)
    }

    /// Tells weather the shader is a compute shader.
    pub fn is_compute(&self) -> bool {
        self.module
            .entry_points
            .iter()
            .any(|entry_point| entry_point.stage == naga::ShaderStage::Compute)
    }

    /// Create a Shader object from a WGSL source.
    pub fn wgsl(source: &str) -> Result<Self, ShaderError> {
        Self::compile(Joined::from(source))
    }

    /// Create a Shader object from WGSL `parts`, joined in order,
    /// with the directives each later part opens with at the top.
    pub(crate) fn join(parts: &[&str]) -> Result<Self, ShaderError> {
        Self::compile(Joined::join(parts))
    }

    /// Create a Shader object from the joined WGSL `wgsl`.
    fn compile(wgsl: Joined) -> Result<Self, ShaderError> {
        let mut module = wgsl.parse()?;
        let info = wgsl.validate(&module)?;
        rewrites::immediates::check_immediates(&module)?;
        check_samplers(&module, &info)?;

        let light_roots = lights::roots::find_roots(&module, &info)?;
        let filled = light_roots
            .as_ref()
            .map(LightRoots::handles)
            .unwrap_or_default();
        let uniforms = parse_uniforms(&module, &info, &filled, &wgsl)?;
        let storage = UniformStorage::new(&uniforms)?;
        let roots = storage.list_roots();
        let hash = hash(&wgsl.text);

        let mut total_bytes = 0;
        for uniform in uniforms.values() {
            let size = uniform.data.size() as u64;
            let aligned = wgpu::util::align_to(size, 256);
            total_bytes += aligned;
        }
        // After every read of `info`, whose type facts don't cover a type this adds.
        rewrites::half_type::register_half(&mut module, &info);

        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let object = Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            hash,
            module,
            source: wgsl.text,
            padded: OnceLock::new(),
            storage: RwLock::new(storage),
            roots,
            total_bytes,
            pending: Mutex::default(),
            meshes: RwLock::new(Vec::new()),
            alpha_mode: RwLock::new(AlphaMode::default()),
            // Single-sided, glTF 2.0's default: back faces are culled, with
            // counter-clockwise winding as the front, until `double_sided(true)`.
            double_sided: RwLock::new(false),
            maps: RwLock::new(Vec::new()),
            light_roots,
            lights: RwLock::new(ShaderLights::default()),
            lowered: RwLock::new(HashMap::new()),
            bound_textures: DashMap::new(),
            texture_writes: Mutex::new(()),
            preview: Mutex::new(None),
            refused: RwLock::default(),
        };
        // Refuses vertex inputs no mesh can feed, such as two with one name.
        object.reflect_vertex_inputs()?;
        Ok(object)
    }

    /// The module a pipeline compiles on a device that takes lights through a
    /// uniform block of `uniform_lights` lights, or through storage when `None`.
    pub(crate) fn lower_module(
        &self,
        pad_uniforms: bool,
        uniform_lights: Option<u32>,
    ) -> Result<Cow<'_, Module>, ShaderError> {
        let module = self.module_for_pipeline(pad_uniforms);
        let (Some(count), Some(roots)) = (uniform_lights, self.light_roots.as_ref()) else {
            return Ok(Cow::Borrowed(module));
        };
        let key = (count, pad_uniforms);
        if let Some(lowered) = self.lowered.read().get(&key) {
            return Ok(Cow::Owned(lowered.clone()));
        }
        let lowered = lights::roots::lower_roots(module, roots, count)?;
        self.lowered.write().insert(key, lowered.clone());
        Ok(Cow::Owned(lowered))
    }

    /// Module to compile for a pipeline. Backends that reject uniform
    /// bindings not aligned to 16 bytes get the padded variant.
    pub(crate) fn module_for_pipeline(&self, pad_uniforms: bool) -> &Module {
        if !pad_uniforms {
            return &self.module;
        }
        self.padded
            .get_or_init(|| {
                let padded =
                    rewrites::uniform_padding::pad_uniform_blocks(&self.source, &self.module)?;
                match naga::front::wgsl::parse_str(&padded) {
                    Ok(module) => {
                        let mut validator =
                            Validator::new(ValidationFlags::all(), Capabilities::all());
                        match validator.validate(&module) {
                            Ok(_) => Some(module),
                            Err(e) => {
                                log::warn!("padded uniform module failed validation: {e}");
                                None
                            }
                        }
                    }
                    Err(e) => {
                        log::warn!("padded uniform source failed to parse: {e}");
                        None
                    }
                }
            })
            .as_ref()
            .unwrap_or(&self.module)
    }

    /// Get a uniform value as Uniform struct.
    ///
    /// Blocking read for the same reason as `get_uniform_data`,
    /// so the render path and the shader's own code never fail under contention.
    pub(crate) fn get_uniform(&self, key: &str) -> Result<Uniform, ShaderError> {
        let storage = self.storage.read();
        let uniform = storage
            .get(key)
            .ok_or(ShaderError::UniformNotFound(key.into()))?;
        Ok(uniform.clone())
    }

    /// Applies the queued updates when the storage is free, or leaves them queued.
    ///
    /// A caller that needs every update applied calls it until `pending` is empty.
    pub(crate) fn flush_pending(&self) {
        self.apply_queue(|_| {});
    }

    /// Applies the queued updates before a render reads the shader, so a value whose `set`
    /// returned before the render draws in it. It waits for the storage, which another
    /// thread's `set` or another Renderer's upload holds only for its copy.
    pub(crate) fn drain_pending(&self) {
        if !self.pending.lock().is_empty() {
            self.apply_updates(&mut self.storage.write(), |_| {});
        }
    }

    /// The flush, calling `taken` with each key once its update has left the queue.
    fn apply_queue(&self, taken: impl FnMut(&str)) {
        if self.pending.lock().is_empty() {
            return;
        }
        if let Some(mut storage) = self.storage.try_write() {
            self.apply_updates(&mut storage, taken);
        }
    }

    /// Applies the queued updates to `storage`, in the order they came.
    ///
    /// Every update leaves the queue before the first one applies, so a set that lands
    /// meanwhile stays queued for the next flush. It holds `texture_writes` until it
    /// ends, so a texture setter or a new map waits for it.
    fn apply_updates(&self, storage: &mut UniformStorage, mut taken: impl FnMut(&str)) {
        if self.pending.lock().is_empty() {
            return;
        }
        let _writing = self.texture_writes.lock();
        let updates = self.pending.lock().take();
        for (key, place, update) in updates {
            taken(&key);
            let value = match update {
                PendingUpdate::Value(value) => Ok(value),
                PendingUpdate::Input(input) => storage.shape_input(&key, input),
            };
            if let Err(error) = value.and_then(|value| storage.update(&key, &value, place)) {
                log::warn!("flush_pending: dropping update for '{key}': {error}");
            }
        }
    }
}

impl Renderable for Shader {
    fn passes(&self) -> Arc<[Arc<PassObject>]> {
        vec![self.pass.clone()].into()
    }
    fn roots(&self) -> Arc<[Arc<PassObject>]> {
        vec![self.pass.clone()].into()
    }
}

crate::impl_js_bridge!(Shader, ShaderError);

impl TryFrom<&str> for Shader {
    type Error = ShaderError;
    fn try_from(source: &str) -> Result<Self, Self::Error> {
        Self::new(source)
    }
}

impl TryFrom<String> for Shader {
    type Error = ShaderError;
    fn try_from(source: String) -> Result<Self, Self::Error> {
        Self::new(&source)
    }
}

impl TryFrom<&String> for Shader {
    type Error = ShaderError;
    fn try_from(source: &String) -> Result<Self, Self::Error> {
        Self::new(source.as_str())
    }
}

#[cfg(test)]
mod tests;
