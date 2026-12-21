//! `SetQueue`: the sets a shader took while its storage was busy,
//! kept in the order they came until a flush applies them.

use std::collections::HashMap;

use super::{UniformData, UniformInput};

/// A `set` queued while the storage was busy, applied by `flush_pending`.
#[derive(Debug, Clone)]
pub(crate) enum PendingUpdate {
    /// A value already shaped to the key's declared type.
    Value(UniformData),
    /// A loose value that could not see the key's type yet.
    Input(UniformInput),
}

/// The queued sets of one shader, the latest one for each key.
#[derive(Debug, Default)]
pub(crate) struct SetQueue {
    /// Each update with its place in the queue.
    updates: HashMap<String, (u64, PendingUpdate)>,
    /// The place the next update takes.
    next: u64,
}

impl SetQueue {
    /// Queues `update` last, in place of an older one for `key`.
    pub(super) fn push(&mut self, key: &str, update: PendingUpdate) {
        self.updates.insert(key.to_string(), (self.next, update));
        self.next += 1;
    }

    /// Drops the update queued for `key`.
    pub(super) fn remove(&mut self, key: &str) {
        self.updates.remove(key);
    }

    /// Empties the queue, and returns its updates in the order they came.
    pub(super) fn take(&mut self) -> Vec<(String, PendingUpdate)> {
        let mut updates: Vec<_> = self.updates.drain().collect();
        updates.sort_unstable_by_key(|(_, (place, _))| *place);
        updates
            .into_iter()
            .map(|(key, (_, update))| (key, update))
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
