//! The distinct symbols each dataset facet uses, collected once per dataset.

use crate::app::view_model::FacetId;
use crate::model::{Dataset, LocationRecord, SymbolId};

/// Reads the symbol a record contributes to one facet.
type SymbolOf = fn(&LocationRecord) -> Option<SymbolId>;

/// For every facet whose options come from the dataset, the distinct symbols its records use,
/// in ascending symbol order. They depend only on the records: a locale or game-language
/// change relabels them, so the option lists are rebuilt from these lists without reading the
/// records again. Each list is bounded by the dictionary.
#[derive(Clone, Debug, Default)]
pub(crate) struct FacetSymbols {
    /// Lists indexed by `FacetId::index`; empty for facets with fixed options.
    lists: [Vec<SymbolId>; FacetId::COUNT],
}

impl FacetSymbols {
    /// Collects the symbols of every dataset facet, one pass over the records per facet.
    #[must_use]
    pub(crate) fn collect(dataset: &Dataset) -> Self {
        Self {
            lists: FacetId::ALL.map(|facet| match symbol_of(facet) {
                Some(read) => distinct(dataset, read),
                None => Vec::new(),
            }),
        }
    }

    /// Symbols of a facet; empty for a facet with fixed options.
    #[must_use]
    pub(super) fn get(&self, facet: FacetId) -> &[SymbolId] {
        self.lists.get(facet.index()).map_or(&[], Vec::as_slice)
    }
}

/// Accessor for the symbol a record contributes to a dataset facet; `None` for the facets whose
/// options the catalog and the data model fix.
fn symbol_of(facet: FacetId) -> Option<SymbolOf> {
    match facet {
        FacetId::Continent => Some(|record| Some(record.hierarchy.continent)),
        FacetId::Subcontinent => Some(|record| Some(record.hierarchy.subcontinent)),
        FacetId::Region => Some(|record| Some(record.hierarchy.region)),
        FacetId::Area => Some(|record| Some(record.hierarchy.area)),
        FacetId::Province => Some(|record| Some(record.hierarchy.province)),
        FacetId::Topography => Some(|record| Some(record.topography)),
        FacetId::Vegetation => Some(|record| record.vegetation),
        FacetId::Climate => Some(|record| record.climate),
        FacetId::Religion => Some(|record| record.religion),
        FacetId::Culture => Some(|record| record.culture),
        FacetId::RawMaterial => Some(|record| record.raw_material),
        FacetId::Modifier => Some(|record| record.modifier),
        FacetId::Kind
        | FacetId::Coastal
        | FacetId::RiverPresence
        | FacetId::RiverLevelMin
        | FacetId::RiverLevelMax
        | FacetId::HarborPresence
        | FacetId::MovementPresence => None,
    }
}

/// Distinct symbols `read` yields over all records, ascending. Marking each symbol in a table
/// as long as the dictionary and reading the table back in order needs no sort; a symbol
/// outside the dictionary has no key to show and is left out.
fn distinct(dataset: &Dataset, read: SymbolOf) -> Vec<SymbolId> {
    let mut used = vec![false; dataset.stored.dictionary.len()];
    for record in &dataset.stored.locations {
        let slot = read(record)
            .and_then(|symbol| usize::try_from(symbol.0).ok())
            .and_then(|index| used.get_mut(index));
        if let Some(slot) = slot {
            *slot = true;
        }
    }
    used.iter()
        .enumerate()
        .filter(|(_, used)| **used)
        .filter_map(|(index, _)| u32::try_from(index).ok().map(SymbolId))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::FacetSymbols;
    use crate::app::view_model::FacetId;
    use crate::app::view_model::options::test_data::{
        GOLD, HILLS, IRON, MOUNTAINS, WHEAT, dataset,
    };
    use crate::model::SymbolId;

    #[test]
    fn each_dataset_facet_lists_its_symbols_once_in_symbol_order() {
        let symbols = FacetSymbols::collect(&dataset());
        // Two of the four locations are hills; the Baltic's topography is symbol 22.
        assert_eq!(
            symbols.get(FacetId::Topography),
            [HILLS, MOUNTAINS, SymbolId(22)]
        );
        assert_eq!(symbols.get(FacetId::RawMaterial), [WHEAT, GOLD, IRON]);
        // No location of the fixture has a culture.
        assert!(symbols.get(FacetId::Culture).is_empty());
    }

    #[test]
    fn facets_with_fixed_options_have_no_symbols() {
        let symbols = FacetSymbols::collect(&dataset());
        for facet in [
            FacetId::Kind,
            FacetId::Coastal,
            FacetId::RiverPresence,
            FacetId::RiverLevelMin,
            FacetId::RiverLevelMax,
            FacetId::HarborPresence,
            FacetId::MovementPresence,
        ] {
            assert!(symbols.get(facet).is_empty(), "{facet:?}");
        }
    }

    #[test]
    fn a_symbol_outside_the_dictionary_is_left_out() {
        let mut data = dataset();
        let beyond = u32::try_from(data.stored.dictionary.len()).unwrap_or(u32::MAX);
        if let Some(record) = data.stored.locations.first_mut() {
            record.topography = SymbolId(beyond);
        }
        let symbols = FacetSymbols::collect(&data);
        assert_eq!(
            symbols.get(FacetId::Topography),
            [HILLS, MOUNTAINS, SymbolId(22)]
        );
    }
}
