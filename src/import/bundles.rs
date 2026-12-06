//! The whole import: game files to the location bundle, its index and the language packs.
//!
//! The command line and the desktop rebuild both run this one sequence, so they report the
//! same stages in the same order and cannot disagree about when an import is complete.

use std::path::{Path, PathBuf};

use super::game::import_game;
use super::packs::write_language_packs;
use super::progress::ImportStage;
use crate::filter::{FilterEngine, StoredFilterIndex};
use crate::lang_pack::GameLanguage;
use crate::model::{Dataset, StoredDataset};
use crate::steam::GameInstallation;
use crate::{AppError, index_storage, storage};

/// Language packs an import writes.
#[derive(Clone, Copy, Debug)]
pub struct PackTargets<'a> {
    /// Directory that receives the pack files.
    pub lang_dir: &'a Path,
    /// Languages to build; empty means every packed language.
    pub languages: &'a [GameLanguage],
}

/// Files an import writes.
#[derive(Clone, Copy, Debug)]
pub struct ImportTargets<'a> {
    /// Location bundle.
    pub data_file: &'a Path,
    /// Index bundle.
    pub index_file: &'a Path,
    /// Language packs, or `None` to write the two bundles only.
    pub packs: Option<PackTargets<'a>>,
    /// Replace files that already exist.
    pub force: bool,
}

/// What an import wrote.
#[derive(Debug)]
pub struct ImportedBundles {
    /// The location bundle as it reads back from disk.
    pub dataset: Dataset,
    /// The index built for `dataset` and written beside it.
    pub index: StoredFilterIndex,
    /// Written pack files in schema order.
    pub packs: Vec<PathBuf>,
}

/// Imports the installation and writes every requested file, reporting each stage once it
/// starts and `ImportStage::Complete` after the last file is in place.
pub fn import_bundles(
    installation: &GameInstallation,
    targets: &ImportTargets<'_>,
    mut progress: impl FnMut(ImportStage),
) -> Result<ImportedBundles, AppError> {
    let stored = import_game(installation, &mut progress)?;
    write_imported(installation, &stored, targets, &mut progress)
}

/// Everything after the in-memory import.
///
/// The dataset is written first and read back, because the index and the packs pair with the
/// bundle exactly as it decodes from disk. An interruption between the two bundle writes
/// leaves a dataset beside the previous index; the index's dictionary digest makes loading
/// reject that pair instead of returning results for other text.
fn write_imported(
    installation: &GameInstallation,
    stored: &StoredDataset,
    targets: &ImportTargets<'_>,
    progress: &mut impl FnMut(ImportStage),
) -> Result<ImportedBundles, AppError> {
    progress(ImportStage::WritingDataset);
    storage::write_dataset(targets.data_file, stored, targets.force)?;
    let dataset = storage::load_dataset(targets.data_file)?;
    progress(ImportStage::BuildingIndex);
    let index = FilterEngine::build_stored_index(&dataset);
    index.validate(&dataset)?;
    progress(ImportStage::WritingIndex);
    index_storage::write_index(targets.index_file, &index, targets.force)?;
    let packs = match targets.packs {
        Some(packs) => write_language_packs(
            installation,
            &dataset,
            packs.languages,
            packs.lang_dir,
            targets.force,
            &mut *progress,
        )?,
        None => Vec::new(),
    };
    progress(ImportStage::Complete);
    Ok(ImportedBundles {
        dataset,
        index,
        packs,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{ImportTargets, PackTargets, write_imported};
    use crate::AppError;
    use crate::filter::test_fixture::fixture;
    use crate::import::ImportStage;
    use crate::lang_pack::GameLanguage;
    use crate::steam::GameInstallation;

    /// An installation that holds nothing but Korean names for the two fixture locations.
    fn korean_installation(root: &Path) -> Result<GameInstallation, AppError> {
        let directory = root.join("game/main_menu/localization/korean");
        fs::create_dir_all(&directory)
            .map_err(|source| AppError::io("create", &directory, source))?;
        let file = directory.join("location_names_l_korean.yml");
        fs::write(
            &file,
            "\u{feff}l_korean:\n eire: \"에이레\"\n waste: \"황무지\"\n",
        )
        .map_err(|source| AppError::io("write", &file, source))?;
        Ok(GameInstallation {
            root: root.to_path_buf(),
            build_id: 1,
        })
    }

    fn run(root: &Path, with_packs: bool) -> Result<(Vec<ImportStage>, usize), AppError> {
        let _ = fs::remove_dir_all(root);
        let installation = korean_installation(root)?;
        let lang_dir = root.join("out/lang");
        let targets = ImportTargets {
            data_file: &root.join("out/locations.bitcode.zst"),
            index_file: &root.join("out/indexes.bitcode.zst"),
            packs: with_packs.then_some(PackTargets {
                lang_dir: &lang_dir,
                languages: &[GameLanguage::Korean],
            }),
            force: false,
        };
        let mut stages = Vec::new();
        let written = write_imported(&installation, &fixture().stored, &targets, &mut |stage| {
            stages.push(stage);
        });
        let outcome = written.map(|imported| (stages, imported.packs.len()));
        let _ = fs::remove_dir_all(root);
        outcome
    }

    #[test]
    fn stages_never_go_back_and_complete_is_last() -> Result<(), AppError> {
        let root = std::env::temp_dir().join(format!(
            "eu5-location-filter-import-stages-{}",
            std::process::id()
        ));
        let (stages, packs) = run(&root, true)?;
        assert_eq!(packs, 1);
        assert_eq!(
            stages,
            [
                ImportStage::WritingDataset,
                ImportStage::BuildingIndex,
                ImportStage::WritingIndex,
                ImportStage::LanguagePack { done: 0, total: 1 },
                ImportStage::LanguagePack { done: 1, total: 1 },
                ImportStage::Complete,
            ]
        );
        let ordered = stages.windows(2).all(|pair| {
            matches!(pair, [left, right]
                if left.ordinal() <= right.ordinal() && left.fraction() <= right.fraction())
        });
        assert!(ordered);
        Ok(())
    }

    #[test]
    fn an_import_without_packs_skips_only_the_pack_stage() -> Result<(), AppError> {
        let root = std::env::temp_dir().join(format!(
            "eu5-location-filter-import-bundles-{}",
            std::process::id()
        ));
        let (stages, packs) = run(&root, false)?;
        assert_eq!(packs, 0);
        assert_eq!(
            stages,
            [
                ImportStage::WritingDataset,
                ImportStage::BuildingIndex,
                ImportStage::WritingIndex,
                ImportStage::Complete,
            ]
        );
        Ok(())
    }
}
