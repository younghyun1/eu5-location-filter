//! Versioned compressed blob encoding and crash-safe replacement.

use std::collections::HashMap;
#[cfg(feature = "desktop")]
use std::path::Path;

use crate::AppError;
use crate::envelope::{Envelope, Frame};
use crate::model::{Dataset, StoredDataset};
#[cfg(feature = "desktop")]
use crate::replace_file::{check_overwrite, replace_file};

mod validation;

use validation::validate_stored;

/// Largest accepted location bundle, compressed or expanded.
///
/// The committed bundle expands to 2.0 MB for 28,573 records, so `MAX_LOCATIONS` records need
/// about 7 MB; 16 MiB leaves room for that and no more. A compressed frame larger than the
/// expanded limit could only expand past it, so one value serves both.
const MAX_SIZE: u64 = 16 * 1024 * 1024;

const ENVELOPE: Envelope = Envelope {
    magic: b"EU5LOC\0\x01",
    name: "dataset",
    max_compressed: MAX_SIZE,
    max_expanded: MAX_SIZE,
    frame: Frame::Streamed,
};

/// Encodes a deterministic zstd frame containing the versioned bitcode payload.
#[cfg(feature = "desktop")]
pub fn encode_blob(stored: &StoredDataset) -> Result<Vec<u8>, AppError> {
    validate_stored(stored)?;
    ENVELOPE.encode(stored)
}

/// Decodes and validates a compressed dataset from memory.
pub fn decode_blob(compressed: &[u8]) -> Result<Dataset, AppError> {
    build_dataset(ENVELOPE.decode::<StoredDataset>(compressed)?)
}

/// Loads a compressed dataset while enforcing the on-disk size limit first.
#[cfg(feature = "desktop")]
pub fn load_dataset(path: &Path) -> Result<Dataset, AppError> {
    let compressed = crate::parser::read_limited(path, ENVELOPE.max_compressed)?;
    decode_blob(&compressed)
}

/// Writes through a validated same-directory temporary file; replacing an existing file
/// needs `force`.
#[cfg(feature = "desktop")]
pub fn write_dataset(path: &Path, stored: &StoredDataset, force: bool) -> Result<(), AppError> {
    check_overwrite(path, "data file", force)?;
    let compressed = encode_blob(stored)?;
    install_blob(path, &compressed)
}

/// Puts an encoded bundle in place only after its temporary copy loads as a dataset, so a write
/// the disk cut short or corrupted never replaces a usable file.
#[cfg(feature = "desktop")]
fn install_blob(path: &Path, compressed: &[u8]) -> Result<(), AppError> {
    replace_file(path, compressed, |temp| load_dataset(temp).map(|_| ()))
}

fn build_dataset(stored: StoredDataset) -> Result<Dataset, AppError> {
    validate_stored(&stored)?;
    let mut by_key = HashMap::with_capacity(stored.locations.len());
    let mut by_color = HashMap::with_capacity(stored.locations.len());
    for record in &stored.locations {
        if by_key.insert(record.key, record.id).is_some() {
            return Err(AppError::InvalidData(
                "duplicate internal identifier in blob".to_owned(),
            ));
        }
        if by_color.insert(record.color, record.id).is_some() {
            return Err(AppError::InvalidData(format!(
                "duplicate color {} in blob",
                record.color.hex()
            )));
        }
    }
    let mut localized = HashMap::with_capacity(stored.localizations.len());
    for value in &stored.localizations {
        if localized.insert(value.key, value.value).is_some() {
            return Err(AppError::InvalidData(
                "duplicate localization key in blob".to_owned(),
            ));
        }
    }
    Ok(Dataset {
        stored,
        by_key,
        by_color,
        localized,
    })
}

#[cfg(all(test, feature = "desktop"))]
mod tests;
