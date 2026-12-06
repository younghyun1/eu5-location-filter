//! Serializable language-independent indexes and the English language section.

use bitcode::{Decode, Encode};

use super::sort::{self, OrderRanks};
use crate::AppError;
use crate::lang_pack::{
    LANGUAGE_INDEPENDENT_SORT_FIELDS, StoredLanguageSection, StoredOrder, dictionary_digest,
};
use crate::model::{Dataset, EU5_APP_ID};

/// Schema version for the independent filter-index bundle.
///
/// Version 7 stopped storing inverse sort ranks, which loading derives from the permutations,
/// and added the dictionary digest that ties the index to one dataset's text. Version 6 moved
/// search text, trigram postings and the label-ordered sorts into the English
/// [`StoredLanguageSection`].
pub const INDEX_FORMAT_VERSION: u16 = 7;

/// Complete payload stored in `eu5-indexes.bitcode.zst`.
///
/// Bitcode encodes fields in declaration order, so the order below is part of the schema.
#[derive(Clone, Debug, Default, Decode, Encode, PartialEq)]
pub struct StoredFilterIndex {
    /// Index schema version.
    pub format_version: u16,
    /// EU5 Steam application ID.
    pub app_id: u32,
    /// Build ID of the paired location dataset.
    pub build_id: u64,
    /// Record count of the paired location dataset.
    pub location_count: u32,
    /// [`dictionary_digest`] of the paired dataset. The search text and the label orders are
    /// computed from dictionary strings, and two imports can share a build ID and a record
    /// count, so only the digest shows that an index was built from other text.
    pub dictionary_digest: u64,
    /// Orders for `LANGUAGE_INDEPENDENT_SORT_FIELDS`, in that order.
    pub orders: Vec<StoredOrder>,
    /// Offline facet and numeric-range indexes.
    pub(super) query: super::query::QueryIndex,
    /// English search text, trigram postings, and label-ordered sorts.
    pub english: StoredLanguageSection,
}

/// Ranks derived while an index is checked, in the positions of the orders they invert.
pub(super) struct IndexRanks {
    /// Ranks of `StoredFilterIndex::orders`.
    pub(super) independent: Vec<OrderRanks>,
    /// Ranks of the English section's orders.
    pub(super) english: Vec<OrderRanks>,
}

impl StoredFilterIndex {
    /// Validates pairing, dimensions, fields, and every location permutation.
    pub fn validate(&self, dataset: &Dataset) -> Result<(), AppError> {
        let digest = dictionary_digest(&dataset.stored.dictionary);
        self.checked_ranks(dataset, digest).map(|_| ())
    }

    /// [`Self::validate`] with the dataset's digest already computed, returning the ranks that
    /// the permutation check produces so the engine does not walk the orders twice.
    pub(super) fn checked_ranks(
        &self,
        dataset: &Dataset,
        digest: u64,
    ) -> Result<IndexRanks, AppError> {
        if self.format_version != INDEX_FORMAT_VERSION || self.app_id != EU5_APP_ID {
            return Err(AppError::InvalidData(
                "filter index schema or application ID is unsupported".to_owned(),
            ));
        }
        let count = dataset.stored.locations.len();
        if self.build_id != dataset.stored.build_id
            || usize::try_from(self.location_count).ok() != Some(count)
            || self.dictionary_digest != digest
        {
            return Err(AppError::InvalidData(
                "filter index does not match the location dataset".to_owned(),
            ));
        }
        let independent =
            sort::checked_ranks(&LANGUAGE_INDEPENDENT_SORT_FIELDS, &self.orders, count)?;
        self.query.validate(dataset)?;
        let english = super::section::validate_english(&self.english, dataset)?;
        Ok(IndexRanks {
            independent,
            english,
        })
    }
}
