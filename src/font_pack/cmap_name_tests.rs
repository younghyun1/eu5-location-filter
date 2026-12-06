//! Tests for reading the version string from `name` tables assembled in memory.

use std::error::Error;

use fontcull_write_fonts::dump_table;
use fontcull_write_fonts::tables::name::{Name, NameRecord};
use fontcull_write_fonts::types::NameId;

use super::cmap::font_version;
use super::cmap_tests::{TestResult, font};

fn name_table(records: Vec<NameRecord>) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(dump_table(&Name::new(records))?)
}

fn record(platform: u16, encoding: u16, language: u16, id: u16, text: &str) -> NameRecord {
    NameRecord::new(
        platform,
        encoding,
        language,
        NameId::new(id),
        text.to_owned().into(),
    )
}

/// Byte offset of the string length within a twelve-byte name record.
const LENGTH_FIELD: usize = 8;

/// Byte offset of the string offset within a twelve-byte name record.
const OFFSET_FIELD: usize = 10;

/// Overwrites one field of name record `index` in a compiled `name` table.
fn patch_record(table: &mut [u8], index: usize, field: usize, value: u16) -> TestResult {
    // A six-byte header precedes the records.
    let at = 6 + 12 * index + field;
    table
        .get_mut(at..at + 2)
        .ok_or("no such name record")?
        .copy_from_slice(&value.to_be_bytes());
    Ok(())
}

#[test]
fn the_first_well_formed_unicode_version_string_wins() -> TestResult {
    let table = name_table(vec![
        record(0, 3, 0, 5, "Qz"),
        record(1, 0, 0, 5, "Version 1.000"),
        record(3, 1, 0x409, 1, "Family"),
        record(3, 1, 0x409, 5, "Version 2.000"),
    ])?;
    let data = font(Some(1), None, Some(table.clone()))?;
    assert_eq!(font_version(&data).as_deref(), Some("Qz"));

    // An unpaired high surrogate in place of the Q leaves the first record malformed.
    let mut damaged = table;
    let at = damaged
        .windows(4)
        .position(|window| window == [0, b'Q', 0, b'z'])
        .ok_or("the string is not stored as UTF-16")?;
    damaged
        .get_mut(at..at + 2)
        .ok_or("out of bounds")?
        .copy_from_slice(&[0xD8, 0x00]);
    let data = font(Some(1), None, Some(damaged))?;
    assert_eq!(font_version(&data).as_deref(), Some("Version 2.000"));
    Ok(())
}

/// A record whose string is cut in the middle of a UTF-16 unit, or lies outside the string
/// storage, is skipped rather than decoded in part.
#[test]
fn records_of_odd_length_or_out_of_bounds_are_skipped() -> TestResult {
    let table = name_table(vec![
        record(0, 3, 0, 5, "Qz"),
        record(3, 1, 0x409, 5, "Version 2.000"),
    ])?;
    let mut odd = table.clone();
    patch_record(&mut odd, 0, LENGTH_FIELD, 3)?;
    assert_eq!(
        font_version(&font(Some(1), None, Some(odd))?).as_deref(),
        Some("Version 2.000")
    );
    let mut outside = table;
    patch_record(&mut outside, 0, OFFSET_FIELD, 0xFFF0)?;
    assert_eq!(
        font_version(&font(Some(1), None, Some(outside))?).as_deref(),
        Some("Version 2.000")
    );
    Ok(())
}

/// Symbol fonts and full-repertoire Windows fonts store their names in UTF-16 as well.
#[test]
fn symbol_and_full_repertoire_windows_records_count() -> TestResult {
    for encoding in [0, 10] {
        let table = name_table(vec![record(3, encoding, 0x409, 5, "Version 3.000")])?;
        assert_eq!(
            font_version(&font(Some(1), None, Some(table))?).as_deref(),
            Some("Version 3.000"),
            "Windows encoding {encoding}"
        );
    }
    Ok(())
}

#[test]
fn only_unicode_version_records_count() -> TestResult {
    let table = name_table(vec![
        record(1, 0, 0, 5, "Version 1.000"),
        record(3, 1, 0x409, 1, "Family"),
    ])?;
    assert_eq!(font_version(&font(Some(1), None, Some(table))?), None);
    assert_eq!(font_version(&font(Some(1), None, None)?), None);
    assert_eq!(font_version(b"not a font"), None);
    Ok(())
}
