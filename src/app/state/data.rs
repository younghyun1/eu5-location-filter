//! The loaded dataset and everything derived from it.

use std::sync::Arc;

use crate::app::i18n::Locale;
use crate::app::load::LoadedData;
use crate::app::view_model::{FacetOptions, FacetSymbols, SortState};
use crate::filter::{FilterEngine, FilterSet};
use crate::model::{Dataset, LocationId};

/// Everything that exists only once a dataset is loaded. `Phase::Ready` owns it, so none of it
/// can exist before its dataset or outlive it.
pub(crate) struct DataState {
    /// Immutable dataset shared with the engine and background pack validation.
    pub(crate) dataset: Arc<Dataset>,
    /// Owned by value because installing a language pack takes `&mut self`.
    pub(crate) engine: FilterEngine,
    /// Current filtered and sorted result IDs; the only copy, borrowed by the grid.
    pub(crate) results: Vec<LocationId>,
    /// Changes whenever `results` is replaced (filter, search, sort or game language), which
    /// tells the grid to leave its old scroll position. A new dataset starts it at zero again
    /// without risk: data is installed only after a phase without data, in which the view puts
    /// an empty element where the grid was, so the grid's tree state is dropped and the next
    /// grid starts from zero as well.
    pub(crate) results_revision: u64,
    /// Distinct symbols per dataset facet, read from the records once so a locale or game
    /// language change rebuilds the option lists without scanning the records again.
    pub(crate) facet_symbols: FacetSymbols,
    /// Checklist option lists with labels folded for the active game language.
    pub(crate) options: FacetOptions,
}

impl DataState {
    /// Builds the option lists for `locale` and the first result set for `filters` and `sort`.
    #[must_use]
    pub(crate) fn new(
        data: LoadedData,
        locale: Locale,
        filters: &FilterSet,
        sort: SortState,
    ) -> Self {
        let LoadedData { dataset, engine } = data;
        let facet_symbols = FacetSymbols::collect(&dataset);
        let options = FacetOptions::build(engine.labels(), locale, &facet_symbols);
        let results = engine.apply(filters, sort.field, sort.ascending);
        Self {
            dataset,
            engine,
            results,
            results_revision: 0,
            facet_symbols,
            options,
        }
    }
}
