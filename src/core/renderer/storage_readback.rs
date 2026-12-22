//! Reads a shader's storage buffer back to the CPU through a pooled readback buffer.

use std::ops::Range;

use crate::Shader;
#[cfg(not(wasm))]
use crate::core::renderer::{MAP_LIMIT, poll_map};
use crate::core::renderer::{
    PendingReadback, RenderContext, Renderer, RendererError, Start, pools,
};

impl Renderer {
    /// Reads a storage binding back once the frames rendered before `start`
    /// have reported their GPU errors.
    pub(crate) async fn read_storage_from(
        &self,
        shader: &Shader,
        binding: &str,
        start: Start,
    ) -> Result<Vec<u8>, RendererError> {
        let missing = || RendererError::StorageBindingNotFound(binding.to_string());
        let locate = |size| shader.object.locate_storage(binding, size);
        // A bad key fails before the call opens a device or waits for a frame.
        let opened = self.context.read().clone();
        let held = opened
            .as_ref()
            .and_then(|context| context.find_root(binding));
        locate(held.map(|(_, size)| size))?.ok_or_else(missing)?;
        if let Some(context) = opened {
            context.check_lost("read_storage")?;
        }
        let context = self.context(None).await?;
        #[cfg(wasm)]
        start.settle(&context).await?;
        #[cfg(not(wasm))]
        let _ = start;
        let (buffer, size) = context.find_root(binding).ok_or_else(missing)?;
        // The buffer is another shader's when the last render bound a size this one can't.
        let slice = locate(Some(size))?
            .filter(|slice| slice.size == size)
            .ok_or_else(missing)?;
        let read = read_buffer_bytes(&context, &buffer, slice.range).await;
        context.check_lost("read_storage")?;
        read
    }
}

/// Copies `range` of `buffer` into a readback buffer, maps it, and returns exactly those bytes.
/// The copy takes the whole 4-byte words around `range`, since wgpu copies and maps words,
/// and the buffer holds whole words. The buffer is the one the last render bound for the root.
async fn read_buffer_bytes(
    context: &RenderContext,
    buffer: &wgpu::Buffer,
    range: Range<u64>,
) -> Result<Vec<u8>, RendererError> {
    if range.is_empty() {
        return Ok(Vec::new());
    }

    let first = range.start - range.start % wgpu::COPY_BUFFER_ALIGNMENT;
    let padded = pools::align_size(range.end) - first;
    let staging = {
        let mut pool = context.readback_pool.write();
        pool.take(&context.device, padded)
    };

    let mut encoder = context
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Storage readback encoder"),
        });
    encoder.copy_buffer_to_buffer(buffer, first, &staging, 0, padded);
    context.queue.submit(Some(encoder.finish()));
    let readback = PendingReadback::new(&context.readback_pool, staging.clone());

    let slice = staging.slice(0..padded);
    let (sender, receiver) = futures::channel::oneshot::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });

    #[cfg(not(wasm))]
    {
        let mut receiver = receiver;
        poll_map(&context.device, &mut receiver, MAP_LIMIT)?;
    }

    #[cfg(wasm)]
    if !crate::texture::read::await_map_on_web(context, receiver).await {
        return Err(RendererError::Error(
            "storage readback mapping did not complete".into(),
        ));
    }

    let view = slice.get_mapped_range().map_err(|e| {
        RendererError::Error(format!("storage readback get_mapped_range failed: {e:?}"))
    })?;
    let skip = (range.start - first) as usize;
    let bytes = view[skip..skip + (range.end - range.start) as usize].to_vec();
    drop(view);
    staging.unmap();
    readback.finish();
    Ok(bytes)
}
