//! Removal of the temporary files that an interrupted write left beside its target.
//!
//! A writer killed between creating `<name>.<process ID>.tmp` and renaming it leaves that file
//! behind, and nothing else would ever remove it. The next write of the same target removes
//! such files once the process that made them has exited. The sweep is bounded on purpose: it
//! looks only in the target's own directory, only at regular files named exactly after that
//! target with a decimal process ID and `.tmp`, and at no more than `MAX_ENTRIES` directory
//! entries, so a data file kept in a busy directory such as a home directory costs a bounded
//! scan and nothing this program did not create is touched.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Directory entries examined per write; leftovers beyond them wait for a later write.
const MAX_ENTRIES: usize = 4096;

/// Age after which a leftover counts as abandoned where process IDs cannot be checked. A write
/// holds its temporary file for seconds, so a file a day old has no live writer.
const ABANDONED_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// Removes the leftovers of the target named `name` in `directory` whose writer has exited. A
/// leftover that cannot be read or removed is skipped: the write that called this does not
/// depend on it, and a later write tries again.
pub(super) fn remove_leftovers(directory: &Path, name: &OsStr) {
    // How many were removed matters only to the tests of the sweep.
    let _removed = remove_matching(directory, name, left_by_exited_process);
}

/// The sweep, with the decision whether a writer has exited supplied by the caller; returns
/// how many leftovers were removed.
fn remove_matching(
    directory: &Path,
    name: &OsStr,
    exited: impl Fn(u32, &fs::Metadata) -> bool,
) -> usize {
    // The writer never produces a temporary name from a name that is not UTF-8, so such a
    // target has no leftovers to match.
    let Some(name) = name.to_str() else {
        return 0;
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return 0;
    };
    let own = std::process::id();
    let mut removed = 0;
    for entry in entries.take(MAX_ENTRIES).flatten() {
        let file_name = entry.file_name();
        let Some(pid) = file_name
            .to_str()
            .and_then(|value| leftover_pid(value, name))
        else {
            continue;
        };
        // This process's own file is the caller's to replace, and a live writer's is in use.
        if pid == own {
            continue;
        }
        // Entry metadata does not follow symbolic links, so a link or a directory with a
        // matching name is left alone.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_file() && exited(pid, &metadata) && fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// The process ID in `candidate` when it is exactly `<name>.<ID>.tmp` with the ID written as
/// `std::process::id` formats it: decimal digits without a sign or a leading zero.
fn leftover_pid(candidate: &str, name: &str) -> Option<u32> {
    let digits = candidate
        .strip_prefix(name)?
        .strip_prefix('.')?
        .strip_suffix(".tmp")?;
    let canonical = digits.bytes().all(|byte| byte.is_ascii_digit())
        && (digits.len() == 1 || !digits.starts_with('0'));
    if canonical { digits.parse().ok() } else { None }
}

/// Whether the writer `pid` of a leftover has exited. Linux answers through procfs; elsewhere
/// no standard call names a live process, so a leftover older than `ABANDONED_AFTER` counts
/// as abandoned and a younger one is kept.
fn left_by_exited_process(pid: u32, metadata: &fs::Metadata) -> bool {
    match process_exists(pid) {
        Some(alive) => !alive,
        None => abandoned(metadata.modified().ok(), SystemTime::now()),
    }
}

/// Whether a file last modified at `modified` is older than `ABANDONED_AFTER` at `now`. An
/// unknown or future time is not old.
fn abandoned(modified: Option<SystemTime>, now: SystemTime) -> bool {
    modified
        .and_then(|modified| now.duration_since(modified).ok())
        .is_some_and(|age| age > ABANDONED_AFTER)
}

/// Whether process `pid` exists, or `None` when procfs is not mounted.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn process_exists(pid: u32) -> Option<bool> {
    let root = Path::new("/proc");
    if !root.join("self").exists() {
        return None;
    }
    Some(root.join(pid.to_string()).exists())
}

/// No standard call can tell whether another process exists on this system.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
const fn process_exists(_pid: u32) -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use super::{ABANDONED_AFTER, abandoned, leftover_pid, remove_matching};
    use crate::AppError;

    fn scratch(name: &str) -> Result<PathBuf, AppError> {
        let directory = std::env::temp_dir().join(format!(
            "eu5-location-filter-stale-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory)
            .map_err(|source| AppError::io("create", &directory, source))?;
        Ok(directory)
    }

    fn touch(path: &Path) -> Result<(), AppError> {
        fs::write(path, b"partial").map_err(|source| AppError::io("write", path, source))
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
    fn only_the_exact_temporary_name_of_the_target_matches() {
        let name = "data.bitcode.zst";
        assert_eq!(leftover_pid("data.bitcode.zst.4242.tmp", name), Some(4242));
        assert_eq!(leftover_pid("data.bitcode.zst.0.tmp", name), Some(0));
        for candidate in [
            "data.bitcode.zst",
            "data.bitcode.zst.tmp",
            "data.bitcode.zst..tmp",
            "data.bitcode.zst.42a.tmp",
            "data.bitcode.zst.042.tmp",
            "data.bitcode.zst.+42.tmp",
            "data.bitcode.zst.-42.tmp",
            "data.bitcode.zst.42.tmp.bak",
            "data.bitcode.zst.42.TMP",
            "data.bitcode.zst.99999999999.tmp",
            "data.bitcode.zst42.tmp",
            "other.bitcode.zst.42.tmp",
            "xdata.bitcode.zst.42.tmp",
        ] {
            assert_eq!(leftover_pid(candidate, name), None, "{candidate}");
        }
    }

    #[test]
    fn the_sweep_removes_only_exited_leftovers_of_its_own_target() -> Result<(), AppError> {
        let directory = scratch("sweep")?;
        let name = "data.bitcode.zst";
        let mut kept = vec![
            name.to_owned(),
            // Its writer is still running.
            format!("{name}.222.tmp"),
            // This process's own file, which the write itself replaces.
            format!("{name}.{}.tmp", std::process::id()),
            format!("{name}.111.tmp.bak"),
            "other.bitcode.zst.111.tmp".to_owned(),
            "notes.111.tmp".to_owned(),
        ];
        for file in &kept {
            touch(&directory.join(file))?;
        }
        for file in [format!("{name}.111.tmp"), format!("{name}.333.tmp")] {
            touch(&directory.join(file))?;
        }
        // A directory with a leftover's name, and a leftover in a subdirectory, are not
        // leftovers of this target.
        let folder = format!("{name}.444.tmp");
        let nested = directory.join("nested");
        for created in [directory.join(&folder), nested.clone()] {
            fs::create_dir(&created).map_err(|source| AppError::io("create", &created, source))?;
        }
        touch(&nested.join(format!("{name}.111.tmp")))?;

        let exited = |pid: u32, _: &fs::Metadata| pid != 222;
        assert_eq!(remove_matching(&directory, OsStr::new(name), exited), 2);
        kept.extend([folder, "nested".to_owned()]);
        kept.sort();
        assert_eq!(entries(&directory), kept);
        assert_eq!(entries(&nested), [format!("{name}.111.tmp")]);
        let _ = fs::remove_dir_all(directory);
        Ok(())
    }

    #[test]
    fn age_stands_for_an_exited_writer_only_past_a_day() {
        let now = SystemTime::now();
        let older = ABANDONED_AFTER + Duration::from_secs(60);
        assert!(abandoned(now.checked_sub(older), now));
        assert!(!abandoned(now.checked_sub(Duration::from_secs(3_600)), now));
        assert!(!abandoned(now.checked_add(Duration::from_secs(3_600)), now));
        assert!(!abandoned(None, now));
    }
}
