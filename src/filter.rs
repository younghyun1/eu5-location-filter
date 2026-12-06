//! Allocation-bounded queries over bundled facet, numeric, search, and sort indexes.
//!
//! Language-independent data (facets, numeric ranges, and twelve sort orders) is stored once in
//! the index. Search text, trigram postings, and the thirteen label-ordered sorts form a
//! language section: the English one lives in the index, every other language in its pack.
//! Installing a pack switches which section queries read, without touching the rest.

use std::sync::Arc;

use crate::AppError;
use crate::lang_pack::{
    self, DigestedDataset, GameLanguage, LABEL_SORT_FIELDS, Labels, ResolvedText,
    StoredLanguagePack, StoredLanguageSection, StoredPackSection, ValidatedLanguagePack,
};
use crate::model::{Dataset, LocationId};

mod bitmap;
#[cfg(test)]
mod committed_tests;
mod facets;
mod index;
#[cfg(test)]
mod indexed_tests;
mod numeric;
#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod pairing_tests;
mod posting;
mod query;
#[cfg(test)]
mod reference;
mod search;
mod section;
mod sort;
mod sort_compare;
#[cfg(test)]
pub(crate) mod test_fixture;
#[cfg(test)]
mod tests;
mod text;
#[cfg(all(test, feature = "desktop"))]
mod timings;
mod types;

pub use index::StoredFilterIndex;
pub(crate) use section::{ActiveSection, PackSectionRuntime};
pub(crate) use sort::OrderRanks;
use sort::{ColumnOrder, SortOrders};
pub(crate) use text::fold_search;
pub use types::{FilterSet, FloatRange, SortField, parse_optional_number};

/// Precomputed indexes plus at most one installed language pack; queries allocate only
/// bounded masks and result IDs.
pub struct FilterEngine {
    /// The dataset with its dictionary digest, computed once when the engine was built or
    /// restored, so validating or installing a pack checks its pairing without rehashing the
    /// dictionary.
    dataset: DigestedDataset,
    sort_orders: SortOrders,
    query_index: query::QueryIndex,
    english: StoredLanguageSection,
    /// Ranks of the English label orders, derived when the index is restored.
    english_ranks: Vec<OrderRanks>,
    /// Active non-English pack; one at a time, so memory stays bounded by one pack.
    pack: Option<ValidatedLanguagePack>,
    #[cfg(test)]
    reference_food: std::collections::HashSet<crate::model::SymbolId>,
}

impl FilterEngine {
    /// Builds indexes for an external dataset or a synthetic test fixture.
    #[must_use]
    pub fn new(dataset: Arc<Dataset>) -> Self {
        let dataset = DigestedDataset::new(dataset);
        let stored = Self::stored_index(dataset.dataset(), dataset.digest());
        // The orders were sorted a moment ago, so their ranks need no permutation check.
        let ranks = index::IndexRanks {
            independent: sort::built_ranks(&stored.orders),
            english: sort::built_ranks(&stored.english.orders),
        };
        Self::restore(dataset, stored, ranks)
    }

    /// Builds the deterministic payload offline, without accessing the game installation.
    #[must_use]
    pub fn build_stored_index(dataset: &Dataset) -> StoredFilterIndex {
        Self::stored_index(
            dataset,
            lang_pack::dictionary_digest(&dataset.stored.dictionary),
        )
    }

    /// [`Self::build_stored_index`] with `dictionary_digest`, the digest of `dataset`'s own
    /// dictionary, already computed by the caller.
    fn stored_index(dataset: &Dataset, dictionary_digest: u64) -> StoredFilterIndex {
        let text = lang_pack::resolve_text(dataset, None);
        StoredFilterIndex {
            format_version: index::INDEX_FORMAT_VERSION,
            app_id: crate::model::EU5_APP_ID,
            build_id: dataset.stored.build_id,
            location_count: u32::try_from(dataset.stored.locations.len()).unwrap_or(u32::MAX),
            dictionary_digest,
            orders: sort::independent_orders(dataset),
            query: query::QueryIndex::build(dataset),
            english: section::build(dataset, &text),
        }
    }

    /// Restores validated indexes without runtime index generation or sorting.
    ///
    /// Fails when the index was built for another dataset: another build, another record
    /// count, or other dictionary text under the same build ID.
    pub fn from_stored_index(
        dataset: Arc<Dataset>,
        stored: StoredFilterIndex,
    ) -> Result<Self, AppError> {
        let dataset = DigestedDataset::new(dataset);
        let ranks = stored.checked_ranks(dataset.dataset(), dataset.digest())?;
        Ok(Self::restore(dataset, stored, ranks))
    }

    fn restore(
        dataset: DigestedDataset,
        stored: StoredFilterIndex,
        ranks: index::IndexRanks,
    ) -> Self {
        let StoredFilterIndex {
            orders,
            query,
            english,
            ..
        } = stored;
        Self {
            #[cfg(test)]
            reference_food: reference::food_raw_materials(dataset.dataset()),
            dataset,
            sort_orders: SortOrders::from_stored(orders, ranks.independent),
            query_index: query,
            english,
            english_ranks: ranks.english,
            pack: None,
        }
    }

    /// Dataset the engine queries.
    #[must_use]
    pub const fn dataset(&self) -> &Arc<Dataset> {
        self.dataset.dataset()
    }

    /// The dataset with the dictionary digest computed when the engine was built or restored.
    /// The desktop pack worker cannot hold the engine, so it takes a clone of this and pairs a
    /// pack with it, as the browser does through [`Self::validate_language_pack`].
    #[cfg(feature = "desktop")]
    #[must_use]
    pub(crate) const fn digested_dataset(&self) -> &DigestedDataset {
        &self.dataset
    }

    /// Language of the active section: the installed pack's, else English.
    #[must_use]
    pub fn active_language(&self) -> GameLanguage {
        match &self.pack {
            Some(pack) => pack.language(),
            None => GameLanguage::English,
        }
    }

    /// Display text for the active language with English fallback.
    #[must_use]
    pub fn labels(&self) -> Labels<'_> {
        Labels::new(self.dataset().as_ref(), self.pack.as_ref())
    }

    /// Validates a decoded pack against this engine's dataset, pairing it by the dictionary
    /// digest kept from when the engine was restored. The browser validates fetched packs
    /// here, inside update on the page's only thread, where hashing the whole dictionary
    /// again for every pack would lengthen the pause; the desktop worker pairs packs the same
    /// way through a clone of the engine's dataset and digest.
    pub fn validate_language_pack(
        &self,
        stored: StoredLanguagePack,
        expected: GameLanguage,
    ) -> Result<ValidatedLanguagePack, AppError> {
        lang_pack::validate_paired(stored, &self.dataset, expected)
    }

    /// Replaces any installed pack after a constant-time pairing re-check.
    ///
    /// A pack validated against another dataset fails with `AppError::PackMismatch` and
    /// leaves the current pack in place.
    pub fn install_language_pack(&mut self, pack: ValidatedLanguagePack) -> Result<(), AppError> {
        let stored = pack.stored();
        let dataset = &self.dataset().stored;
        if stored.build_id != dataset.build_id
            || usize::try_from(stored.location_count).ok() != Some(dataset.locations.len())
            || usize::try_from(stored.symbol_count).ok() != Some(dataset.dictionary.len())
            || stored.dictionary_digest != self.dataset.digest()
        {
            return Err(AppError::PackMismatch(format!(
                "the {} pack was validated against another dataset",
                pack.language().code()
            )));
        }
        self.pack = Some(pack);
        Ok(())
    }

    /// Reverts to English and returns the language that was installed.
    pub fn drop_language_pack(&mut self) -> Option<GameLanguage> {
        self.pack.take().map(|pack| pack.language())
    }

    /// Intersects indexed criteria, verifies search candidates, and orders matching IDs.
    #[must_use]
    pub fn apply(&self, filters: &FilterSet, sort: SortField, ascending: bool) -> Vec<LocationId> {
        let mask = self
            .query_index
            .apply(self.dataset(), self.section(), filters);
        match self.order(sort) {
            Some(column) => sort::select(column, &mask, ascending),
            None => Vec::new(),
        }
    }

    /// Preserves selection only while its ID remains in the filtered index.
    #[must_use]
    pub fn preserve_selection(
        selected: Option<LocationId>,
        visible: &[LocationId],
    ) -> Option<LocationId> {
        selected.filter(|id| visible.contains(id))
    }

    /// Section that search and label-ordered sorts read: the pack's, else English.
    fn section(&self) -> ActiveSection<'_> {
        match &self.pack {
            Some(pack) => pack.section(),
            None => ActiveSection {
                searchable: &self.english.searchable,
                trigrams: &self.english.trigrams,
                orders: &self.english.orders,
                ranks: &self.english_ranks,
            },
        }
    }

    /// Order for a column, from the active section when the column sorts by a label.
    fn order(&self, field: SortField) -> Option<ColumnOrder<'_>> {
        if lang_pack::is_label_dependent(field) {
            let section = self.section();
            sort::find(&LABEL_SORT_FIELDS, section.orders, section.ranks, field)
        } else {
            self.sort_orders.get(field)
        }
    }
}

/// Builds a pack's postings and label orders from the pack's resolved text.
#[cfg(any(feature = "desktop", test))]
pub(crate) fn build_pack_section(dataset: &Dataset, text: &ResolvedText<'_>) -> StoredPackSection {
    section::build_for_pack(dataset, text)
}

/// Validates a pack's section against the search text built from `text` and returns that text
/// with the ranks of the pack's orders.
pub(crate) fn validate_pack_section(
    section: &StoredPackSection,
    dataset: &Dataset,
    text: &ResolvedText<'_>,
) -> Result<PackSectionRuntime, AppError> {
    section::validate_for_pack(section, dataset, text)
}
