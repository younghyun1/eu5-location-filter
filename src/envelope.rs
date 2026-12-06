//! The envelope every bundle shares: one zstd frame holding an eight-byte magic, the payload
//! length as a little-endian `u64`, and a bitcode payload.
//!
//! The location bundle, the filter index and the language packs differ only in their magic,
//! their limits and how the frame is written, so one reader and one writer serve all three.

#[cfg(feature = "desktop")]
use std::io::Cursor;
use std::io::Read;

use bitcode::DecodeOwned;
#[cfg(feature = "desktop")]
use bitcode::Encode;

use crate::AppError;
use crate::compression::decoder;

/// Magic plus the length field.
const HEADER_LEN: usize = 16;
/// Window that a streamed level-22 frame declares, whatever its content size.
const STREAMED_WINDOW: u64 = 128 * 1024 * 1024;
/// zstd level of every bundle.
#[cfg(feature = "desktop")]
const LEVEL: i32 = 22;

/// How the writer frames a bundle, which decides the window a reader has to accept.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Frame {
    /// Streamed compression: the frame header carries no content size and declares the full
    /// window of the level. The location bundle is written this way.
    Streamed,
    /// One-shot compression: the header records the content size, so the window never exceeds
    /// the envelope. The index and the language packs are written this way, which lets a
    /// reader refuse any frame whose window is larger than the envelope limit.
    Sized,
}

/// Magic, name and limits of one bundle kind.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Envelope {
    /// Six bytes naming the bundle kind, a NUL, and the envelope version.
    pub(crate) magic: &'static [u8; 8],
    /// Noun used in error messages, such as `language pack`.
    pub(crate) name: &'static str,
    /// Largest accepted compressed frame, checked before decompression starts.
    pub(crate) max_compressed: u64,
    /// Largest accepted decompressed envelope, header included.
    pub(crate) max_expanded: u64,
    /// Framing the writer uses.
    pub(crate) frame: Frame,
}

impl Envelope {
    /// Decompresses a frame and decodes its payload.
    pub(crate) fn decode<T: DecodeOwned>(&self, compressed: &[u8]) -> Result<T, AppError> {
        let payload = self.payload(compressed)?;
        match bitcode::decode(&payload) {
            Ok(value) => Ok(value),
            Err(error) => Err(AppError::Encoding(format!(
                "{} payload: {error}",
                self.name
            ))),
        }
    }

    /// Returns the payload after checking the frame size, the magic and the declared length.
    ///
    /// The declared length is compared with the limit before any payload byte is read and the
    /// buffer is reserved from it once, so a frame can neither expand past the limit nor make
    /// the buffer reallocate while it fills.
    fn payload(&self, compressed: &[u8]) -> Result<Vec<u8>, AppError> {
        if exceeds(compressed.len(), self.max_compressed) {
            return Err(self.invalid("compressed frame exceeds its size limit"));
        }
        let mut reader = decoder(compressed, self.max_window())?;
        let mut header = [0_u8; HEADER_LEN];
        let filled = fill(&mut reader, &mut header)?;
        if header.get(..self.magic.len()) != Some(self.magic.as_slice())
            || filled < self.magic.len()
        {
            return Err(self.invalid("magic or envelope version is unsupported"));
        }
        let length_bytes: Option<[u8; 8]> = header
            .get(self.magic.len()..filled)
            .and_then(|bytes| bytes.try_into().ok());
        let Some(length_bytes) = length_bytes else {
            return Err(self.invalid("header is truncated"));
        };
        let declared = u64::from_le_bytes(length_bytes);
        let length = match usize::try_from(declared) {
            Ok(length) if declared <= self.max_payload() => length,
            Ok(_) | Err(_) => {
                return Err(self.invalid("declares a payload over its size limit"));
            }
        };
        let mut payload = Vec::new();
        if payload.try_reserve_exact(length).is_err() {
            return Err(self.invalid("payload does not fit in memory"));
        }
        // One byte past the declared length is enough to notice a longer stream.
        if let Err(error) = reader
            .take(declared.saturating_add(1))
            .read_to_end(&mut payload)
        {
            return Err(AppError::Compression(error.to_string()));
        }
        if payload.len() != length {
            return Err(self.invalid("payload length does not match its header"));
        }
        Ok(payload)
    }

    /// Encodes a value as one level-22 zstd frame inside this envelope.
    #[cfg(feature = "desktop")]
    pub(crate) fn encode<T: Encode + ?Sized>(&self, value: &T) -> Result<Vec<u8>, AppError> {
        let payload = bitcode::encode(value);
        let length = match u64::try_from(payload.len()) {
            Ok(length) if length <= self.max_payload() => length,
            Ok(_) | Err(_) => {
                return Err(self.invalid("exceeds the decompressed size limit"));
            }
        };
        let mut expanded = Vec::with_capacity(payload.len().saturating_add(HEADER_LEN));
        expanded.extend_from_slice(self.magic);
        expanded.extend_from_slice(&length.to_le_bytes());
        expanded.extend_from_slice(&payload);
        drop(payload);
        let compressed = match self.frame {
            Frame::Streamed => zstd::stream::encode_all(Cursor::new(expanded), LEVEL),
            Frame::Sized => zstd::bulk::compress(&expanded, LEVEL),
        };
        let compressed = match compressed {
            Ok(compressed) => compressed,
            Err(error) => return Err(AppError::Compression(error.to_string())),
        };
        if exceeds(compressed.len(), self.max_compressed) {
            return Err(self.invalid("compressed frame exceeds its size limit"));
        }
        Ok(compressed)
    }

    /// Largest payload that still fits the expanded limit beside the header.
    const fn max_payload(&self) -> u64 {
        self.max_expanded.saturating_sub(HEADER_LEN as u64)
    }

    /// Largest window a frame of this kind may declare.
    const fn max_window(&self) -> u64 {
        match self.frame {
            Frame::Streamed => STREAMED_WINDOW,
            Frame::Sized => self.max_expanded,
        }
    }

    fn invalid(&self, problem: &str) -> AppError {
        AppError::InvalidData(format!("{} {problem}", self.name))
    }
}

/// Whether a byte count is over a limit, treating a count that does not fit `u64` as over.
fn exceeds(length: usize, limit: u64) -> bool {
    u64::try_from(length).map_or(true, |length| length > limit)
}

/// Fills `buffer` as far as the stream allows and returns how many bytes arrived, so a short
/// stream is told apart from a failing one.
fn fill(reader: &mut impl Read, buffer: &mut [u8]) -> Result<usize, AppError> {
    let mut filled = 0;
    while let Some(rest) = buffer.get_mut(filled..).filter(|rest| !rest.is_empty()) {
        match reader.read(rest) {
            Ok(0) => break,
            Ok(count) => filled += count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(AppError::Compression(error.to_string())),
        }
    }
    Ok(filled)
}

#[cfg(all(test, feature = "desktop"))]
mod tests;
