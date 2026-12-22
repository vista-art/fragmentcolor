//! `UniformStorage`: the CPU bytes of every uniform,
//! storage and immediate root, and the keys that address them.

use std::collections::{BinaryHeap, HashMap};
use std::mem;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use crate::ShaderError;

use super::input::{UniformInput, refuse_count};
use super::runtime_array::{RuntimeArray, WORD, read_stride};

use super::{ArrayElement, PushEntry, StorageEntry, StructField, StructShape};
use super::{Uniform, UniformData};

#[derive(Debug, Clone)]
pub(crate) struct UniformStorage {
    pub(crate) uniform_bytes: Vec<u8>,
    pub(crate) uniforms: HashMap<String, (u32, u32, Uniform)>, // (offset, size, original data)
    // CPU-side blobs for storage buffers, by root name
    storage_blobs: HashMap<String, StorageBlob>,
    // What changed in each storage root on the CPU, and how far each buffer behind it has caught up.
    storage_changes: HashMap<String, StorageChanges>,
    // CPU-side blobs for push constants: root name -> raw bytes
    pub(crate) push_blobs: HashMap<String, Vec<u8>>,
}

/// The bytes a storage key covers, as a `range` in a buffer of `size` bytes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StorageSlice {
    pub size: u64,
    pub range: Range<u64>,
}

/// The place of a `set` in time, which orders the sets of every shader that shares a root.
///
/// A set of raw bytes, the only kind that gives an array its length, takes a place of its own.
/// Any other set shares the latest one taken, so it comes after those bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place(u64);

/// The latest place a set of raw bytes took.
static LATEST_PLACE: AtomicU64 = AtomicU64::new(0);

impl Place {
    /// The place of a set made now. `bytes` says whether it holds raw bytes.
    pub(crate) fn now(bytes: bool) -> Self {
        Self(match bytes {
            true => LATEST_PLACE.fetch_add(1, Ordering::Relaxed) + 1,
            false => LATEST_PLACE.load(Ordering::Relaxed),
        })
    }
}

/// What gives a storage root its size, the weakest claim first.
///
/// Shaders that declare one root share its buffer, so their claims decide what it holds.
/// The latest set gives a runtime-sized array its length and its items,
/// and a shader with a weaker claim takes the length the buffer has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Sizing {
    /// A runtime-sized array no `set` gave a length.
    Unset,
    /// The types the shader declares.
    Declared,
    /// The bytes a `set` gave a runtime-sized array.
    Set(Place),
}

/// The newest bytes a storage root holds, in a shader's copy or in a buffer.
/// An older set never replaces them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Claims {
    /// What gave the root its size, and a runtime-sized array its items.
    pub sizing: Sizing,
    /// The last set that replaced the fields before a runtime-sized array all at once.
    pub fields: Place,
}

impl Claims {
    /// The newer of each claim.
    pub(crate) fn merge(self, other: Self) -> Self {
        Self {
            sizing: self.sizing.max(other.sizing),
            fields: self.fields.max(other.fields),
        }
    }

    /// Whether a set at `place` is older than what these claims hold from `start` on,
    /// in a root whose runtime-sized array starts at `offset`.
    fn outdate(&self, place: Place, start: usize, offset: usize) -> bool {
        match start < offset {
            true => self.fields > place,
            false => self.sizing > Sizing::Set(place),
        }
    }
}

/// The buffer a shader asks for behind a storage root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RootSize {
    /// The bytes that hold the shader's own copy, in whole words.
    pub size: u64,
    /// The least bytes the root binds at.
    pub least: u64,
    /// The whole words before a runtime-sized array, or all of them for declared types.
    pub head: u64,
    pub claims: Claims,
}

/// The CPU bytes of one storage root.
#[derive(Debug, Clone)]
struct StorageBlob {
    bytes: Vec<u8>,
    /// The runtime-sized array the root is, or ends in.
    array: Option<RuntimeArray>,
    claims: Claims,
}

impl StorageBlob {
    /// The zero bytes of the storage root `name`. A runtime-sized array starts at the fewest items it binds.
    fn new(name: &str, entry: &StorageEntry) -> Result<Self, ShaderError> {
        let array = RuntimeArray::find(entry);
        let (size, sizing) = match &array {
            Some(array) => (array.trim(0), Sizing::Unset),
            None => (entry.span as usize, Sizing::Declared),
        };
        Ok(Self {
            bytes: allocate_zeros(name, size)?,
            array,
            claims: Claims {
                sizing,
                fields: Place::default(),
            },
        })
    }

    /// Replaces the bytes from `lead` to the end with a set made at `place`: the items of `array`,
    /// which give it its length, and the fields before it when `lead` is 0.
    /// The fields or the items a newer set replaced stay. Returns whether each changed.
    fn resize(
        &mut self,
        array: RuntimeArray,
        key: &str,
        lead: usize,
        bytes: &[u8],
        place: Place,
    ) -> Result<(bool, bool), ShaderError> {
        array.check(key, lead, bytes.len())?;
        let (fields, items) = bytes.split_at(array.offset - lead);
        let newer_fields = !fields.is_empty() && place > self.claims.fields;
        let newer_items = Sizing::Set(place) > self.claims.sizing;
        if newer_fields {
            self.bytes[..array.offset].copy_from_slice(fields);
            self.claims.fields = place;
        }
        if newer_items {
            self.bytes.truncate(array.offset);
            self.bytes.extend_from_slice(items);
            self.claims.sizing = Sizing::Set(place);
        }
        Ok((newer_fields, newer_items))
    }

    fn measure(&self) -> RootSize {
        let bytes = self.bytes.len();
        let (size, least, head) = match &self.array {
            Some(array) => (array.bind(bytes), array.bind(0), array.offset),
            None => (bytes, bytes, bytes.next_multiple_of(WORD)),
        };
        RootSize {
            size: size.next_multiple_of(WORD) as u64,
            least: least.next_multiple_of(WORD) as u64,
            head: (head - head % WORD) as u64,
            claims: self.claims,
        }
    }
}

impl UniformStorage {
    /// Create a new UniformStorage from a HashMap of key->Uniform
    pub(crate) fn new(uniforms: &HashMap<String, Uniform>) -> Result<Self, ShaderError> {
        let mut storage = Self {
            uniform_bytes: Vec::new(),
            uniforms: HashMap::new(),
            storage_blobs: HashMap::new(),
            storage_changes: HashMap::new(),
            push_blobs: HashMap::new(),
        };

        storage.extend(uniforms)?;

        Ok(storage)
    }

    /// Extend the block with a HashMap of key->UniformData
    fn extend(&mut self, uniforms: &HashMap<String, Uniform>) -> Result<(), ShaderError> {
        for uniform in uniforms.values() {
            self.add_uniform(uniform)?;
        }
        Ok(())
    }

    /// Add a single uniform to the storage.
    ///
    /// Uniforms are cached by name. A Struct uniform will be flattened as bytes.
    ///
    /// We will index both the uniform name and its fields with the dot notation.
    /// For example, for a struct uniform named `light` with fields `position` and `color`,
    /// we will index the uniform as `light` and the fields as `light.position` and `light.color`.
    /// Array elements are not indexed. A key like `u.items[2].v` resolves through `locate_key`.
    pub(crate) fn add_uniform(&mut self, uniform: &Uniform) -> Result<(), ShaderError> {
        // For storage buffers AND push constants, we keep a separate CPU blob
        // and do not write to uniform_bytes.
        // For other value types, append to uniform_bytes and index by offset.
        let is_storage = matches!(uniform.data, UniformData::Storage(_));
        let is_push = matches!(uniform.data, UniformData::PushConstant(_));
        // A root with bytes of its own starts at their first one.
        let base_offset = match is_storage || is_push {
            true => 0,
            false => self.uniform_bytes.len() as u32,
        };
        if !is_storage && !is_push {
            // Reflected values are all zero, so the root starts as zero bytes.
            let size = uniform.data.size() as usize;
            reserve(&mut self.uniform_bytes, &uniform.name, size)?;
            self.uniform_bytes.resize(base_offset as usize + size, 0);
        }

        // Determine span for indexing; push constants report 0 via size(),
        // so compute explicitly.
        let mut index_size = uniform.data.size();
        if let UniformData::PushConstant(data) = &uniform.data
            && let Some(PushEntry { span, .. }) = data.first()
        {
            index_size = *span;
        }

        self.uniforms.insert(
            uniform.name.clone(),
            (base_offset, index_size, uniform.clone()),
        );

        // If the Uniform is a struct, we also index its fields to allow granular access
        if let UniformData::Struct(StructShape { fields, .. }) = &uniform.data {
            for StructField {
                offset: field_offset,
                name: field_name,
                ty: field,
            } in fields
            {
                let Some(field_data) = field.first() else {
                    continue;
                };
                let key = format!("{}.{}", uniform.name, field_name);
                self.uniforms.insert(
                    key.clone(),
                    (
                        base_offset + field_offset,
                        field_data.size(),
                        Uniform {
                            name: key.clone(),
                            group: uniform.group,
                            binding: uniform.binding,
                            stages: uniform.stages,
                            data: field_data.clone(),
                        },
                    ),
                );
            }
        }

        // Storage buffers have their own GPU buffer; create a CPU blob and index fields with offsets
        if let UniformData::Storage(data) = &uniform.data
            && let Some(entry @ StorageEntry { inner, span, .. }) = data.first()
        {
            self.storage_blobs.insert(
                uniform.name.clone(),
                StorageBlob::new(&uniform.name, entry)?,
            );

            // Index fields with their declared offsets relative to the storage blob
            if let Some(inner_shape) = inner.first()
                && let UniformData::Struct(StructShape { fields, .. }) = inner_shape
            {
                for StructField {
                    offset: field_offset,
                    name: field_name,
                    ty: field,
                } in fields
                {
                    let Some(field_data) = field.first() else {
                        continue;
                    };
                    let key = format!("{}.{}", uniform.name, field_name);
                    self.uniforms.insert(
                        key.clone(),
                        (
                            *field_offset,
                            field_data.size(),
                            Uniform {
                                name: key,
                                group: uniform.group,
                                binding: uniform.binding,
                                stages: uniform.stages,
                                data: field_data.clone(),
                            },
                        ),
                    );
                }
            }
            // Also ensure the top-level storage buffer entry is present with offset 0
            self.uniforms.insert(
                uniform.name.clone(),
                (
                    0,
                    *span,
                    Uniform {
                        name: uniform.name.clone(),
                        group: uniform.group,
                        binding: uniform.binding,
                        stages: uniform.stages,
                        data: uniform.data.clone(),
                    },
                ),
            );
        }

        // Push constants: maintain a per-root CPU blob similar to storage
        if let UniformData::PushConstant(data) = &uniform.data
            && let Some(PushEntry { inner, span }) = data.iter().next()
        {
            let zeros = allocate_zeros(&uniform.name, *span as usize)?;
            self.push_blobs.insert(uniform.name.clone(), zeros);

            // Index fields for direct access if it's a struct
            if let Some(inner_shape) = inner.first()
                && let UniformData::Struct(StructShape { fields, .. }) = inner_shape
            {
                for StructField {
                    offset: field_offset,
                    name: field_name,
                    ty: field,
                } in fields
                {
                    let Some(field_data) = field.first() else {
                        continue;
                    };
                    let key = format!("{}.{}", uniform.name, field_name);
                    self.uniforms.insert(
                        key.clone(),
                        (
                            *field_offset,
                            field_data.size(),
                            Uniform {
                                name: key,
                                group: uniform.group,
                                binding: uniform.binding,
                                stages: uniform.stages,
                                data: field_data.clone(),
                            },
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    /// Shapes `input` to the type declared for `key`.
    /// Bytes for a runtime-sized array, or for the root that ends in it, hold whole items.
    pub(crate) fn shape_input(
        &self,
        key: &str,
        input: UniformInput,
    ) -> Result<UniformData, ShaderError> {
        let slot = self.shape(key)?;
        let array = match &input {
            UniformInput::Bytes(_) => self.find_array(key),
            _ => None,
        };
        match (input, array) {
            (UniformInput::Bytes(bytes), Some((array, lead))) => {
                array.check(key, lead, bytes.len())?;
                Ok(UniformData::Bytes(bytes))
            }
            (input, _) => input.resolve(key, slot),
        }
    }

    /// The runtime-sized array that bytes for `key` give a length, and where those bytes
    /// start in its root. `key` names the array or its whole root.
    fn find_array(&self, key: &str) -> Option<(RuntimeArray, usize)> {
        if let Some(blob) = self.storage_blobs.get(key) {
            return blob.array.map(|array| (array, 0));
        }
        let (_, _, uniform) = self.uniforms.get(key)?;
        read_stride(&uniform.data)?;
        let array = self.storage_blobs.get(split_root(key))?.array?;
        Some((array, array.offset))
    }

    /// Whether `key` reaches into a root that ends in a runtime-sized array,
    /// where a set of its bytes can give an item the place it lacks.
    pub(crate) fn can_grow(&self, key: &str) -> bool {
        let blob = self.storage_blobs.get(split_root(key));
        blob.is_some_and(|blob| blob.array.is_some())
    }

    /// Update a single uniform with a set made at `place`
    pub fn update(
        &mut self,
        key: &str,
        value: &UniformData,
        place: Place,
    ) -> Result<(), ShaderError> {
        if let UniformData::Bytes(bytes) = value {
            return self.write_bytes(key, bytes, place);
        }
        if let Some((_, _, uniform)) = self.uniforms.get_mut(key) {
            // A texture takes the incoming id and keeps the slot's reflected metadata.
            // Id 0 unsets the slot.
            if let (UniformData::Texture(existing), UniformData::Texture(incoming)) =
                (&mut uniform.data, value)
            {
                existing.id = incoming.id;
                return Ok(());
            }
            if mem::discriminant(value) != mem::discriminant(&uniform.data) {
                return Err(ShaderError::TypeMismatch(key.into()));
            }
            uniform.data = value.clone();
        } else if mem::discriminant(value) != mem::discriminant(self.shape(key)?) {
            // An item of an array, such as "data.arr[3].field" or "u[2]", has no entry of its own.
            return Err(ShaderError::TypeMismatch(key.into()));
        }
        let (root, blob, range) = self.locate_bytes(key, None)?;
        let bytes = value.to_bytes();
        if bytes.len() != range.len() {
            return Err(ShaderError::TypeMismatch(key.into()));
        }
        self.write_range(key, root, blob, range, &bytes, place)
    }

    /// Writes raw bytes over `key`, a whole root, a field or an item, in the layout the GPU reads.
    /// The key keeps its declared type, so a typed set or get of it works as before.
    fn write_bytes(&mut self, key: &str, bytes: &[u8], place: Place) -> Result<(), ShaderError> {
        if let Some((array, lead)) = self.find_array(key) {
            let root = split_root(key);
            let blob = self
                .storage_blobs
                .get_mut(root)
                .ok_or_else(|| ShaderError::UniformNotFound(root.into()))?;
            let (fields, items) = blob.resize(array, key, lead, bytes, place)?;
            // The claim carries every item to each buffer, so the log keeps the fields alone.
            if items && let Some(changes) = self.storage_changes.get_mut(root) {
                changes.forget(array.offset.next_multiple_of(WORD));
            }
            if fields {
                mark_storage(&mut self.storage_changes, root, 0..array.offset, place);
            }
            return Ok(());
        }
        let (root, blob, range) = self.locate_bytes(key, None)?;
        if bytes.len() != range.len() {
            return Err(refuse_count(key, range.len(), bytes.len()));
        }
        self.write_range(key, root, blob, range, bytes, place)
    }

    /// Copies `bytes`, set at `place`, over `range` of the root `root`, and records the change
    /// to a storage root. Newer bytes that already replaced the range stay.
    fn write_range(
        &mut self,
        key: &str,
        root: &str,
        blob: Blob,
        range: Range<usize>,
        bytes: &[u8],
        place: Place,
    ) -> Result<(), ShaderError> {
        let array = match blob {
            Blob::Storage => self.storage_blobs.get(root).and_then(|blob| {
                let array = blob.array?;
                Some((array.offset, blob.claims))
            }),
            _ => None,
        };
        if array.is_some_and(|(offset, claims)| claims.outdate(place, range.start, offset)) {
            return Ok(());
        }
        let target = match blob {
            Blob::Uniform => Some(&mut self.uniform_bytes),
            Blob::Storage => self.storage_blobs.get_mut(root).map(|blob| &mut blob.bytes),
            Blob::Push => self.push_blobs.get_mut(root),
        };
        target
            .and_then(|target| target.get_mut(range.clone()))
            .ok_or_else(|| ShaderError::InvalidKey(key.into()))?
            .copy_from_slice(bytes);
        if blob == Blob::Storage {
            // Declared types share no items by claim, so their changes need no place.
            let place = array.map_or(Place::default(), |_| place);
            mark_storage(&mut self.storage_changes, root, range, place);
        }
        Ok(())
    }

    /// Where the bytes of `key` live: its root, the blob that holds the root, and their range there.
    /// `held` is the bytes a storage root holds in place of the shader's own copy, as its buffer does.
    fn locate_bytes<'key>(
        &self,
        key: &'key str,
        held: Option<usize>,
    ) -> Result<(&'key str, Blob, Range<usize>), ShaderError> {
        let root = split_root(key);
        let Some((offset, size, uniform)) = self.uniforms.get(key) else {
            let (blob, start, leaf) = self.locate_key(key, held)?;
            let end = start.saturating_add(leaf.size() as usize);
            return Ok((root, blob, start..end));
        };
        let start = *offset as usize;
        let end = start.saturating_add(*size as usize);
        if let Some(blob) = self.storage_blobs.get(root) {
            // A root and a runtime-sized array both run to the root's last byte.
            let open = root == key || read_stride(&uniform.data).is_some();
            let end = match open {
                true => held.unwrap_or(blob.bytes.len()),
                false => end,
            };
            return Ok((root, Blob::Storage, start..end));
        }
        let blob = match self.push_blobs.contains_key(root) {
            true => Blob::Push,
            false => Blob::Uniform,
        };
        Ok((root, blob, start..end))
    }

    /// The buffer the shader asks for behind the storage root `root`.
    pub(crate) fn measure_root(&self, root: &str) -> Option<RootSize> {
        self.storage_blobs.get(root).map(StorageBlob::measure)
    }

    /// The names of the storage roots.
    pub(crate) fn list_roots(&self) -> Vec<String> {
        self.storage_blobs.keys().cloned().collect()
    }

    /// The bytes `key` covers in the buffer behind its storage root, or `None` when the
    /// shader declares no storage root of that name. `size` is the buffer's size,
    /// which gives a runtime-sized array its length there, whatever the shader's copy holds.
    pub(crate) fn locate_storage(
        &self,
        key: &str,
        size: Option<u64>,
    ) -> Result<Option<StorageSlice>, ShaderError> {
        let Some(blob) = self.storage_blobs.get(split_root(key)) else {
            return Ok(None);
        };
        let need = blob.measure();
        let (size, held) = match (&blob.array, size) {
            (Some(array), Some(size)) => (size.max(need.least), Some(array.trim(size as usize))),
            _ => (need.size, None),
        };
        let (_, _, range) = self.locate_bytes(key, held)?;
        let range = range.start as u64..range.end as u64;
        Ok(Some(StorageSlice { size, range }))
    }

    /// The declared type of `key`, including nested and indexed keys like `buf.items[2].v`.
    pub(crate) fn shape(&self, key: &str) -> Result<&UniformData, ShaderError> {
        if let Some((_, _, uniform)) = self.uniforms.get(key) {
            return Ok(&uniform.data);
        }
        self.locate_key(key, None).map(|(_, _, leaf)| leaf)
    }

    /// Finds a key that the index does not hold by walking its root's declared shape.
    /// Returns the root's blob, with the key's byte offset in that blob and its type.
    fn locate_key(
        &self,
        key: &str,
        held: Option<usize>,
    ) -> Result<(Blob, usize, &UniformData), ShaderError> {
        let (root, parts) = parse_key(key)?;
        let (root_offset, _, uniform) = self
            .uniforms
            .get(root)
            .ok_or_else(|| ShaderError::UniformNotFound(root.into()))?;
        let (blob, base, shape) = match &uniform.data {
            UniformData::Storage(data) => (
                Blob::Storage,
                0,
                data.first()
                    .and_then(|StorageEntry { inner, .. }| inner.first()),
            ),
            UniformData::PushConstant(data) => (
                Blob::Push,
                0,
                data.first()
                    .and_then(|PushEntry { inner, .. }| inner.first()),
            ),
            other => (Blob::Uniform, *root_offset as usize, Some(other)),
        };
        let shape = shape.ok_or_else(|| ShaderError::InvalidKey(key.into()))?;
        let own = self.storage_blobs.get(root).map(|blob| blob.bytes.len());
        let (offset, leaf) = locate(shape, &parts, key, held.or(own).unwrap_or(0))?;
        Ok((blob, base.saturating_add(offset), leaf))
    }

    /// List all top-level uniforms
    pub fn list(&self) -> Vec<String> {
        self.uniforms
            .keys()
            .filter(|k| !k.contains('.'))
            .cloned()
            .collect()
    }

    /// List all uniform keys
    pub fn keys(&self) -> Vec<String> {
        self.uniforms.keys().cloned().collect()
    }

    /// Get a uniform by key
    pub fn get(&self, key: &str) -> Option<&Uniform> {
        if let Some((_, _, uniform)) = self.uniforms.get(key) {
            Some(uniform)
        } else {
            None
        }
    }

    /// Get a uniform as bytes by key
    pub fn get_bytes(&self, key: &str) -> Option<&[u8]> {
        let (root, blob, range) = self.locate_bytes(key, None).ok()?;
        let source = match blob {
            Blob::Uniform => &self.uniform_bytes,
            Blob::Storage => &self.storage_blobs.get(root)?.bytes,
            Blob::Push => self.push_blobs.get(root)?,
        };
        source.get(range)
    }

    /// The word ranges of the storage root `root` that the buffer with the id `buffer` lacks.
    ///
    /// A buffer this shader uploaded to lacks the bytes set since that upload.
    /// One it never uploaded to, which another shader created, lacks each
    /// byte this shader ever set, and only those, so what the other shader keeps
    /// there stays. Ranges come sorted and apart, each starting and ending on a word,
    /// so the last one can reach past a root whose size isn't a multiple of 4, into its padding.
    pub(crate) fn list_changes(&self, root: &str, buffer: u64) -> Vec<Range<usize>> {
        self.storage_changes
            .get(root)
            .map_or_else(Vec::new, |changes| changes.list(buffer))
    }

    /// The changes to the storage root `root` that the buffer with the id `buffer` lacks, within
    /// its `size` bytes. It holds what `held` claims, so changes older than that stay out.
    /// A set made while a runtime-sized array was longer can reach past the buffer's end.
    pub(crate) fn list_missing(
        &self,
        root: &str,
        buffer: u64,
        held: Claims,
        size: u64,
    ) -> Vec<Range<usize>> {
        let array = self.storage_blobs.get(root).and_then(|blob| blob.array);
        let Some(RuntimeArray { offset, .. }) = array else {
            return self.list_changes(root, buffer);
        };
        let Some(changes) = self.storage_changes.get(root) else {
            return Vec::new();
        };
        let missing = changes.list_since(buffer).iter();
        let newer = missing
            .filter(|change| !held.outdate(change.place, change.range.start, offset))
            .map(|change| change.range.start..change.range.end.min(size as usize));
        merge_ranges(newer.filter(|range| !range.is_empty()).collect())
    }

    /// Records that `buffer` holds every change to the storage root `root`
    /// after an upload or its creation. `token` lives as long as the buffer,
    /// so the next upload forgets a buffer that a Renderer replaced or dropped.
    pub(crate) fn record_upload(&mut self, root: &str, buffer: u64, token: &Arc<()>) {
        self.storage_changes
            .entry(root.to_string())
            .or_default()
            .record(buffer, token);
    }
}

/// Reserves `size` more bytes in `bytes` for the root `name`, refusing a size the process can't hold.
fn reserve(bytes: &mut Vec<u8>, name: &str, size: usize) -> Result<(), ShaderError> {
    bytes.try_reserve_exact(size).map_err(|_| {
        ShaderError::TypeMismatch(format!(
            "{name}: {size} bytes is more memory than this process can hold"
        ))
    })
}

/// `span` zero bytes for the root `name`. A reservation probes for the memory first,
/// and `vec!` then asks the allocator for zeroed pages, which stay untouched until written.
fn allocate_zeros(name: &str, span: usize) -> Result<Vec<u8>, ShaderError> {
    reserve(&mut Vec::new(), name, span)?;
    Ok(vec![0u8; span])
}

/// The changes to one storage root, and how far each buffer behind it has caught up.
///
/// Each set takes the current epoch, and each upload ends one. A buffer holds
/// every change up to the epoch of its last upload, so it takes only the words
/// set after that, and never takes the CPU copy over what a compute pass wrote.
#[derive(Debug, Clone, Default)]
struct StorageChanges {
    /// Each set, as whole 4-byte words and the epoch it came in, in epoch order.
    log: Vec<Change>,
    /// How many entries the last compaction left, so the log compacts again once it doubles.
    compacted: usize,
    /// The epoch of the sets made now.
    epoch: u64,
    /// The oldest epoch a live buffer holds. Compaction raises older entries to it.
    floor: u64,
    /// How far each live buffer has caught up, by buffer id.
    buffers: HashMap<u64, Seen>,
}

/// One set of a storage root: the words it changed, the epoch it came in, and its place
/// among the sets of every shader, which only a root with a runtime-sized array needs.
#[derive(Debug, Clone)]
struct Change {
    range: Range<usize>,
    epoch: u64,
    place: Place,
}

/// How far one buffer has caught up.
#[derive(Debug, Clone)]
struct Seen {
    /// The buffer holds every change up to this epoch.
    epoch: u64,
    /// Dies with the buffer, so its entry can go.
    token: Weak<()>,
}

impl StorageChanges {
    /// Records that a set made at `place` changed the words in `range`.
    /// The log compacts once it doubles, so sets with no upload between them keep it short.
    fn mark(&mut self, range: Range<usize>, place: Place) {
        let epoch = self.epoch;
        self.log.push(Change {
            range,
            epoch,
            place,
        });
        if self.log.len() > (self.compacted * 2).max(64) {
            self.log = compact(mem::take(&mut self.log), self.floor);
            self.compacted = self.log.len();
        }
    }

    /// Forgets the changes from the word at `start` on, which something newer replaces.
    fn forget(&mut self, start: usize) {
        self.log.retain_mut(|change| {
            change.range.end = change.range.end.min(start);
            !change.range.is_empty()
        });
    }

    /// The ranges `buffer` lacks, sorted and apart:
    /// the ones set after its last upload, or every one ever set for a buffer that never took one.
    fn list(&self, buffer: u64) -> Vec<Range<usize>> {
        let changes = self.list_since(buffer).iter();
        merge_ranges(changes.map(|change| change.range.clone()).collect())
    }

    /// The log from the first change `buffer` lacks.
    fn list_since(&self, buffer: u64) -> &[Change] {
        let first = self.buffers.get(&buffer).map_or(0, |seen| {
            self.log
                .partition_point(|change| change.epoch <= seen.epoch)
        });
        self.log.get(first..).unwrap_or_default()
    }

    /// Records that `buffer` holds every change so far, and starts a new epoch. It forgets
    /// the buffers that are gone, and raises the floor to the oldest epoch a live buffer holds.
    fn record(&mut self, buffer: u64, token: &Arc<()>) {
        let token = Arc::downgrade(token);
        let epoch = self.epoch;
        self.buffers.insert(buffer, Seen { epoch, token });
        self.epoch += 1;
        self.buffers.retain(|_, seen| seen.token.strong_count() > 0);
        let oldest = self.buffers.values().map(|seen| seen.epoch).min();
        self.floor = oldest.unwrap_or(self.floor);
    }
}

/// Records in `changes` that a set made at `place` changed the bytes in `range` of the storage
/// root `root`. The range widens to whole 4-byte words, which is what a buffer copy takes.
fn mark_storage(
    changes: &mut HashMap<String, StorageChanges>,
    root: &str,
    range: Range<usize>,
    place: Place,
) {
    let start = range.start & !3;
    let end = range.end.saturating_add(3) & !3;
    if start >= end {
        return;
    }
    changes
        .entry(root.to_string())
        .or_default()
        .mark(start..end, place);
}

/// Rewrites `log` as one entry per run of words that share the epoch and the place of their last set.
///
/// Each word keeps the newest epoch that set it, so every buffer lacks the same
/// words in the result as in `log`. An epoch below `floor` rises to it, since every
/// live buffer holds it, so the runs they all hold join. The result is in epoch order.
fn compact(mut log: Vec<Change>, floor: u64) -> Vec<Change> {
    let mut points: Vec<usize> = log
        .iter()
        .flat_map(|change| [change.range.start, change.range.end])
        .collect();
    points.sort_unstable();
    points.dedup();
    log.sort_unstable_by_key(|change| change.range.start);
    let mut waiting = log.into_iter().peekable();
    let mut open = BinaryHeap::new();
    let mut runs: Vec<Change> = Vec::new();
    for pair in points.windows(2) {
        let &[start, end] = pair else {
            continue;
        };
        while let Some(change) = waiting.next_if(|change| change.range.start <= start) {
            open.push((change.epoch.max(floor), change.place, change.range.end));
        }
        while open.peek().is_some_and(|&(_, _, until)| until <= start) {
            open.pop();
        }
        let Some(&(epoch, place, _)) = open.peek() else {
            continue;
        };
        match runs.last_mut() {
            Some(last) if (last.range.end, last.epoch, last.place) == (start, epoch, place) => {
                last.range.end = end;
            }
            _ => runs.push(Change {
                range: start..end,
                epoch,
                place,
            }),
        }
    }
    runs.sort_by_key(|change| change.epoch);
    runs
}

/// Sorts `ranges` and joins the ones that overlap or touch, so they come sorted and apart.
fn merge_ranges(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_unstable_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

// -------------------------------
// Key parsing and offset compute
// -------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Segment {
    Field(String),
    Index(usize),
}

/// The CPU-side buffer that holds a root's bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Blob {
    Uniform,
    Storage,
    Push,
}

/// The root `key` names, or the root of the field or item it names.
pub(crate) fn split_root(key: &str) -> &str {
    key.split(['.', '[']).next().unwrap_or(key)
}

/// Splits `key` into its root and the path from there, such as `buf` and `.items`, `[2]`, `.v`.
fn parse_key(key: &str) -> Result<(&str, Vec<Segment>), ShaderError> {
    let root = split_root(key);
    if root.is_empty() {
        return Err(ShaderError::InvalidKey(key.into()));
    }
    let path = key.strip_prefix(root).unwrap_or_default();
    let mut chars = path.chars().peekable();

    let mut parts = Vec::new();
    while let Some(c) = chars.peek().cloned() {
        match c {
            '.' => {
                // Consume '.' and parse field name
                chars.next();
                let mut name = String::new();
                while let Some(&d) = chars.peek() {
                    if d == '.' || d == '[' {
                        break;
                    }
                    name.push(d);
                    chars.next();
                }
                if name.is_empty() {
                    return Err(ShaderError::InvalidKey(key.into()));
                }
                parts.push(Segment::Field(name));
            }
            '[' => {
                // Parse index: '[' digits ']'
                chars.next(); // consume '['
                let mut num = String::new();
                while let Some(&d) = chars.peek() {
                    if d == ']' {
                        break;
                    }
                    if !d.is_ascii_digit() {
                        return Err(ShaderError::InvalidKey(key.into()));
                    }
                    num.push(d);
                    chars.next();
                }
                if chars.peek() == Some(&']') {
                    chars.next();
                } else {
                    return Err(ShaderError::InvalidKey(key.into()));
                }
                if num.is_empty() {
                    return Err(ShaderError::InvalidKey(key.into()));
                }
                let idx: usize = num
                    .parse()
                    .map_err(|_| ShaderError::InvalidKey(key.into()))?;
                parts.push(Segment::Index(idx));
            }
            _ => return Err(ShaderError::InvalidKey(key.into())),
        }
    }

    Ok((root, parts))
}

/// Walks `parts` into `shape`, the type of a root that holds `size` bytes.
/// Returns the byte offset and the declared type that the path reaches.
fn locate<'shape>(
    shape: &'shape UniformData,
    parts: &[Segment],
    key: &str,
    size: usize,
) -> Result<(usize, &'shape UniformData), ShaderError> {
    let mut ofs: usize = 0;
    let mut cur = shape;

    let mut i = 0usize;
    while i < parts.len() {
        match cur {
            UniformData::Struct(StructShape { fields, .. }) => match &parts[i] {
                Segment::Field(name) => {
                    let mut found = None;
                    for StructField {
                        offset: fo,
                        name: fname,
                        ty: f,
                    } in fields.iter()
                    {
                        if fname == name {
                            if let Some(field_shape) = f.first() {
                                found = Some((*fo, field_shape));
                            }
                            break;
                        }
                    }
                    if let Some((fo, f)) = found {
                        ofs = ofs.saturating_add(fo as usize);
                        cur = f;
                        i += 1;
                    } else {
                        return Err(ShaderError::FieldNotFound(name.clone()));
                    }
                }
                Segment::Index(_) => return Err(ShaderError::InvalidKey(key.into())),
            },
            UniformData::Array(items) => {
                if let Some(ArrayElement { ty, count, stride }) = items.first()
                    && let Some(elem_shape) = ty.first()
                {
                    match &parts[i] {
                        Segment::Index(idx) => {
                            let stride = *stride as usize;
                            // A runtime-sized array takes the bytes its root has left.
                            let n = match *count {
                                0 => size.saturating_sub(ofs) / stride.max(1),
                                count => count as usize,
                            };
                            if *idx >= n {
                                return Err(ShaderError::IndexOutOfBounds {
                                    key: key.into(),
                                    index: *idx,
                                    len: n,
                                });
                            }
                            ofs = ofs.saturating_add(*idx * stride);
                            cur = elem_shape;
                            i += 1;
                        }
                        Segment::Field(_) => return Err(ShaderError::InvalidKey(key.into())),
                    }
                } else {
                    return Err(ShaderError::InvalidKey(key.into()));
                }
            }
            // Leaf types: cannot consume more parts
            _ => {
                break;
            }
        }
    }

    if i != parts.len() {
        // we still have leftover navigation but hit a leaf
        return Err(ShaderError::InvalidKey(key.into()));
    }

    Ok((ofs, cur))
}

#[cfg(test)]
// The expected uploads hold one byte range, such as `[0..4]`, which this lint reads as a typo.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    /// The ranges a new buffer takes after marking each `(start, end)` in order, as `(start, end)` pairs.
    fn marked(ranges: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let mut storage = UniformStorage::new(&HashMap::new()).expect("empty storage");
        for &(start, end) in ranges {
            mark(&mut storage, start..end);
        }
        storage
            .list_changes("root", 1)
            .into_iter()
            .map(|range| (range.start, range.end))
            .collect()
    }

    /// Marks the words in `range` of the storage root `root` as changed.
    fn mark(storage: &mut UniformStorage, range: Range<usize>) {
        mark_storage(
            &mut storage.storage_changes,
            "root",
            range,
            Place::default(),
        );
    }

    // Story: Each change widens to whole 4-byte words, as write_buffer takes them.
    #[test]
    fn changes_widen_to_whole_words() {
        assert_eq!(
            marked(&[(2, 4)]),
            [(0, 4)],
            "a 2-byte f16 in the second half"
        );
        assert_eq!(marked(&[(5, 10)]), [(4, 12)], "bytes that cross a word");
        assert_eq!(marked(&[(8, 8)]), [], "nothing");
    }

    // Story: Changes that overlap or touch join, and the others stay apart and sorted.
    #[test]
    fn changes_join_when_they_meet() {
        assert_eq!(marked(&[(16, 20), (0, 4)]), [(0, 4), (16, 20)], "apart");
        assert_eq!(marked(&[(0, 4), (4, 8), (8, 12)]), [(0, 12)], "in order");
        assert_eq!(marked(&[(0, 4), (8, 12), (4, 8)]), [(0, 12)], "gap filled");
        assert_eq!(
            marked(&[(0, 4), (8, 12), (16, 20), (6, 18)]),
            [(0, 20)],
            "one change over several"
        );
        assert_eq!(marked(&[(4, 12), (6, 8)]), [(4, 12)], "inside another");
    }
    // Story: Sets in descending order, with no render between them, join at upload
    // and keep the log short, so no set pays for the ones before it.
    #[test]
    fn many_changes_merge_once_the_log_doubles() {
        // Arrange
        let mut storage = UniformStorage::new(&HashMap::new()).expect("empty storage");

        // Act
        for word in (0..1000).rev() {
            mark(&mut storage, word * 4..word * 4 + 4);
        }

        // Assert
        let kept = storage.storage_changes["root"].log.len();
        assert!(kept <= 128, "{kept} entries kept");
        assert_eq!(
            storage.list_changes("root", 1),
            [0..4000],
            "one range covers every word"
        );
    }

    // Story: Each buffer catches up on its own. It takes the ranges set since its last
    // upload, the ones another buffer took included, and never one it already holds.
    #[test]
    fn each_buffer_catches_up_on_its_own() {
        // Arrange
        let mut storage = UniformStorage::new(&HashMap::new()).expect("empty storage");
        let (first, second) = (1, 2);
        let (first_token, second_token) = (Arc::new(()), Arc::new(()));
        storage.record_upload("root", first, &first_token);
        storage.record_upload("root", second, &second_token);

        // Act
        mark(&mut storage, 0..4);
        let first_takes = storage.list_changes("root", first);
        storage.record_upload("root", first, &first_token);
        mark(&mut storage, 8..12);
        let second_takes = storage.list_changes("root", second);
        storage.record_upload("root", second, &second_token);
        let first_then = storage.list_changes("root", first);
        storage.record_upload("root", first, &first_token);
        let first_again = storage.list_changes("root", first);

        // Assert
        assert_eq!(first_takes, [0..4], "first takes its range");
        assert_eq!(
            second_takes,
            [0..4, 8..12],
            "second takes both, with 0..4, which first took"
        );
        assert_eq!(
            first_then,
            [8..12],
            "first takes only 8..12, which second took"
        );
        assert!(first_again.is_empty(), "first holds every change");
    }

    // Story: Another shader created the buffer, so this shader never uploaded
    // to it. The buffer takes every range this shader ever set, and no other.
    #[test]
    fn a_new_buffer_takes_every_range_ever_set() {
        // Arrange
        let mut storage = UniformStorage::new(&HashMap::new()).expect("empty storage");
        let (first, third) = (1, 3);
        let first_token = Arc::new(());
        mark(&mut storage, 0..4);
        storage.record_upload("root", first, &first_token);
        mark(&mut storage, 8..12);
        storage.record_upload("root", first, &first_token);
        mark(&mut storage, 16..20);

        // Act
        let first_lacks = storage.list_changes("root", first);
        let third_lacks = storage.list_changes("root", third);

        // Assert
        assert_eq!(first_lacks, [16..20], "first took the others");
        assert_eq!(third_lacks, [0..4, 8..12, 16..20], "third took none");
    }

    // Story: One buffer takes an upload each frame and another lags behind. Once the
    // log compacts, each still takes exactly what it lacks, and the log stays short.
    #[test]
    fn compaction_keeps_what_each_buffer_lacks() {
        // Arrange
        let mut storage = UniformStorage::new(&HashMap::new()).expect("empty storage");
        let (first, second) = (1, 2);
        let (first_token, second_token) = (Arc::new(()), Arc::new(()));
        storage.record_upload("root", first, &first_token);
        storage.record_upload("root", second, &second_token);

        // Act
        for frame in 0..1000 {
            let start = (frame % 10) * 8;
            mark(&mut storage, start..start + 4);
            storage.record_upload("root", first, &first_token);
        }
        mark(&mut storage, 200..204);

        // Assert
        let places = (0..10).map(|place| place * 8..place * 8 + 4);
        let missed: Vec<Range<usize>> = places.chain([200..204]).collect();
        let kept = storage.storage_changes["root"].log.len();
        assert_eq!(
            storage.list_changes("root", first),
            [200..204],
            "first took the rest"
        );
        assert_eq!(
            storage.list_changes("root", second),
            missed,
            "second took none"
        );
        assert!(kept <= 128, "{kept} entries kept");
    }

    // Story: Every buffer keeps up while the app sets touching words in turn, so
    // compaction joins the runs they all hold and the log stays one entry long.
    #[test]
    fn runs_every_buffer_holds_join() {
        // Arrange
        let mut storage = UniformStorage::new(&HashMap::new()).expect("empty storage");
        let first = 1;
        let first_token = Arc::new(());

        // Act
        for word in 0..1000 {
            mark(&mut storage, word * 4..word * 4 + 4);
            storage.record_upload("root", first, &first_token);
        }

        // Assert
        let changes = &storage.storage_changes["root"];
        assert!(
            changes.log.len() <= 64,
            "{} entries kept",
            changes.log.len()
        );
        assert!(
            storage.list_changes("root", first).is_empty(),
            "first holds them all"
        );
        assert_eq!(
            storage.list_changes("root", 2),
            [0..4000],
            "a new buffer takes every word"
        );
    }

    // Story: A buffer a Renderer replaced or dropped leaves its entry until the next
    // upload, which forgets it, so the floor follows the buffers still alive.
    #[test]
    fn a_buffer_that_is_gone_is_forgotten() {
        // Arrange
        let mut storage = UniformStorage::new(&HashMap::new()).expect("empty storage");
        let (first, second) = (1, 2);
        let (first_token, second_token) = (Arc::new(()), Arc::new(()));
        storage.record_upload("root", first, &first_token);
        storage.record_upload("root", second, &second_token);

        // Act
        drop(second_token);
        mark(&mut storage, 0..4);
        storage.record_upload("root", first, &first_token);

        // Assert
        let changes = &storage.storage_changes["root"];
        let known: Vec<u64> = changes.buffers.keys().copied().collect();
        assert_eq!(known, [first], "only first is left");
        assert_eq!(
            changes.floor, changes.buffers[&first].epoch,
            "the floor follows first alone"
        );
    }
}
