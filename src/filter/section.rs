//! Language sections: per-location search text, trigram postings, and label-ordered sorts.
//!
//! The English section lives in the filter index and stores its search text. A language pack
//! stores only postings and orders: its search text is a function of its names and of the
//! dataset, so validation builds it once and keeps it instead of comparing it with a stored
//! copy. Both forms are built and checked here so they cannot disagree about the format.

use super::sort::{self, OrderRanks};
use super::{search, sort_compare::SortKeys, text::fold_search};
use crate::AppError;
use crate::lang_pack::{
    LABEL_SORT_FIELDS, ResolvedText, StoredLanguageSection, StoredOrder, StoredPackSection,
    TrigramPosting,
};
use crate::model::{Dataset, LocationRecord};

/// Search and label-sort data of one language as queries read it, borrowed from the index's
/// English section or from the installed pack.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ActiveSection<'a> {
    /// Search text per location ID.
    pub(crate) searchable: &'a [String],
    /// Trigram postings over `searchable`.
    pub(crate) trigrams: &'a [TrigramPosting],
    /// Orders for `LABEL_SORT_FIELDS`.
    pub(crate) orders: &'a [StoredOrder],
    /// Ranks of `orders`, in the same positions.
    pub(crate) ranks: &'a [OrderRanks],
}

/// What validating a pack section produces besides the verdict.
pub(crate) struct PackSectionRuntime {
    /// Search text per location ID, built from the pack's names.
    pub(crate) searchable: Vec<String>,
    /// Ranks of the pack's orders, in the same positions.
    pub(crate) ranks: Vec<OrderRanks>,
}

/// Builds the index's English section from resolved English text.
pub(super) fn build(dataset: &Dataset, text: &ResolvedText<'_>) -> StoredLanguageSection {
    let searchable = search_strings(dataset, text);
    let trigrams = search::build(&searchable);
    let orders = sort::label_orders(dataset, &SortKeys::labels(text));
    StoredLanguageSection {
        searchable,
        trigrams,
        orders,
    }
}

/// Builds a pack's section from the pack's resolved text; the search text is not kept.
#[cfg(any(feature = "desktop", test))]
pub(super) fn build_for_pack(dataset: &Dataset, text: &ResolvedText<'_>) -> StoredPackSection {
    let StoredLanguageSection {
        trigrams, orders, ..
    } = build(dataset, text);
    StoredPackSection { trigrams, orders }
}

/// Checks the stored English section and returns the ranks of its orders.
///
/// Its search text is not compared with the dataset here: the index's dictionary digest
/// already ties the section to the text it was built from.
pub(super) fn validate_english(
    section: &StoredLanguageSection,
    dataset: &Dataset,
) -> Result<Vec<OrderRanks>, AppError> {
    let count = dataset.stored.locations.len();
    if section.searchable.len() != count {
        return Err(AppError::InvalidData(
            "language section search text does not match the location count".to_owned(),
        ));
    }
    check(
        &section.trigrams,
        &section.orders,
        &section.searchable,
        count,
    )
}

/// Checks a pack's section against the search text built from `text`, the pack's own resolved
/// names, and returns that text with the ranks of the pack's orders.
///
/// The postings are bounded by the search text lengths, so the text is built first.
pub(super) fn validate_for_pack(
    section: &StoredPackSection,
    dataset: &Dataset,
    text: &ResolvedText<'_>,
) -> Result<PackSectionRuntime, AppError> {
    let searchable = search_strings(dataset, text);
    let ranks = check(
        &section.trigrams,
        &section.orders,
        &searchable,
        dataset.stored.locations.len(),
    )?;
    Ok(PackSectionRuntime { searchable, ranks })
}

/// Posting bounds, the order field list, and every permutation.
fn check(
    trigrams: &[TrigramPosting],
    orders: &[StoredOrder],
    searchable: &[String],
    count: usize,
) -> Result<Vec<OrderRanks>, AppError> {
    search::validate(trigrams, searchable)?;
    sort::checked_ranks(&LABEL_SORT_FIELDS, orders, count)
}

/// Search text of every location, in location ID order.
pub(super) fn search_strings(dataset: &Dataset, text: &ResolvedText<'_>) -> Vec<String> {
    dataset
        .stored
        .locations
        .iter()
        .enumerate()
        .map(|(slot, record)| search_text(dataset, record, text.names.get(slot).copied()))
        .collect()
}

/// Folded localized name when it adds something, then the folded English name and identifier,
/// joined by NUL so a query cannot match across two of them.
///
/// The English form is exactly `fold_search(name) NUL fold_search(key)`, so English search is
/// unchanged by the split into sections.
fn search_text(dataset: &Dataset, record: &LocationRecord, localized: Option<&str>) -> String {
    let english = fold_search(dataset.symbol(record.name).unwrap_or_default());
    let key = fold_search(dataset.symbol(record.key).unwrap_or_default());
    let localized = localized
        .map(fold_search)
        .filter(|value| !value.is_empty() && *value != english);
    let extra = localized.as_ref().map_or(0, |value| value.len() + 1);
    let mut output = String::with_capacity(extra + english.len() + 1 + key.len());
    if let Some(localized) = &localized {
        output.push_str(localized);
        output.push('\0');
    }
    output.push_str(&english);
    output.push('\0');
    output.push_str(&key);
    output
}
