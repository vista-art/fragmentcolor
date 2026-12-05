//! `ReadbackBufferPool`: whole mappable buffers for readbacks, reused by size.

use std::collections::VecDeque;
use std::sync::Arc;
#[cfg(not(wasm))]
use std::thread;
#[cfg(not(wasm))]
use std::time::{Duration, Instant};

use parking_lot::RwLock;

/// Mappable buffers for readbacks, reused by size, the least recently used dropped first.
///
/// A buffer is lent to one readback at a time: `take` removes it from the pool,
/// and only a readback that finishes gives it back, so two reads on two threads
/// never map one buffer. Usage is `COPY_DST | MAP_READ`.
#[derive(Debug)]
pub(crate) struct ReadbackBufferPool {
    label: String,
    entry_limit: usize,
    entries: VecDeque<Arc<wgpu::Buffer>>, // front = LRU, back = MRU
}

impl ReadbackBufferPool {
    pub fn new(label: &str, entry_limit: usize) -> Self {
        Self {
            label: label.to_string(),
            entry_limit: entry_limit.max(1),
            entries: VecDeque::new(),
        }
    }

    /// Takes the smallest pooled buffer that holds `size` bytes, or creates one of exactly `size`.
    pub fn take(&mut self, device: &wgpu::Device, size: u64) -> Arc<wgpu::Buffer> {
        let best = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, buffer)| buffer.size() >= size)
            .min_by_key(|(_, buffer)| buffer.size())
            .map(|(index, _)| index);
        if let Some(buffer) = best.and_then(|index| self.entries.remove(index)) {
            return buffer;
        }
        Arc::new(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&self.label),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        }))
    }

    /// Returns a buffer a finished readback unmapped, dropping the least recently used past the limit.
    pub fn give_back(&mut self, buffer: Arc<wgpu::Buffer>) {
        self.entries.push_back(buffer);
        if self.entries.len() > self.entry_limit {
            self.entries.pop_front();
        }
    }
}

/// A pooled buffer with a read mapping in flight.
///
/// [`PendingReadback::finish`] gives the buffer back to the pool. Dropping it before that
/// unmaps the buffer and lets it go, since a readback that timed out or failed leaves
/// its mapping pending or mapped, and a later copy into it would fail with `BufferStillMapped`.
pub(crate) struct PendingReadback<'pool> {
    pool: &'pool RwLock<ReadbackBufferPool>,
    buffer: Option<Arc<wgpu::Buffer>>,
}

impl<'pool> PendingReadback<'pool> {
    pub fn new(pool: &'pool RwLock<ReadbackBufferPool>, buffer: Arc<wgpu::Buffer>) -> Self {
        Self {
            pool,
            buffer: Some(buffer),
        }
    }

    /// Gives the buffer back to the pool. Call it once the bytes are read and the buffer is unmapped.
    pub fn finish(mut self) {
        if let Some(buffer) = self.buffer.take() {
            self.pool.write().give_back(buffer);
        }
    }
}

impl Drop for PendingReadback<'_> {
    fn drop(&mut self) {
        if let Some(buffer) = self.buffer.take() {
            buffer.unmap();
        }
    }
}

/// What a buffer's `map_async` callback sends.
pub(crate) type MapReceiver =
    futures::channel::oneshot::Receiver<Result<(), wgpu::BufferAsyncError>>;

/// How long a native readback waits for its buffer to map.
#[cfg(not(wasm))]
pub(crate) const MAP_LIMIT: Duration = Duration::from_secs(10);

/// The longest one device poll inside a map wait blocks.
#[cfg(not(wasm))]
const POLL_STEP: Duration = Duration::from_millis(100);

/// Why a readback stopped waiting for its buffer to map.
#[cfg(not(wasm))]
#[derive(Debug, thiserror::Error)]
pub(crate) enum MapError {
    #[error("the buffer did not map within {0:?}")]
    Timeout(Duration),
    #[error("map_async failed: {0}")]
    Failed(#[from] wgpu::BufferAsyncError),
    #[error("the map callback was dropped")]
    Dropped(#[from] futures::channel::oneshot::Canceled),
    #[error("device poll failed: {0}")]
    Poll(#[from] wgpu::PollError),
}

/// Polls `device` until `receiver` holds the map result, for at most `limit`.
///
/// Any device poll or queue submit can fire the map callback, this one or another thread's.
/// Each turn polls for at most `POLL_STEP` and checks the result right after it,
/// so a map that never lands returns `MapError::Timeout` instead of blocking forever.
#[cfg(not(wasm))]
pub(crate) fn poll_map(
    device: &wgpu::Device,
    receiver: &mut MapReceiver,
    limit: Duration,
) -> Result<(), MapError> {
    wait_for_map(
        receiver,
        limit,
        |step| device.poll(wait_up_to(step)),
        thread::sleep,
    )
}

/// A blocking poll that drains every submission made so far, for at most `step`.
#[cfg(not(wasm))]
fn wait_up_to(step: Duration) -> wgpu::PollType {
    wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(step),
    }
}

/// The map wait behind [`poll_map`], with the device poll and the pause as arguments.
#[cfg(not(wasm))]
fn wait_for_map(
    receiver: &mut MapReceiver,
    limit: Duration,
    mut poll: impl FnMut(Duration) -> Result<wgpu::PollStatus, wgpu::PollError>,
    mut sleep: impl FnMut(Duration),
) -> Result<(), MapError> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(result) = take_result(receiver)? {
            return Ok(result?);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(MapError::Timeout(limit));
        }
        let status = poll(left.min(POLL_STEP));
        if let Some(result) = take_result(receiver)? {
            return Ok(result?);
        }
        match status {
            // Every submission finished and fired its maps, yet this one is missing:
            // another thread's submit is still delivering it, or no map is coming.
            Ok(wgpu::PollStatus::QueueEmpty) => sleep(left.min(Duration::from_millis(1))),
            Ok(_) | Err(wgpu::PollError::Timeout) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

/// The map result once the callback has sent it, or `None` while it is pending.
#[cfg(not(wasm))]
fn take_result(
    receiver: &mut MapReceiver,
) -> Result<Option<Result<(), wgpu::BufferAsyncError>>, MapError> {
    Ok(receiver.try_recv()?)
}

#[cfg(test)]
mod tests {
    use super::PendingReadback;
    use crate::ReadbackBufferPool;
    use parking_lot::RwLock;
    use std::sync::Arc;

    // Helper to get a test device
    async fn device() -> wgpu::Device {
        let instance = crate::core::renderer::device::create_instance().await;
        let adapter = crate::core::renderer::device::request_adapter(&instance, None)
            .await
            .expect("adapter");
        let (device, _queue) = crate::core::renderer::device::request_device(&adapter)
            .await
            .expect("device");
        device
    }

    // Story: a returned buffer goes to the next readback it fits best.
    #[test]
    fn pool_reuses_and_best_fits() {
        pollster::block_on(async move {
            let device = device().await;
            let mut pool = ReadbackBufferPool::new("Test Readback Pool", 8);
            let small = pool.take(&device, 1024);
            let large = pool.take(&device, 1536);
            assert!(!Arc::ptr_eq(&small, &large));
            pool.give_back(small.clone());
            pool.give_back(large.clone());

            let fits_large = pool.take(&device, 1100);
            let fits_small = pool.take(&device, 900);

            assert!(Arc::ptr_eq(&large, &fits_large));
            assert!(Arc::ptr_eq(&small, &fits_small));
        });
    }

    // Story: a buffer lent to one readback goes to no other until it comes back,
    // so readbacks on two threads never map the same buffer.
    #[test]
    fn lent_buffer_goes_to_one_readback() {
        pollster::block_on(async move {
            let device = device().await;
            let mut pool = ReadbackBufferPool::new("Test Readback Pool", 8);

            let first = pool.take(&device, 1024);
            let second = pool.take(&device, 1024);

            assert!(!Arc::ptr_eq(&first, &second));
        });
    }

    // Story: a readback that stops before its bytes are read never hands its buffer out again.
    #[test]
    fn unfinished_readback_leaves_the_pool_unmapped() {
        pollster::block_on(async move {
            let device = device().await;
            let pool = RwLock::new(ReadbackBufferPool::new("Test Readback Pool", 8));

            let buffer = pool.write().take(&device, 1024);
            buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            drop(PendingReadback::new(&pool, buffer.clone()));

            let fresh = pool.write().take(&device, 1024);
            assert!(!Arc::ptr_eq(&buffer, &fresh));

            // The pending map was cancelled, so the buffer maps again.
            let (sender, receiver) = std::sync::mpsc::channel();
            buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    let _ = sender.send(result);
                });
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                })
                .expect("poll");
            assert!(receiver.recv().expect("map callback").is_ok());
        });
    }

    /// Runs `wait` on a thread of its own and returns what it gives back,
    /// or `None` when it is still waiting after `watchdog`.
    fn run_within<T: Send + 'static>(
        watchdog: std::time::Duration,
        wait: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(wait());
        });
        finished.recv_timeout(watchdog).ok()
    }

    // Story: a readback's map lands though no other code polls the device,
    // because the wait polls it itself.
    #[test]
    fn map_wait_polls_the_device_itself() {
        // Arrange
        let waiting = move || {
            pollster::block_on(async move {
                let device = device().await;
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("map wait"),
                    size: 256,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let (sender, mut receiver) = futures::channel::oneshot::channel();
                buffer
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |result| {
                        let _ = sender.send(result);
                    });

                // Act
                super::poll_map(&device, &mut receiver, super::MAP_LIMIT)
                    .map_err(|error| error.to_string())
            })
        };

        // Assert
        let result = run_within(std::time::Duration::from_secs(30), waiting);
        assert!(matches!(result, Some(Ok(()))), "got {result:?}");
    }

    // Story: a map that never lands ends the wait at its limit with a timeout,
    // so a readback returns an error instead of blocking forever.
    #[test]
    fn map_wait_stops_at_its_limit() {
        // Arrange
        let limit = std::time::Duration::from_millis(200);
        let waiting = move || {
            pollster::block_on(async move {
                let device = device().await;
                let (_sender, mut receiver) = futures::channel::oneshot::channel();

                // Act
                super::poll_map(&device, &mut receiver, limit)
            })
        };

        // Assert
        let result = run_within(std::time::Duration::from_secs(30), waiting);
        assert!(
            matches!(result, Some(Err(super::MapError::Timeout(waited))) if waited == limit),
            "got {result:?}"
        );
    }

    // Story: a map that lands during a poll returns at once,
    // even when that poll also reports an empty queue.
    #[test]
    fn landed_map_returns_without_a_pause() {
        // Arrange
        let (sender, mut receiver) = futures::channel::oneshot::channel();
        let mut sender = Some(sender);
        let poll = move |_step| {
            if let Some(sender) = sender.take() {
                let _ = sender.send(Ok(()));
            }
            Ok(wgpu::PollStatus::QueueEmpty)
        };
        let mut pauses = 0;

        // Act
        let result = super::wait_for_map(&mut receiver, super::MAP_LIMIT, poll, |_| pauses += 1);

        // Assert
        assert!(result.is_ok(), "got {result:?}");
        assert_eq!(pauses, 0);
    }

    // Story: an empty queue with no map in sight pauses between polls
    // instead of spinning, and still ends at the limit.
    #[test]
    fn missing_map_pauses_until_its_limit() {
        // Arrange
        let (_sender, mut receiver) = futures::channel::oneshot::channel();
        let limit = std::time::Duration::from_millis(20);
        let poll = |_step| Ok(wgpu::PollStatus::QueueEmpty);
        let mut pauses = 0;
        let pause = |step| {
            pauses += 1;
            std::thread::sleep(step);
        };

        // Act
        let result = super::wait_for_map(&mut receiver, limit, poll, pause);

        // Assert
        assert!(
            matches!(result, Err(super::MapError::Timeout(waited)) if waited == limit),
            "got {result:?}"
        );
        assert!(pauses > 0);
    }

    // Story: a finished readback keeps its buffer for the next one.
    #[test]
    fn finished_readback_stays_in_the_pool() {
        pollster::block_on(async move {
            let device = device().await;
            let pool = RwLock::new(ReadbackBufferPool::new("Test Readback Pool", 8));

            let buffer = pool.write().take(&device, 1024);
            PendingReadback::new(&pool, buffer.clone()).finish();

            let again = pool.write().take(&device, 1024);
            assert!(Arc::ptr_eq(&buffer, &again));
        });
    }

    // Story: past its limit the pool drops the buffer returned longest ago.
    #[test]
    fn pool_evicts_lru() {
        pollster::block_on(async move {
            let device = device().await;
            let mut pool = ReadbackBufferPool::new("Test Readback Pool", 2);
            let oldest = pool.take(&device, 512);
            let middle = pool.take(&device, 1024);
            let newest = pool.take(&device, 2048);

            pool.give_back(oldest.clone());
            pool.give_back(middle.clone());
            pool.give_back(newest.clone());

            let fits_oldest = pool.take(&device, 256);
            assert!(Arc::ptr_eq(&middle, &fits_oldest));
            assert!(!Arc::ptr_eq(&oldest, &fits_oldest));
        });
    }
}
