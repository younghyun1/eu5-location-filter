use std::fs;
use std::path::PathBuf;

use super::{GameInstallation, atom_at, explicit_build_id, object_at};
use crate::AppError;
use crate::lang_pack::GameLanguage;
use crate::model::EU5_APP_ID;
use crate::parser::{VdfEntry, VdfValue};

#[test]
fn finds_values_case_insensitively() {
    let entries = vec![VdfEntry {
        key: "Root".to_owned(),
        value: VdfValue::Object(vec![VdfEntry {
            key: "BuildID".to_owned(),
            value: VdfValue::Atom("42".to_owned()),
        }]),
    }];
    let root = object_at(&entries, "root");
    assert!(root.is_some());
    assert_eq!(root.and_then(|value| atom_at(value, "buildid")), Some("42"));
}

#[test]
fn localization_roots_follow_the_language_directory() -> Result<(), AppError> {
    let root =
        std::env::temp_dir().join(format!("eu5-location-filter-roots-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let scoped = |scope: &str, language: GameLanguage| -> PathBuf {
        root.join("game")
            .join(scope)
            .join("localization")
            .join(language.directory())
    };
    for path in [
        scoped("main_menu", GameLanguage::English),
        scoped("loading_screen", GameLanguage::English),
        scoped("main_menu", GameLanguage::SimplifiedChinese),
        root.join("game/loading_screen/localization/jomini"),
    ] {
        fs::create_dir_all(&path).map_err(|source| AppError::io("create", &path, source))?;
    }
    let installation = GameInstallation {
        root: root.clone(),
        build_id: 0,
    };
    assert_eq!(
        installation.localization_roots(GameLanguage::English),
        vec![
            scoped("loading_screen", GameLanguage::English),
            scoped("main_menu", GameLanguage::English),
        ]
    );
    assert_eq!(
        installation.localization_roots(GameLanguage::SimplifiedChinese),
        vec![scoped("main_menu", GameLanguage::SimplifiedChinese)]
    );
    assert!(
        installation
            .localization_roots(GameLanguage::Korean)
            .is_empty()
    );
    let _ = fs::remove_dir_all(root);
    Ok(())
}

#[test]
fn only_a_missing_manifest_means_build_zero() -> Result<(), AppError> {
    let root = std::env::temp_dir().join(format!(
        "eu5-location-filter-manifest-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let library = root.join("steamapps");
    let game = library.join("common").join("Europa Universalis V");
    fs::create_dir_all(&game).map_err(|source| AppError::io("create", &game, source))?;
    // No manifest beside the library, and a directory that is not inside a library at all.
    assert_eq!(explicit_build_id(&game).ok(), Some(0));
    assert_eq!(explicit_build_id(&root).ok(), Some(0));
    let manifest = library.join(format!("appmanifest_{EU5_APP_ID}.acf"));
    let write = |text: &str| {
        fs::write(&manifest, text).map_err(|source| AppError::io("write", &manifest, source))
    };
    write("\"AppState\" { \"installdir\" \"Europa Universalis V\" \"buildid\" \"26547371\" }")?;
    assert_eq!(explicit_build_id(&game).ok(), Some(26_547_371));
    // A manifest that is present but unusable must not turn into build zero.
    write("\"AppState\" { \"installdir\" \"Europa Universalis V\" }")?;
    assert!(matches!(
        explicit_build_id(&game),
        Err(AppError::Installation(_))
    ));
    write("\"AppState\" {")?;
    assert!(matches!(
        explicit_build_id(&game),
        Err(AppError::Parse { .. })
    ));
    let _ = fs::remove_dir_all(root);
    Ok(())
}
