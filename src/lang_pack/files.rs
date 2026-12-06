//! Desktop pack files: bounded reads and crash-safe replacement.

use std::fs;
use std::path::Path;

use super::{
    MAX_PACK_COMPRESSED_SIZE, PACK_FORMAT_VERSION, StoredLanguagePack, decode_pack, encode_pack,
    legacy, parse_pack_file_name,
};
use crate::AppError;
use crate::parser::read_limited;
use crate::replace_file::{check_overwrite, replace_file};

/// Reads a pack file after enforcing `MAX_PACK_COMPRESSED_SIZE` on its metadata.
pub fn load_pack(path: &Path) -> Result<StoredLanguagePack, AppError> {
    let bytes = read_limited(path, MAX_PACK_COMPRESSED_SIZE)?;
    decode_pack(&bytes)
}

/// Reads a pack whose section is about to be rebuilt: the current schema, or the previous one
/// with its section left empty.
///
/// Only `reindex` calls this. It lets a schema step upgrade existing packs from their own
/// strings, names and labels, without the game installation.
pub fn load_pack_for_rebuild(path: &Path) -> Result<StoredLanguagePack, AppError> {
    let bytes = read_limited(path, MAX_PACK_COMPRESSED_SIZE)?;
    let current = decode_pack(&bytes);
    if matches!(&current, Ok(pack) if pack.format_version == PACK_FORMAT_VERSION) {
        return current;
    }
    match legacy::decode_previous_schema(&bytes) {
        Ok(pack) => Ok(pack),
        // Neither layout fits. The current schema's error says what a usable pack needs; when
        // the bytes happened to decode under it, the previous schema's error is all there is.
        Err(previous) => match current {
            Err(error) => Err(error),
            Ok(_) => Err(previous),
        },
    }
}

/// Writes through a verified temporary file, then removes same-language packs of other builds
/// so the build script finds exactly one file per language.
pub fn write_pack(path: &Path, pack: &StoredLanguagePack, force: bool) -> Result<(), AppError> {
    check_overwrite(path, "language pack", force)?;
    let bytes = encode_pack(pack)?;
    // Read back what reached the disk, so a truncated or corrupt write never replaces a pack.
    replace_file(path, &bytes, |temp| match load_pack(temp) {
        Ok(decoded) if decoded == *pack => Ok(()),
        Ok(_) => Err(AppError::InvalidData(
            "written language pack does not round-trip".to_owned(),
        )),
        Err(error) => Err(error),
    })?;
    let parent = path
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    remove_other_builds(parent, pack)
}

/// Removes packs of this language whose build differs.
///
/// Only names that parse as a pack file are considered, which leaves other languages and the
/// temporary file of a concurrent write alone.
fn remove_other_builds(directory: &Path, pack: &StoredLanguagePack) -> Result<(), AppError> {
    let entries = fs::read_dir(directory)
        .map_err(|source| AppError::io("list language packs", directory, source))?;
    for entry in entries {
        let entry =
            entry.map_err(|source| AppError::io("list language packs", directory, source))?;
        let name = entry.file_name();
        let stale = name
            .to_str()
            .and_then(parse_pack_file_name)
            .is_some_and(|(language, build)| language == pack.language && build != pack.build_id);
        if stale {
            remove_if_exists(&entry.path())?;
        }
    }
    Ok(())
}

fn remove_if_exists(path: &Path) -> Result<(), AppError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(AppError::io("remove stale language pack", path, source)),
    }
}
