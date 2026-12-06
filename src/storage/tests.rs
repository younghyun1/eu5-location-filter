use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use crate::AppError;
use crate::model::{
    EU5_APP_ID, FORMAT_VERSION, Hierarchy, LocationId, LocationKind, LocationRecord,
    MAX_DICTIONARY_BYTES, MapColor, RiverWidthMetadata, StoredDataset, SymbolId,
};

use super::{MAX_SIZE, decode_blob, encode_blob, install_blob, load_dataset, write_dataset};

#[test]
fn the_dictionary_limit_is_within_the_bundle_limit() {
    // The dictionary travels inside the bundle, so a larger limit could never be the one that
    // rejects a dataset: the envelope would always refuse it first.
    assert!(u64::try_from(MAX_DICTIONARY_BYTES).is_ok_and(|limit| limit <= MAX_SIZE));
}

#[test]
fn blob_round_trip_is_deterministic() {
    let stored = fixture();
    let first = encode_blob(&stored);
    let second = encode_blob(&stored);
    assert!(first.is_ok());
    assert_eq!(first.as_ref().ok(), second.as_ref().ok());
    let decoded = second.ok().and_then(|bytes| decode_blob(&bytes).ok());
    assert_eq!(decoded.map(|value| value.stored), Some(stored));
}

#[test]
fn rejects_truncation_and_wrong_schema() {
    let encoded = encode_blob(&fixture()).ok();
    assert!(
        encoded
            .as_ref()
            .is_some_and(|bytes| decode_blob(&bytes[..bytes.len() / 2]).is_err())
    );
    let mut wrong = fixture();
    wrong.format_version += 1;
    assert!(encode_blob(&wrong).is_err());
}

#[test]
fn rejects_wrong_envelope_magic() {
    let Some(encoded) = encode_blob(&fixture()).ok() else {
        return;
    };
    let Some(mut expanded) = zstd::stream::decode_all(std::io::Cursor::new(encoded)).ok() else {
        return;
    };
    if let Some(first) = expanded.first_mut() {
        *first = b'X';
    }
    let Some(corrupt) = zstd::stream::encode_all(std::io::Cursor::new(expanded), 1).ok() else {
        return;
    };
    assert!(decode_blob(&corrupt).is_err());
}

#[test]
fn overwrite_requires_force_and_replacement_validates() {
    let directory = std::env::temp_dir().join(format!(
        "eu5-location-filter-storage-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&directory);
    assert!(fs::create_dir_all(&directory).is_ok());
    let path = directory.join("data.bitcode.zst");
    let stored = fixture();
    assert!(write_dataset(&path, &stored, false).is_ok());
    assert!(write_dataset(&path, &stored, false).is_err());
    assert!(write_dataset(&path, &stored, true).is_ok());
    assert!(load_dataset(&path).is_ok());
    let _ = fs::remove_dir_all(directory);
}

/// An empty scratch directory holding `data.bitcode.zst` with the bytes `usable`; returns the
/// directory and that file.
fn directory_with_usable_file(name: &str) -> Result<(PathBuf, PathBuf), AppError> {
    let directory =
        std::env::temp_dir().join(format!("eu5-location-filter-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).map_err(|source| AppError::io("create", &directory, source))?;
    let target = directory.join("data.bitcode.zst");
    fs::write(&target, b"usable").map_err(|source| AppError::io("write", &target, source))?;
    Ok((directory, target))
}

/// File names in `directory`.
fn names(directory: &Path) -> Vec<OsString> {
    fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name())
        .collect()
}

#[test]
fn an_invalid_dataset_is_refused_before_anything_is_written() -> Result<(), AppError> {
    let (directory, target) = directory_with_usable_file("refused")?;
    let mut wrong = fixture();
    wrong.app_id += 1;
    // Encoding validates first, so no temporary file is ever created for this dataset.
    assert!(write_dataset(&target, &wrong, true).is_err());
    assert_eq!(fs::read(&target).ok(), Some(b"usable".to_vec()));
    assert_eq!(names(&directory), ["data.bitcode.zst"]);
    let _ = fs::remove_dir_all(directory);
    Ok(())
}

#[test]
fn a_written_copy_that_does_not_load_leaves_the_existing_file_untouched() -> Result<(), AppError> {
    let (directory, target) = directory_with_usable_file("readback")?;
    let encoded = encode_blob(&fixture())?;
    // A copy cut short on its way to the disk: the bytes reach the temporary file, fail to
    // load from it, and the rename never happens.
    let cut = encoded.get(..encoded.len() / 2).unwrap_or_default();
    assert!(install_blob(&target, cut).is_err());
    assert_eq!(fs::read(&target).ok(), Some(b"usable".to_vec()));
    assert_eq!(names(&directory), ["data.bitcode.zst"]);

    install_blob(&target, &encoded)?;
    assert!(load_dataset(&target).is_ok());
    assert_eq!(names(&directory), ["data.bitcode.zst"]);
    let _ = fs::remove_dir_all(directory);
    Ok(())
}

fn fixture() -> StoredDataset {
    StoredDataset {
        format_version: FORMAT_VERSION,
        app_id: EU5_APP_ID,
        build_id: 42,
        river_widths: RiverWidthMetadata {
            level_count: 3,
            width_min: 1.0,
            width_max: 2.0,
        },
        dictionary: vec![
            "one".to_owned(),
            "One".to_owned(),
            "flatland".to_owned(),
            "group".to_owned(),
        ],
        localizations: Vec::new(),
        locations: vec![LocationRecord {
            id: LocationId(0),
            key: SymbolId(0),
            name: SymbolId(1),
            kind: LocationKind::Land,
            color: MapColor(1),
            topography: SymbolId(2),
            vegetation: None,
            climate: None,
            religion: None,
            culture: None,
            raw_material: None,
            modifier: None,
            harbor_suitability: None,
            movement_assistance: None,
            hierarchy: Hierarchy {
                continent: SymbolId(3),
                subcontinent: SymbolId(3),
                region: SymbolId(3),
                area: SymbolId(3),
                province: SymbolId(3),
            },
            coastal: false,
            connected_sea: None,
            river: None,
            static_population_capacity: None,
        }],
        diagnostics: Vec::new(),
    }
}
