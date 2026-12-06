//! Level-22 bitcode-zstd storage for precomputed search and sort indexes.

#[cfg(feature = "desktop")]
use std::path::Path;

use crate::AppError;
use crate::envelope::{Envelope, Frame};
use crate::filter::StoredFilterIndex;
#[cfg(feature = "desktop")]
use crate::replace_file::{check_overwrite, replace_file};

/// Largest accepted index bundle, compressed or expanded.
///
/// The committed index expands to 4.8 MB for 28,573 records. With `MAX_LOCATIONS` records the
/// 50 stored permutations alone take 20 MB, because location IDs above 65,535 take four bytes
/// each instead of two, and the rest scales to between 7 and 14 MB; 48 MiB leaves room for
/// that and no more. A compressed frame larger than the expanded limit could only expand past
/// it, so one value serves both.
const MAX_SIZE: u64 = 48 * 1024 * 1024;

/// Written in one shot, so the frame records its content size and a reader accepts no window
/// beyond the 48 MiB limit instead of the 128 MiB that a streamed level-22 frame declares.
const ENVELOPE: Envelope = Envelope {
    magic: b"EU5IDX\0\x01",
    name: "filter index",
    max_compressed: MAX_SIZE,
    max_expanded: MAX_SIZE,
    frame: Frame::Sized,
};

/// Encodes a deterministic index payload as one maximum-level zstd frame.
#[cfg(feature = "desktop")]
pub fn encode_index(index: &StoredFilterIndex) -> Result<Vec<u8>, AppError> {
    ENVELOPE.encode(index)
}

/// Decodes an index envelope; dataset pairing is validated by `FilterEngine`.
pub fn decode_index(compressed: &[u8]) -> Result<StoredFilterIndex, AppError> {
    ENVELOPE.decode(compressed)
}

/// Reads and decodes an external index bundle.
#[cfg(feature = "desktop")]
pub fn load_index(path: &Path) -> Result<StoredFilterIndex, AppError> {
    let bytes = crate::parser::read_limited(path, ENVELOPE.max_compressed)?;
    decode_index(&bytes)
}

/// Writes through a same-directory temporary file that must decode before it replaces the
/// prior bundle; replacing an existing file needs `force`.
#[cfg(feature = "desktop")]
pub fn write_index(path: &Path, index: &StoredFilterIndex, force: bool) -> Result<(), AppError> {
    check_overwrite(path, "index file", force)?;
    let bytes = encode_index(index)?;
    replace_file(path, &bytes, |temp| load_index(temp).map(|_| ()))
}

#[cfg(all(test, feature = "desktop"))]
mod tests {
    use std::fs;

    use super::{decode_index, encode_index, load_index, write_index};
    use crate::AppError;
    use crate::filter::StoredFilterIndex;

    #[test]
    fn index_envelope_round_trips() {
        let index = StoredFilterIndex::default();
        let encoded = encode_index(&index);
        assert!(encoded.is_ok());
        assert_eq!(
            encoded.ok().and_then(|bytes| decode_index(&bytes).ok()),
            Some(index)
        );
    }

    #[test]
    fn writes_need_force_and_read_back() -> Result<(), AppError> {
        let directory =
            std::env::temp_dir().join(format!("eu5-location-filter-index-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        let path = directory.join("nested").join("indexes.bitcode.zst");
        let index = StoredFilterIndex::default();
        write_index(&path, &index, false)?;
        assert!(write_index(&path, &index, false).is_err());
        write_index(&path, &index, true)?;
        assert_eq!(load_index(&path)?, index);
        let _ = fs::remove_dir_all(directory);
        Ok(())
    }
}
