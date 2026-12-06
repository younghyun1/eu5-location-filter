//! Loading stage text for the desktop loader. The browser has no staged progress: its decode
//! is one synchronous step.

use crate::app::i18n::Text;
use crate::import::ImportStage;

/// Catalog key for an importer stage. The match is exhaustive, so a new `ImportStage` cannot
/// reach the interface without a catalog entry. The two bundle writes and the index build
/// share the text of a load from external files, which is what they produce. `LanguagePack`
/// shows the language-name text because the catalog has no separate key for it and the
/// desktop rebuild writes no packs.
#[must_use]
pub(crate) fn import_stage_text(stage: ImportStage) -> Text {
    match stage {
        ImportStage::LocationTemplates => Text::ImportTemplates,
        ImportStage::Hierarchy => Text::ImportHierarchy,
        ImportStage::MapColors => Text::ImportColors,
        ImportStage::Ports => Text::ImportPorts,
        ImportStage::RiverSettings => Text::ImportRiverSettings,
        ImportStage::StaticMapFactors => Text::ImportMapFactors,
        ImportStage::Localization => Text::ImportLocalization,
        ImportStage::MapAndRivers => Text::ImportRivers,
        ImportStage::PopulationCapacity => Text::ImportCapacity,
        ImportStage::WritingDataset | ImportStage::BuildingIndex | ImportStage::WritingIndex => {
            Text::LoadExternal
        }
        ImportStage::LanguagePack { .. } => Text::LoadNames,
        ImportStage::Complete => Text::ImportComplete,
    }
}

#[cfg(test)]
mod tests {
    use super::import_stage_text;
    use crate::app::i18n::Text;
    use crate::import::ImportStage;

    #[test]
    fn stages_map_to_their_catalog_keys() {
        assert_eq!(
            import_stage_text(ImportStage::Hierarchy),
            Text::ImportHierarchy
        );
        assert_eq!(
            import_stage_text(ImportStage::MapAndRivers),
            Text::ImportRivers
        );
        assert_eq!(
            import_stage_text(ImportStage::Complete),
            Text::ImportComplete
        );
        assert_eq!(
            import_stage_text(ImportStage::LanguagePack { done: 0, total: 1 }),
            Text::LoadNames
        );
        for stage in [
            ImportStage::WritingDataset,
            ImportStage::BuildingIndex,
            ImportStage::WritingIndex,
        ] {
            assert_eq!(import_stage_text(stage), Text::LoadExternal);
        }
    }
}
