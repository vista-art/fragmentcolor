//! Reads a shader's storage buffer back to the CPU through a pooled readback buffer.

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
        let declared = shader.object.storage_span(binding).ok_or_else(missing)?;
        if let Some(context) = self.context.read().as_ref() {
            context.check_lost("read_storage")?;
        }
        let context = self.context(None).await?;
        #[cfg(wasm)]
        start.settle(&context).await?;
        #[cfg(not(wasm))]
        let _ = start;
        // The buffer behind the root is another shader's when the last render bound it at another size.
        let (buffer, span) = context
            .storage_registry
            .get(binding)
            .filter(|entry| entry.span == declared)
            .map(|entry| (entry.buffer.clone(), entry.span))
            .ok_or_else(missing)?;
        let read = read_buffer_bytes(&context, &buffer, span).await;
        context.check_lost("read_storage")?;
        read
    }
}

/// Copy `[0, span)` of `buffer` into a pooled readback buffer, map it,
/// and return exactly `span` bytes of it. The copy and the map both take
/// `span` rounded up to whole 4-byte words, the size wgpu copies and maps.
///
/// Caller has already validated:
///   - the shader declares the storage binding,
///   - the renderer's `storage_registry` has materialized the GPU buffer
///     (i.e. at least one render pass with this binding has fired).
async fn read_buffer_bytes(
    context: &RenderContext,
    buffer: &wgpu::Buffer,
    span: u64,
) -> Result<Vec<u8>, RendererError> {
    if span == 0 {
        return Ok(Vec::new());
    }

    // Copies and maps take whole 4-byte words, and the buffer holds them.
    let padded = pools::align_size(span);
    let staging = {
        let mut pool = context.readback_pool.write();
        pool.take(&context.device, padded)
    };

    let mut encoder = context
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Storage readback encoder"),
        });
    encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, padded);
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
    let bytes = view[..span as usize].to_vec();
    drop(view);
    staging.unmap();
    readback.finish();
    Ok(bytes)
}
