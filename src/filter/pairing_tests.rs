//! An index pairs with one dataset's text, not only with its build ID and record count.

use std::sync::Arc;

use super::indexed_tests::varied_fixture;
use super::test_fixture::fixture;
use super::{FilterEngine, FilterSet, SortField, sort};
use crate::AppError;
use crate::lang_pack::{LABEL_SORT_FIELDS, LANGUAGE_INDEPENDENT_SORT_FIELDS};

#[test]
fn an_index_built_from_other_names_is_rejected() {
    let dataset = fixture();
    let index = FilterEngine::build_stored_index(&dataset);
    // A re-import of the same build with one changed name: build ID and record count agree,
    // so only the text can tell the two datasets apart.
    let mut renamed = fixture();
    renamed.stored.dictionary[1] = "Eriu".to_owned();
    assert_eq!(renamed.stored.build_id, dataset.stored.build_id);
    assert_eq!(
        renamed.stored.locations.len(),
        dataset.stored.locations.len()
    );
    assert!(index.validate(&renamed).is_err());
    let stale = FilterEngine::from_stored_index(Arc::new(renamed), index.clone());
    assert!(matches!(stale, Err(AppError::InvalidData(_))));
    assert!(FilterEngine::from_stored_index(Arc::new(dataset), index).is_ok());
}

#[test]
fn an_index_with_another_digest_or_schema_is_rejected() {
    let dataset = fixture();
    let index = FilterEngine::build_stored_index(&dataset);
    let mut other = index.clone();
    other.dictionary_digest ^= 1;
    assert!(other.validate(&dataset).is_err());
    let mut older = index.clone();
    older.format_version -= 1;
    assert!(older.validate(&dataset).is_err());
    assert!(index.validate(&dataset).is_ok());
}

#[test]
fn ranks_checked_at_load_equal_ranks_of_a_fresh_build() {
    let dataset = varied_fixture();
    let index = FilterEngine::build_stored_index(&dataset);
    let count = dataset.stored.locations.len();
    let independent =
        sort::checked_ranks(&LANGUAGE_INDEPENDENT_SORT_FIELDS, &index.orders, count).ok();
    assert_eq!(independent, Some(sort::built_ranks(&index.orders)));
    let english = sort::checked_ranks(&LABEL_SORT_FIELDS, &index.english.orders, count).ok();
    assert_eq!(english, Some(sort::built_ranks(&index.english.orders)));
    // The wrong field list is refused even when every permutation is valid.
    assert!(sort::checked_ranks(&LABEL_SORT_FIELDS, &index.orders, count).is_err());
}

#[test]
fn a_restored_engine_orders_sparse_results_like_a_built_one() -> Result<(), AppError> {
    let dataset = Arc::new(varied_fixture());
    let index = FilterEngine::build_stored_index(&dataset);
    let restored = FilterEngine::from_stored_index(Arc::clone(&dataset), index)?;
    let built = FilterEngine::new(dataset);
    // Eight rows out of 257 take the rank-sorting path, which reads the derived ranks.
    let filters = FilterSet {
        search: "kourim".to_owned(),
        coastal: [true].into_iter().collect(),
        kinds: [crate::model::LocationKind::Land].into_iter().collect(),
        ..FilterSet::default()
    };
    for field in SortField::ALL {
        for ascending in [true, false] {
            let rows = restored.apply(&filters, field, ascending);
            assert!(sort::use_ranks(rows.len(), 257), "{} rows", rows.len());
            assert_eq!(rows, built.apply(&filters, field, ascending));
            assert_eq!(rows, restored.apply_scan(&filters, field, ascending));
        }
    }
    Ok(())
}
