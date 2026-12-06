//! Build-time embedded location and filter-index bundles, plus desktop language packs.

use crate::filter::StoredFilterIndex;
#[cfg(feature = "desktop")]
use crate::lang_pack::GameLanguage;
use crate::model::Dataset;
use crate::{AppError, index_storage, storage};

#[cfg(all(test, feature = "desktop"))]
mod pack_tests;

const LOCATIONS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/eu5-locations.bitcode.zst"));
const INDEXES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/eu5-indexes.bitcode.zst"));

/// Includes the pack `build.rs` staged as `OUT_DIR/lang-<code>.bitcode.zst`; the build script
/// writes an empty file when `assets/lang` has no pack for that code.
#[cfg(feature = "desktop")]
macro_rules! staged_pack {
    ($code:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/lang-", $code, ".bitcode.zst"))
    };
}

/// Decodes both committed bundles into memory without accessing game files.
pub fn load() -> Result<(Dataset, StoredFilterIndex), AppError> {
    if LOCATIONS.is_empty() || INDEXES.is_empty() {
        return Err(AppError::InvalidData(
            "embedded EU5 bundles are missing from this build".to_owned(),
        ));
    }
    Ok((
        storage::decode_blob(LOCATIONS)?,
        index_storage::decode_index(INDEXES)?,
    ))
}

/// Compressed pack embedded in the desktop binary, or `None` for English (which lives in the
/// main bundles) and for a language whose pack was absent when this binary was built.
///
/// The bytes are not decoded here; callers decode and validate them off the UI thread.
#[cfg(feature = "desktop")]
#[must_use]
pub fn language_pack(language: GameLanguage) -> Option<&'static [u8]> {
    let bytes: &'static [u8] = match language {
        GameLanguage::English => return None,
        GameLanguage::French => staged_pack!("fr"),
        GameLanguage::German => staged_pack!("de"),
        GameLanguage::Spanish => staged_pack!("es"),
        GameLanguage::BrazilianPortuguese => staged_pack!("pt-br"),
        GameLanguage::Polish => staged_pack!("pl"),
        GameLanguage::Russian => staged_pack!("ru"),
        GameLanguage::Turkish => staged_pack!("tr"),
        GameLanguage::Japanese => staged_pack!("ja"),
        GameLanguage::Korean => staged_pack!("ko"),
        GameLanguage::SimplifiedChinese => staged_pack!("zh-hans"),
    };
    if bytes.is_empty() { None } else { Some(bytes) }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use super::load;
    use crate::filter::{FilterEngine, FilterSet, SortField};

    #[test]
    fn committed_bundles_decode_and_pair() {
        let loaded = load();
        assert!(loaded.is_ok());
        let Ok((dataset, index)) = loaded else {
            return;
        };
        assert_eq!(dataset.stored.locations.len(), 28_573);
        assert_eq!(dataset.stored.build_id, crate::model::EU5_BUILD_ID);
        assert_eq!(index.build_id, crate::model::EU5_BUILD_ID);
        assert_eq!(
            dataset
                .stored
                .locations
                .iter()
                .filter(|record| record.kind == crate::model::LocationKind::Impassable)
                .count(),
            1_902
        );
        assert!(dataset.stored.locations.iter().all(|record| {
            dataset.symbol(record.topography) != Some("salt_pans")
                || (record.kind == crate::model::LocationKind::Impassable
                    && record.static_population_capacity.is_none())
        }));
        let heard_island = dataset
            .stored
            .locations
            .iter()
            .find(|record| dataset.symbol(record.key) == Some("heard_island"));
        assert!(heard_island.is_some_and(|record| {
            record.kind == crate::model::LocationKind::Impassable
                && record.static_population_capacity.is_none()
        }));
        let tortosa = dataset
            .stored
            .locations
            .iter()
            .find(|record| dataset.symbol(record.key) == Some("tortosa"));
        assert_eq!(
            tortosa.and_then(|record| record.river.map(|river| river.level.0)),
            Some(1)
        );
        let kotor = dataset
            .stored
            .locations
            .iter()
            .find(|record| dataset.symbol(record.key) == Some("kotor"));
        assert_eq!(
            kotor.and_then(|record| {
                record
                    .static_population_capacity
                    .map(|capacity| capacity.equator.0)
            }),
            Some(2_661)
        );
        let dataset = Arc::new(dataset);
        let engine = FilterEngine::from_stored_index(Arc::clone(&dataset), index);
        assert!(engine.is_ok());
        let Ok(engine) = engine else { return };
        assert_eq!(
            engine
                .apply(&FilterSet::default(), SortField::Name, true)
                .len(),
            28_573
        );
        let food_results = engine.apply(
            &FilterSet {
                food_producing_only: true,
                ..FilterSet::default()
            },
            SortField::Name,
            true,
        );
        assert_eq!(food_results.len(), 12_341);
        assert!(food_results.iter().all(|id| {
            dataset
                .location(*id)
                .and_then(|record| record.raw_material)
                .and_then(|material| dataset.symbol(material))
                .is_some_and(crate::model::is_food_producing)
        }));
        let represented_food_materials: BTreeSet<&str> = food_results
            .iter()
            .filter_map(|id| dataset.location(*id))
            .filter_map(|record| record.raw_material)
            .filter_map(|material| dataset.symbol(material))
            .collect();
        assert_eq!(
            represented_food_materials,
            BTreeSet::from([
                "beeswax",
                "fish",
                "fruit",
                "fur",
                "horses",
                "legumes",
                "livestock",
                "maize",
                "millet",
                "olives",
                "potato",
                "rice",
                "wheat",
                "wild_game",
                "wool",
            ])
        );
        for search in ["N'Goussa", "N Goussa", "ngoussa", "n_goussa"] {
            let results = engine.apply(
                &FilterSet {
                    search: search.to_owned(),
                    ..FilterSet::default()
                },
                SortField::Name,
                true,
            );
            assert_eq!(results.len(), 1, "unexpected result count for {search:?}");
            assert_eq!(
                results
                    .first()
                    .and_then(|id| dataset.location(*id))
                    .and_then(|record| dataset.symbol(record.key)),
                Some("ngoussa")
            );
        }
        let mut heard_filter = FilterSet {
            search: "heard_island".to_owned(),
            show_impassable: false,
            ..FilterSet::default()
        };
        assert!(
            engine
                .apply(&heard_filter, SortField::Name, true)
                .is_empty()
        );
        heard_filter.show_impassable = true;
        assert_eq!(engine.apply(&heard_filter, SortField::Name, true).len(), 1);
    }
}
