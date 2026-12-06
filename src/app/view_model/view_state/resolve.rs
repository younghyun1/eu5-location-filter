//! Resolution of raw view-state values against the loaded dataset.

use super::decode::{RawItem, RawViewState};
use crate::app::view_model::{FacetId, FacetOptions, OptionValue, SortState, set_selected};
use crate::filter::FilterSet;
use crate::model::{Dataset, LocationId, LocationKind};

/// A view state ready to replace the application's filter, sort and selection state.
#[derive(Clone, Debug)]
pub(crate) struct ResolvedView {
    /// Filters with every unknown item dropped.
    pub(crate) filters: FilterSet,
    /// Sort.
    pub(crate) sort: SortState,
    /// Selection candidate; update keeps it only if it is in the new results.
    pub(crate) selected: Option<LocationId>,
}

/// Resolves facet items through each facet's option list (dropping unknown items and missing
/// values where a facet has none) and the selected key against the location keys of
/// `dataset`.
#[must_use]
pub(crate) fn resolve(
    raw: &RawViewState,
    options: &FacetOptions,
    dataset: &Dataset,
) -> ResolvedView {
    let mut filters = FilterSet {
        search: raw.search.clone(),
        food_producing_only: raw.food_only,
        rgb: raw.rgb,
        harbor_range: raw.harbor_range,
        movement_x: raw.movement_x,
        movement_y: raw.movement_y,
        show_impassable: raw.show_impassable,
        ..FilterSet::default()
    };
    for facet in FacetId::ALL {
        let items = raw.facets.get(facet.index()).and_then(Option::as_ref);
        let applied = match items {
            Some(items) => apply_items(&mut filters, options, facet, items),
            None => 0,
        };
        // Type defaults to land only both when absent and when every listed kind was dropped;
        // only an empty list (`k.`) means every kind.
        let empty_list = matches!(items, Some(items) if items.is_empty());
        if facet == FacetId::Kind && applied == 0 && !empty_list {
            filters.kinds.insert(LocationKind::Land);
        }
    }
    let selected = match raw.selected.as_deref() {
        Some(key) => location_with_key(dataset, key),
        None => None,
    };
    ResolvedView {
        filters,
        sort: raw.sort,
        selected,
    }
}

/// Location whose key is exactly `key`, found in one pass over the records. A view state names
/// at most one location and the host sends at most one per page load, so a lookup table built
/// at every start would cost more than every search it could ever answer.
fn location_with_key(dataset: &Dataset, key: &str) -> Option<LocationId> {
    dataset
        .stored
        .locations
        .iter()
        .find(|record| dataset.symbol(record.key) == Some(key))
        .map(|record| record.id)
}

/// Selects every item that names an option of the facet and returns how many did.
fn apply_items(
    filters: &mut FilterSet,
    options: &FacetOptions,
    facet: FacetId,
    items: &[RawItem],
) -> usize {
    let list = options.get(facet);
    let mut applied = 0;
    for item in items {
        let value = match item {
            RawItem::Missing if facet.has_missing_option() => Some(OptionValue::Symbol(None)),
            RawItem::Missing => None,
            // An escaped `!` decodes to the text "!", which must not reach the missing option.
            RawItem::Key(key) => match list.find_key(key) {
                Some(OptionValue::Symbol(None)) | None => None,
                Some(value) => Some(value),
            },
        };
        if let Some(value) = value {
            // A repeated item changes nothing but still counts as named.
            let _ = set_selected(filters, facet, value, true);
            applied += 1;
        }
    }
    applied
}
