//! Typed import progress shared by the command line and the desktop loader.

/// One step of an import, in the order an import runs them.
///
/// The variant order is the lifecycle: [`Self::ordinal`] never decreases during one import and
/// `Complete` is reported last, after everything requested has been written. An import that
/// writes no language packs skips `LanguagePack` and nothing else.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportStage {
    /// Parsing `map_data/location_templates.txt`.
    LocationTemplates,
    /// Parsing `map_data/definitions.txt`.
    Hierarchy,
    /// Parsing `map_data/named_locations/00_default.txt`.
    MapColors,
    /// Parsing `map_data/ports.csv`.
    Ports,
    /// Parsing the river width defines.
    RiverSettings,
    /// Reading `default.map` and the topography, vegetation, climate and modifier definitions.
    StaticMapFactors,
    /// Reading English localization for names and labels.
    Localization,
    /// Scanning `locations.png` and `rivers.png`.
    MapAndRivers,
    /// Computing static population capacity and resolving ports.
    PopulationCapacity,
    /// Compressing, verifying and replacing the location bundle.
    WritingDataset,
    /// Building and validating the filter index for the bundle as it reads back.
    BuildingIndex,
    /// Compressing, verifying and replacing the index bundle.
    WritingIndex,
    /// Building, validating and writing the non-English language packs.
    LanguagePack {
        /// Packs already written.
        done: u32,
        /// Packs this import writes.
        total: u32,
    },
    /// Everything requested has been written.
    Complete,
}

impl ImportStage {
    /// Number of stages, for a "step n of m" display.
    pub const COUNT: u32 = 14;

    /// Position in the import lifecycle, from zero to `COUNT - 1`.
    #[must_use]
    pub const fn ordinal(self) -> u32 {
        match self {
            Self::LocationTemplates => 0,
            Self::Hierarchy => 1,
            Self::MapColors => 2,
            Self::Ports => 3,
            Self::RiverSettings => 4,
            Self::StaticMapFactors => 5,
            Self::Localization => 6,
            Self::MapAndRivers => 7,
            Self::PopulationCapacity => 8,
            Self::WritingDataset => 9,
            Self::BuildingIndex => 10,
            Self::WritingIndex => 11,
            Self::LanguagePack { .. } => 12,
            Self::Complete => 13,
        }
    }

    /// Share of the import that is finished when this stage is reported, in `0.0..=1.0`.
    ///
    /// It follows from the stage's position, so no caller passes a step number that could
    /// disagree with the stage. Packs advance their own stage by the share already written.
    #[must_use]
    pub fn fraction(self) -> f32 {
        let within = match self {
            Self::LanguagePack { done, total } if total > 0 => {
                (done as f32 / total as f32).min(1.0)
            }
            _ => 0.0,
        };
        (self.ordinal() as f32 + within) / (Self::COUNT - 1) as f32
    }

    /// English text the command line prints for this stage.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::LocationTemplates => "Reading location templates",
            Self::Hierarchy => "Reading hierarchy",
            Self::MapColors => "Reading map colors",
            Self::Ports => "Reading ports",
            Self::RiverSettings => "Reading river settings",
            Self::StaticMapFactors => "Reading static map factors",
            Self::Localization => "Reading English localization",
            Self::MapAndRivers => "Scanning map and rivers",
            Self::PopulationCapacity => "Calculating static population capacity",
            Self::WritingDataset => "Writing location bundle",
            Self::BuildingIndex => "Building filter index",
            Self::WritingIndex => "Writing filter index",
            Self::LanguagePack { .. } => "Building language packs",
            Self::Complete => "Import complete",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::ImportStage;

    const STAGES: [ImportStage; 14] = [
        ImportStage::LocationTemplates,
        ImportStage::Hierarchy,
        ImportStage::MapColors,
        ImportStage::Ports,
        ImportStage::RiverSettings,
        ImportStage::StaticMapFactors,
        ImportStage::Localization,
        ImportStage::MapAndRivers,
        ImportStage::PopulationCapacity,
        ImportStage::WritingDataset,
        ImportStage::BuildingIndex,
        ImportStage::WritingIndex,
        ImportStage::LanguagePack { done: 0, total: 4 },
        ImportStage::Complete,
    ];

    #[test]
    fn every_stage_has_a_distinct_label() {
        let labels: HashSet<&str> = STAGES.iter().map(|stage| stage.label()).collect();
        assert_eq!(labels.len(), STAGES.len());
        assert!(labels.iter().all(|label| !label.is_empty()));
    }

    #[test]
    fn ordinals_count_the_stages_in_order() {
        let ordinals: Vec<u32> = STAGES.iter().map(|stage| stage.ordinal()).collect();
        let expected: Vec<u32> = (0..ImportStage::COUNT).collect();
        assert_eq!(ordinals, expected);
    }

    #[test]
    fn fraction_rises_from_zero_to_one_and_packs_fill_their_stage() {
        assert!(ImportStage::LocationTemplates.fraction().abs() < f32::EPSILON);
        assert!((ImportStage::Complete.fraction() - 1.0).abs() < f32::EPSILON);
        let fractions: Vec<f32> = STAGES.iter().map(|stage| stage.fraction()).collect();
        assert!(
            fractions
                .windows(2)
                .all(|pair| matches!(pair, [left, right] if left < right))
        );
        let pack = |done, total| ImportStage::LanguagePack { done, total }.fraction();
        assert!(pack(0, 4) < pack(1, 4) && pack(1, 4) < pack(4, 4));
        assert!(pack(4, 4) <= ImportStage::Complete.fraction());
        // An unknown or overshot count never leaves the stage's own share of the bar.
        assert!((pack(0, 0) - pack(0, 4)).abs() < f32::EPSILON);
        assert!((pack(9, 4) - pack(4, 4)).abs() < f32::EPSILON);
    }
}
