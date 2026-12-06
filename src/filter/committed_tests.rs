//! The committed index is what the committed dataset produces, checked without compressing
//! anything, so it runs with the default tests.

use std::cmp::Ordering;

use super::section::search_strings;
use super::sort_compare::{SortKeys, compare};
use crate::AppError;
use crate::lang_pack::{StoredOrder, resolve_text};
use crate::model::Dataset;

/// Whether both directions of `order` are strictly increasing under the column comparison.
///
/// The comparison breaks ties by location ID, so it is a total order and a sorted permutation
/// has no equal neighbours. Index validation has already shown each direction to be a
/// permutation; strictly increasing neighbours then make it the one sorted order.
fn is_sorted(dataset: &Dataset, keys: &SortKeys, order: &StoredOrder) -> bool {
    [(&order.ascending, true), (&order.descending, false)]
        .into_iter()
        .all(|(ids, ascending)| {
            ids.windows(2).all(|pair| {
                matches!(pair, [left, right]
                    if compare(dataset, keys, *left, *right, order.field, ascending)
                        == Ordering::Less)
            })
        })
}

#[test]
fn committed_index_holds_the_search_text_and_sorted_orders_of_its_dataset() -> Result<(), AppError>
{
    let (dataset, index) = crate::embedded::load()?;
    index.validate(&dataset)?;
    let text = resolve_text(&dataset, None);
    assert!(
        index.english.searchable == search_strings(&dataset, &text),
        "the English search text was not built from this dataset's names"
    );
    let identifiers = SortKeys::identifiers(&dataset);
    for order in &index.orders {
        assert!(
            is_sorted(&dataset, &identifiers, order),
            "{:?} is not the sorted order",
            order.field
        );
    }
    let labels = SortKeys::labels(&text);
    for order in &index.english.orders {
        assert!(
            is_sorted(&dataset, &labels, order),
            "{:?} is not the sorted order",
            order.field
        );
    }
    Ok(())
}
