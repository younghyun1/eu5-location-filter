//! The previous pack schema is readable for a rebuild and for nothing else.

use std::fs;

use super::codec::ENVELOPE;
use super::legacy::{PreviousOrder, PreviousPack, PreviousSection, decode_previous_schema};
use super::{
    GameLanguage, PACK_FORMAT_VERSION, StoredLanguagePack, decode_pack, load_pack,
    load_pack_for_rebuild, rebuild_pack, validate_pack,
};
use crate::AppError;
use crate::filter::test_fixture::{fixture, fixture_pack};

/// The fixture pack as schema 1 wrote it: stored search text and stored inverse ranks.
fn previous(pack: &StoredLanguagePack, searchable: Vec<String>) -> PreviousPack {
    let orders = pack
        .section
        .orders
        .iter()
        .map(|order| PreviousOrder {
            field: order.field,
            ascending: order.ascending.clone(),
            descending: order.descending.clone(),
            ascending_ranks: vec![0; order.ascending.len()],
            descending_ranks: vec![0; order.descending.len()],
        })
        .collect();
    PreviousPack {
        format_version: 1,
        app_id: pack.app_id,
        build_id: pack.build_id,
        location_count: pack.location_count,
        symbol_count: pack.symbol_count,
        dictionary_digest: pack.dictionary_digest,
        language: pack.language,
        strings: pack.strings.clone(),
        location_names: pack.location_names.clone(),
        labels: pack.labels.clone(),
        diagnostics: pack.diagnostics.clone(),
        section: PreviousSection {
            searchable,
            trigrams: pack.section.trigrams.clone(),
            orders,
        },
    }
}

#[test]
fn a_previous_schema_pack_rebuilds_into_the_current_one() -> Result<(), AppError> {
    let dataset = fixture();
    let current = fixture_pack(&dataset);
    let searchable = vec![
        "에이레\0eire\0eire".to_owned(),
        "황무지\0waste\0waste".to_owned(),
    ];
    let bytes = ENVELOPE.encode(&previous(&current, searchable))?;
    let directory = std::env::temp_dir().join(format!(
        "eu5-location-filter-previous-pack-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).map_err(|source| AppError::io("create", &directory, source))?;
    let path = directory.join("ko.1.bitcode.zst");
    fs::write(&path, &bytes).map_err(|source| AppError::io("write", &path, source))?;

    // The application's reader does not accept the old layout as a current pack.
    let as_current = load_pack(&path).and_then(|pack| {
        validate_pack(pack, &dataset, GameLanguage::Korean).map(|validated| validated.language())
    });
    assert!(as_current.is_err());

    let carried = load_pack_for_rebuild(&path)?;
    assert_eq!(carried.format_version, 1);
    assert!(carried.section.orders.is_empty());
    // Before the rebuild the carried pack is still not valid.
    assert!(validate_pack(carried.clone(), &dataset, GameLanguage::Korean).is_err());
    let rebuilt = rebuild_pack(&dataset, carried)?;
    assert_eq!(rebuilt.format_version, PACK_FORMAT_VERSION);
    assert_eq!(rebuilt, current);
    let _ = fs::remove_dir_all(directory);
    Ok(())
}

#[test]
fn only_the_previous_schema_is_carried_over() -> Result<(), AppError> {
    let dataset = fixture();
    let current = fixture_pack(&dataset);
    let mut older = previous(&current, Vec::new());
    older.format_version = 0;
    assert!(matches!(
        decode_previous_schema(&ENVELOPE.encode(&older)?),
        Err(AppError::InvalidData(_))
    ));
    // A current pack is not misread as a previous one.
    let encoded = ENVELOPE.encode(&current)?;
    assert_eq!(decode_pack(&encoded)?, current);
    assert!(decode_previous_schema(&encoded).is_err());
    assert!(decode_previous_schema(b"not a pack").is_err());
    Ok(())
}
