//! `SetQueue`: the sets a shader took while its storage was busy,
//! kept in the order they came until a flush applies them.

use std::collections::HashMap;

use super::{Place, UniformData, UniformInput};

/// A `set` queued while the storage was busy, applied by `flush_pending`.
#[derive(Debug, Clone)]
pub(crate) enum PendingUpdate {
    /// A value already shaped to the key's declared type.
    Value(UniformData),
    /// A loose value that could not see the key's type yet.
    Input(UniformInput),
}

impl PendingUpdate {
    fn holds_bytes(&self) -> bool {
        matches!(
            self,
            Self::Value(UniformData::Bytes(_)) | Self::Input(UniformInput::Bytes(_))
        )
    }
}

/// An update in the queue, with its turn there and its place among the sets of every shader.
#[derive(Debug)]
struct QueuedSet {
    turn: u64,
    place: Place,
    update: PendingUpdate,
}

/// The queued sets of one shader, the latest one for each key.
#[derive(Debug, Default)]
pub(crate) struct SetQueue {
    updates: HashMap<String, QueuedSet>,
    /// The turn the next update takes.
    next: u64,
}

impl SetQueue {
    /// Queues `update` last, in place of an older one for `key`.
    pub(super) fn push(&mut self, key: &str, update: PendingUpdate) {
        let queued = QueuedSet {
            turn: self.next,
            place: Place::now(update.holds_bytes()),
            update,
        };
        self.updates.insert(key.to_string(), queued);
        self.next += 1;
    }

    /// Drops the update queued for `key`.
    pub(super) fn remove(&mut self, key: &str) {
        self.updates.remove(key);
    }

    /// Empties the queue, and returns its updates in the order they came,
    /// each with the place it took then.
    pub(super) fn take(&mut self) -> Vec<(String, Place, PendingUpdate)> {
        let mut updates: Vec<_> = self.updates.drain().collect();
        updates.sort_unstable_by_key(|(_, queued)| queued.turn);
        updates
            .into_iter()
            .map(|(key, queued)| (key, queued.place, queued.update))
            .collect()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.updates.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.updates.len()
    }
}
