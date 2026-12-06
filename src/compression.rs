//! Target-specific zstd decompression behind one streaming reader.

use std::io::Read;

use crate::AppError;

/// Opens a streaming decoder over one zstd frame.
///
/// `max_window` is the largest history window the frame may declare; a frame that asks for
/// more is rejected instead of decoded. The caller bounds the output by how much it reads.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn decoder(compressed: &[u8], max_window: u64) -> Result<impl Read + '_, AppError> {
    let mut decoder = match zstd::stream::read::Decoder::new(compressed) {
        Ok(decoder) => decoder,
        Err(error) => return Err(AppError::Compression(error.to_string())),
    };
    // zstd takes the limit as a power of two. It is rounded up, because a one-shot frame's
    // window is its content size: rounding a 48 MiB limit down to 32 MiB would refuse a frame
    // the envelope allows. The caller still stops reading at the envelope's expanded limit.
    let window_log = max_window
        .max(1)
        .checked_next_power_of_two()
        .map_or(u64::BITS - 1, u64::ilog2);
    match decoder.window_log_max(window_log) {
        Ok(()) => Ok(decoder),
        Err(error) => Err(AppError::Compression(error.to_string())),
    }
}

/// Opens a streaming decoder over one zstd frame.
///
/// `max_window` is the largest history window the frame may declare; a frame that asks for
/// more is rejected instead of decoded. The pure Rust decoder grows its history buffer with
/// the output, so a large declared window costs nothing until that much has been decoded, and
/// the caller bounds the output by how much it reads.
#[cfg(target_family = "wasm")]
pub(crate) fn decoder(compressed: &[u8], max_window: u64) -> Result<impl Read + '_, AppError> {
    match ruzstd::decoding::StreamingDecoder::new_with_max_window_size(compressed, max_window) {
        Ok(decoder) => Ok(decoder),
        Err(error) => Err(AppError::Compression(error.to_string())),
    }
}
