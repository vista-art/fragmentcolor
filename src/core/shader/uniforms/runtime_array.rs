//! `RuntimeArray`: the `array<T>` a storage root is, or ends in,
//! and the lengths a buffer can bind it at.

use super::{ArrayElement, StorageEntry, StructField, StructShape, UniformData};
use crate::ShaderError;

/// A buffer binds whole words of this many bytes.
pub(super) const WORD: usize = wgpu::COPY_BUFFER_ALIGNMENT as usize;

/// An `array<T>` whose length the shader leaves open. WGSL takes one only
/// as a whole storage root, or as the last member of a root's struct.
///
/// The bytes a `set` gives it decide its length, and the shader reads that length
/// with `arrayLength`, which counts the items that fit the size the root binds at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RuntimeArray {
    /// The bytes of the root before the first item.
    pub(super) offset: usize,
    /// The bytes from one item to the next.
    stride: usize,
    /// The least bytes the root binds at, which hold at least one item.
    least: usize,
}

impl RuntimeArray {
    /// The runtime-sized array of the storage root `entry`, or `None` when its types fix its size.
    pub(super) fn find(entry: &StorageEntry) -> Option<Self> {
        let shape = entry.inner.first()?;
        let (offset, items) = match shape {
            UniformData::Struct(StructShape { fields, .. }) => {
                let StructField { offset, ty, .. } = fields.last()?;
                (*offset as usize, ty.first()?)
            }
            items => (0, items),
        };
        let stride = read_stride(items)? as usize;
        let least = entry.span as usize;
        Some(Self {
            offset,
            stride,
            least,
        })
    }

    /// The size a root of `bytes` bytes binds at.
    pub(super) fn bind(&self, bytes: usize) -> usize {
        bytes.max(self.least).next_multiple_of(WORD)
    }

    /// How many items `arrayLength` counts in a root of `bytes` bytes.
    fn count(&self, bytes: usize) -> usize {
        self.bind(bytes).saturating_sub(self.offset) / self.stride
    }

    /// The bytes of a root that holds the whole items a buffer of `size` bytes has room for.
    pub(super) fn trim(&self, size: usize) -> usize {
        self.offset + self.count(size) * self.stride
    }

    /// Refuses `bytes` bytes for `key` when `arrayLength` couldn't count the items they hold.
    /// `lead` is where the bytes start in the root: 0 for the whole root, or the array's offset.
    pub(super) fn check(&self, key: &str, lead: usize, bytes: usize) -> Result<(), ShaderError> {
        let Self { offset, stride, .. } = *self;
        let size = lead.saturating_add(bytes);
        let refuse = |text: String| Err(ShaderError::TypeMismatch(format!("{key}: {text}")));
        if size < offset || !(size - offset).is_multiple_of(stride) {
            return refuse(match offset - lead {
                0 => format!("expected {stride} bytes for each item, got {bytes}"),
                head => format!("expected {head} bytes, then {stride} for each item, got {bytes}"),
            });
        }
        let items = (size - offset) / stride;
        let counted = self.count(size);
        let fewest = self.count(0);
        if items < fewest {
            return refuse(format!("expected at least {fewest} item(s), got {items}"));
        }
        if items != counted {
            return refuse(format!(
                "expected {} or {counted} items, got {items}, since a buffer holds whole {WORD}-byte words",
                items - 1
            ));
        }
        Ok(())
    }
}

/// The stride of a runtime-sized array, or `None` for any other shape.
pub(super) fn read_stride(shape: &UniformData) -> Option<u32> {
    let UniformData::Array(items) = shape else {
        return None;
    };
    let ArrayElement { count, stride, .. } = items.first()?;
    (*count == 0).then_some(*stride)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An array that starts at `offset`, of items `stride` bytes apart, in a root
    /// that binds at least `least` bytes.
    fn array(offset: usize, stride: usize, least: usize) -> RuntimeArray {
        RuntimeArray {
            offset,
            stride,
            least,
        }
    }

    fn message(result: Result<(), ShaderError>) -> String {
        result.expect_err("a refusal").to_string()
    }

    // Story: the bytes of a root are a header and whole items, one at least.
    #[test]
    fn a_root_takes_its_header_and_whole_items() {
        let mail = array(8, 16, 24);
        for items in 1..5 {
            let size = 8 + items * 16;
            assert!(mail.check("mail", 0, size).is_ok(), "{items} items");
            assert!(mail.check("mail.items", 8, items * 16).is_ok());
            assert_eq!(mail.count(size), items);
            assert_eq!(mail.trim(size), size);
        }
        let short = message(mail.check("mail", 0, 4));
        assert!(
            short.ends_with("mail: expected 8 bytes, then 16 for each item, got 4"),
            "{short}"
        );
        let split = message(mail.check("mail.items", 8, 20));
        assert!(
            split.ends_with("mail.items: expected 16 bytes for each item, got 20"),
            "{split}"
        );
        let none = message(mail.check("mail", 0, 8));
        assert!(
            none.ends_with("mail: expected at least 1 item(s), got 0"),
            "{none}"
        );
    }

    // Story: a vec4 header rounds the struct up to 32 bytes, so WebGPU binds no fewer
    // than four f32 items after it, and any count from there on.
    #[test]
    fn a_wide_header_needs_more_than_one_item() {
        let samples = array(16, 4, 32);
        assert_eq!(samples.trim(0), 32, "an unset root holds four items");
        let few = message(samples.check("samples", 0, 28));
        assert!(
            few.ends_with("samples: expected at least 4 item(s), got 3"),
            "{few}"
        );
        assert!(samples.check("samples", 0, 32).is_ok());
        assert!(samples.check("samples", 0, 36).is_ok());
        assert_eq!(samples.count(36), 5);
    }

    // Story: the least binding can end in padding that holds no whole item.
    #[test]
    fn padding_after_one_item_counts_no_other() {
        let triples = array(16, 12, 32);
        assert_eq!(triples.trim(0), 28);
        assert_eq!(triples.bind(28), 32);
        assert!(triples.check("triples", 0, 28).is_ok());
        assert_eq!(triples.count(28), 1);
    }

    // Story: f16 items take two bytes, so an odd count would bind one more than it holds.
    #[test]
    fn halves_fill_whole_words() {
        let halves = array(0, 2, 2);
        assert!(halves.check("halves", 0, 8).is_ok());
        let odd = message(halves.check("halves", 0, 6));
        assert!(
            odd.ends_with(
                "halves: expected 2 or 4 items, got 3, since a buffer holds whole 4-byte words"
            ),
            "{odd}"
        );
        let after = array(2, 2, 4);
        assert!(after.check("after", 0, 8).is_ok(), "a header and 3 items");
        assert!(after.check("after", 0, 6).is_err());
    }
}
