//! A dataset bundled with the digest of its own dictionary, so pairing checks that skip hashing
//! the dictionary again cannot be handed the digest of other content.

use std::sync::Arc;

use super::dictionary_digest;
use crate::model::Dataset;

/// A dataset and [`dictionary_digest`] of that same dataset's dictionary.
///
/// Pairing a language pack compares the pack's digest with this one, and the digest is the
/// only check of the dictionary's content: with the digest of other text, a pack built for
/// that text, with the same build ID and counts, would pass and be validated against a dataset
/// it was not built for. Only [`Self::new`] builds a value, and it hashes the dataset it is
/// given, so the two always agree. The filter engine keeps one from when it was built or
/// restored, and the desktop pack worker, which cannot hold the engine, takes a clone of it.
#[derive(Clone, Debug)]
pub(crate) struct DigestedDataset {
    /// The dataset.
    dataset: Arc<Dataset>,
    /// `dictionary_digest(&dataset.stored.dictionary)`.
    digest: u64,
}

impl DigestedDataset {
    /// Hashes the dictionary of `dataset` once.
    #[must_use]
    pub(crate) fn new(dataset: Arc<Dataset>) -> Self {
        let digest = dictionary_digest(&dataset.stored.dictionary);
        Self { dataset, digest }
    }

    /// The dataset.
    #[must_use]
    pub(crate) const fn dataset(&self) -> &Arc<Dataset> {
        &self.dataset
    }

    /// The digest of the dataset's dictionary.
    #[must_use]
    pub(crate) const fn digest(&self) -> u64 {
        self.digest
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::DigestedDataset;
    use crate::filter::test_fixture::fixture;
    use crate::lang_pack::dictionary_digest;

    #[test]
    fn the_digest_is_the_one_of_the_datasets_own_dictionary() {
        let dataset = Arc::new(fixture());
        let paired = DigestedDataset::new(Arc::clone(&dataset));
        assert_eq!(
            paired.digest(),
            dictionary_digest(&dataset.stored.dictionary)
        );
        assert!(Arc::ptr_eq(paired.dataset(), &dataset));

        let mut other = fixture();
        if let Some(text) = other.stored.dictionary.first_mut() {
            text.push('x');
        }
        let other = DigestedDataset::new(Arc::new(other));
        assert_ne!(
            other.digest(),
            paired.digest(),
            "other text, another digest"
        );
    }
}
