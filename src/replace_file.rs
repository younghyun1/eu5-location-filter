//! Crash-safe file replacement shared by every writer.
//!
//! The bytes go to a temporary file in the target's directory, are synced, and are checked by
//! the caller before one rename puts them in place. A rename over an existing file is atomic
//! on Linux, macOS and Windows, so the target path always holds either the complete old file
//! or the complete new one, and a failure at any step leaves the old file untouched. No backup
//! copy is made: moving the old file aside first would only open a window in which the target
//! does not exist.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::AppError;

mod stale;

/// Fails when `path` exists and `force` is not set; `what` names the file kind in the message.
pub(crate) fn check_overwrite(path: &Path, what: &str, force: bool) -> Result<(), AppError> {
    if path.exists() && !force {
        return Err(AppError::InvalidData(format!(
            "{what} already exists; pass --force to replace it: {}",
            path.display()
        )));
    }
    Ok(())
}

/// Replaces `path` with `bytes`, creating its directory when needed.
///
/// `verify` receives the synced temporary file and decides whether it may replace the target;
/// it reads the file back, so a truncated or corrupt write is caught before the rename. The
/// temporary file is `<name>.<process ID>.tmp`, so two processes writing the same target do
/// not share it, and it is removed on every failure. A process killed mid-write cannot remove
/// its own, so each write first removes those that writers of the same target left behind once
/// those writers have exited.
pub(crate) fn replace_file(
    path: &Path,
    bytes: &[u8],
    verify: impl FnOnce(&Path) -> Result<(), AppError>,
) -> Result<(), AppError> {
    let parent = path
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if let Err(source) = fs::create_dir_all(parent) {
        return Err(AppError::io("create directory", parent, source));
    }
    if let Some(name) = path.file_name() {
        stale::remove_leftovers(parent, name);
    }
    let temp = temporary_path(path);
    // A file of this name can only be left by an earlier write of a process with the same ID.
    match fs::remove_file(&temp) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => return Err(AppError::io("remove stale temporary file", &temp, source)),
    }
    let installed = write_synced(&temp, bytes)
        .and_then(|()| verify(&temp))
        .and_then(|()| match fs::rename(&temp, path) {
            Ok(()) => Ok(()),
            Err(source) => Err(AppError::io("replace", path, source)),
        });
    if installed.is_err() {
        // Best effort: the failure above is the one worth reporting, and a temporary file
        // that cannot be removed does not affect the target.
        let _ = fs::remove_file(&temp);
    }
    installed
}

/// A check for [`replace_file`] that reads the temporary file back and accepts it only when it
/// holds exactly `expected`. Writers whose output has no decoder of its own, such as the fonts
/// and the font manifest, use it so that a short or corrupt write is caught before the rename
/// as it is for the bundles and packs, which are decoded and validated instead.
#[cfg_attr(
    not(feature = "font-tool"),
    allow(
        dead_code,
        reason = "only the font tool writes files that have no decoder"
    )
)]
pub(crate) fn same_bytes(expected: &[u8]) -> impl FnOnce(&Path) -> Result<(), AppError> + '_ {
    move |temp| {
        // A length that differs settles the check without reading the file.
        let length = match fs::metadata(temp) {
            Ok(metadata) => metadata.len(),
            Err(source) => return Err(AppError::io("inspect temporary file", temp, source)),
        };
        if usize::try_from(length).ok() != Some(expected.len()) {
            return Err(written_copy_differs(temp));
        }
        match fs::read(temp) {
            Ok(written) if written == expected => Ok(()),
            Ok(_) => Err(written_copy_differs(temp)),
            Err(source) => Err(AppError::io("read back temporary file", temp, source)),
        }
    }
}

#[cfg_attr(
    not(feature = "font-tool"),
    allow(
        dead_code,
        reason = "only the font tool writes files that have no decoder"
    )
)]
fn written_copy_differs(temp: &Path) -> AppError {
    AppError::InvalidData(format!(
        "the written copy differs from the bytes that were written: {}",
        temp.display()
    ))
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let mut file = match OpenOptions::new().create_new(true).write(true).open(path) {
        Ok(file) => file,
        Err(source) => return Err(AppError::io("create temporary file", path, source)),
    };
    match file
        .write_all(bytes)
        .and_then(|()| file.flush())
        .and_then(|()| file.sync_all())
    {
        Ok(()) => Ok(()),
        Err(source) => Err(AppError::io("write temporary file", path, source)),
    }
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map_or_else(|| "bundle".into(), |value| value.to_os_string());
    name.push(format!(".{}.tmp", std::process::id()));
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{check_overwrite, replace_file, same_bytes, temporary_path};
    use crate::AppError;

    fn scratch(name: &str) -> Result<PathBuf, AppError> {
        let directory = std::env::temp_dir().join(format!(
            "eu5-location-filter-replace-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory)
            .map_err(|source| AppError::io("create", &directory, source))?;
        Ok(directory)
    }

    fn entries(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_failing_check_leaves_the_old_bytes_and_no_temporary_file() -> Result<(), AppError> {
        let directory = scratch("verify")?;
        let target = directory.join("data.bitcode.zst");
        fs::write(&target, b"usable").map_err(|source| AppError::io("write", &target, source))?;
        let mut seen = None;
        let result = replace_file(&target, b"replacement", |temp| {
            seen = fs::read(temp).ok();
            Err(AppError::InvalidData("rejected".to_owned()))
        });
        assert!(matches!(result, Err(AppError::InvalidData(_))));
        // The check saw the complete new bytes in the temporary file, not in the target.
        assert_eq!(seen.as_deref(), Some(b"replacement".as_slice()));
        assert_eq!(
            fs::read(&target).ok().as_deref(),
            Some(b"usable".as_slice())
        );
        assert_eq!(entries(&directory), ["data.bitcode.zst"]);
        let _ = fs::remove_dir_all(directory);
        Ok(())
    }

    #[test]
    fn replaces_an_existing_file_and_creates_missing_directories() -> Result<(), AppError> {
        let directory = scratch("install")?;
        let target = directory.join("nested").join("data.bitcode.zst");
        replace_file(&target, b"first", |_| Ok(()))?;
        // A leftover temporary file of this process does not block the next write.
        let stale = temporary_path(&target);
        fs::write(&stale, b"stale").map_err(|source| AppError::io("write", &stale, source))?;
        replace_file(&target, b"second", |_| Ok(()))?;
        assert_eq!(
            fs::read(&target).ok().as_deref(),
            Some(b"second".as_slice())
        );
        assert_eq!(entries(&directory.join("nested")), ["data.bitcode.zst"]);
        let _ = fs::remove_dir_all(directory);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_write_removes_what_an_exited_writer_of_the_same_target_left() -> Result<(), AppError> {
        let directory = scratch("leftover")?;
        let target = directory.join("data.bitcode.zst");
        // A process ID that has exited: this test binary, run only for its usage text.
        let program = std::env::current_exe()
            .map_err(|source| AppError::io("locate", "test binary", source))?;
        let mut child = std::process::Command::new(&program)
            .arg("--help")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|source| AppError::io("start", &program, source))?;
        let exited = child.id();
        child
            .wait()
            .map_err(|source| AppError::io("wait for", &program, source))?;
        let left = directory.join(format!("data.bitcode.zst.{exited}.tmp"));
        // Process 1 runs for as long as the system does, so its file stays.
        let running = directory.join("data.bitcode.zst.1.tmp");
        for path in [&left, &running] {
            fs::write(path, b"partial").map_err(|source| AppError::io("write", path, source))?;
        }
        replace_file(&target, b"complete", |_| Ok(()))?;
        assert_eq!(
            entries(&directory),
            ["data.bitcode.zst", "data.bitcode.zst.1.tmp"]
        );
        let _ = fs::remove_dir_all(directory);
        Ok(())
    }

    #[test]
    fn a_byte_check_accepts_only_the_bytes_that_were_written() -> Result<(), AppError> {
        let directory = scratch("same")?;
        let target = directory.join("font.ttf");
        fs::write(&target, b"old font").map_err(|source| AppError::io("write", &target, source))?;
        // The same length with other content, and a shorter copy, are both refused.
        let written = directory.join("written.tmp");
        fs::write(&written, b"new font")
            .map_err(|source| AppError::io("write", &written, source))?;
        assert!(same_bytes(b"new font")(&written).is_ok());
        assert!(matches!(
            same_bytes(b"new fonx")(&written),
            Err(AppError::InvalidData(_))
        ));
        assert!(matches!(
            same_bytes(b"new font and more")(&written),
            Err(AppError::InvalidData(_))
        ));
        fs::remove_file(&written).map_err(|source| AppError::io("remove", &written, source))?;

        // Through the writer: a check against other bytes keeps the old file, the right bytes
        // replace it.
        let result = replace_file(&target, b"new font", same_bytes(b"new fonx"));
        assert!(matches!(result, Err(AppError::InvalidData(_))));
        assert_eq!(
            fs::read(&target).ok().as_deref(),
            Some(b"old font".as_slice())
        );
        assert_eq!(entries(&directory), ["font.ttf"]);
        replace_file(&target, b"new font", same_bytes(b"new font"))?;
        assert_eq!(
            fs::read(&target).ok().as_deref(),
            Some(b"new font".as_slice())
        );
        let _ = fs::remove_dir_all(directory);
        Ok(())
    }

    #[test]
    fn overwriting_needs_force() -> Result<(), AppError> {
        let directory = scratch("force")?;
        let target = directory.join("data.bitcode.zst");
        assert!(check_overwrite(&target, "data file", false).is_ok());
        fs::write(&target, b"x").map_err(|source| AppError::io("write", &target, source))?;
        assert!(check_overwrite(&target, "data file", false).is_err());
        assert!(check_overwrite(&target, "data file", true).is_ok());
        let _ = fs::remove_dir_all(directory);
        Ok(())
    }
}
