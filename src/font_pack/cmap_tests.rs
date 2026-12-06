//! Tests for the font reader on fonts assembled in memory.

use std::collections::BTreeSet;
use std::error::Error;

use fontcull_read_fonts::tables::cmap as read_cmap;
use fontcull_read_fonts::{FontData, FontRead};
use fontcull_write_fonts::tables::cmap::{
    Cmap, Cmap0, Cmap2, Cmap12, Cmap13, CmapSubtable, ConstantMapGroup, EncodingRecord, PlatformId,
    SequentialMapGroup,
};
use fontcull_write_fonts::tables::maxp::Maxp;
use fontcull_write_fonts::tables::name::{Name, NameRecord};
use fontcull_write_fonts::types::{GlyphId, NameId, Tag};
use fontcull_write_fonts::{FontBuilder, dump_table};

use super::cmap::{font_codepoints, font_version};
use crate::AppError;

type TestResult = Result<(), Box<dyn Error>>;

/// Assembles a font from a `maxp` table for `glyphs` glyphs and raw `cmap` and `name` tables;
/// `None` leaves a table out.
fn font(
    glyphs: Option<u16>,
    cmap: Option<Vec<u8>>,
    name: Option<Vec<u8>>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut builder = FontBuilder::new();
    if let Some(glyphs) = glyphs {
        builder.add_table(&Maxp::new(glyphs))?;
    }
    if let Some(cmap) = cmap {
        builder.add_raw(Tag::new(b"cmap"), cmap);
    }
    if let Some(name) = name {
        builder.add_raw(Tag::new(b"name"), name);
    }
    Ok(builder.build())
}

fn cmap(records: Vec<EncodingRecord>) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(dump_table(&Cmap::new(records))?)
}

/// A format 0 subtable that maps the single character code `code` to `glyph`.
fn byte_table(code: usize, glyph: u8) -> CmapSubtable {
    let glyphs = (0..256)
        .map(|index| if index == code { glyph } else { 0 })
        .collect();
    CmapSubtable::Format0(Cmap0::new(0, glyphs))
}

/// Gives subtable `index` of a compiled `cmap` an undefined format number.
fn break_subtable(table: &mut [u8], index: usize) -> TestResult {
    // A four-byte header precedes the eight-byte encoding records, which end in the offset.
    let at = 4 + 8 * index + 4;
    let offset = table.get(at..at + 4).ok_or("no such encoding record")?;
    let offset = usize::try_from(u32::from_be_bytes(offset.try_into()?))?;
    let format = table
        .get_mut(offset..offset + 2)
        .ok_or("subtable out of bounds")?;
    format.copy_from_slice(&99_u16.to_be_bytes());
    Ok(())
}

fn parse_message(result: Result<BTreeSet<u32>, AppError>) -> Option<String> {
    match result {
        Err(AppError::Parse { message, .. }) => Some(message),
        _ => None,
    }
}

#[test]
fn garbage_is_rejected_with_the_label() {
    assert!(matches!(
        font_codepoints(b"not a font", "bad.ttf"),
        Err(AppError::Parse { source_name, .. }) if source_name == "bad.ttf"
    ));
    assert!(font_codepoints(&[], "empty.ttf").is_err());
}

#[test]
fn unicode_subtables_are_merged_and_only_real_glyphs_count() -> TestResult {
    let records = vec![
        EncodingRecord::new(PlatformId::Unicode, 3, byte_table(0x61, 3)),
        EncodingRecord::new(
            PlatformId::Unicode,
            4,
            CmapSubtable::Format12(Cmap12::new(
                0,
                vec![
                    SequentialMapGroup::new(0x41, 0x43, 1),
                    // U+0052 would land on glyph 6, past the last of six glyphs.
                    SequentialMapGroup::new(0x50, 0x52, 4),
                    // U+1F600 lands on glyph 0, the missing-glyph box.
                    SequentialMapGroup::new(0x1F600, 0x1F601, 0),
                ],
            )),
        ),
        EncodingRecord::new(
            PlatformId::Unicode,
            6,
            CmapSubtable::Format13(Cmap13::new(
                28,
                0,
                1,
                vec![ConstantMapGroup::new(0x2000, 0x2002, 2)],
            )),
        ),
        // Legacy encodings, and the full-repertoire Windows encoding in a 16-bit format, are not
        // Unicode coverage.
        EncodingRecord::new(PlatformId::Macintosh, 0, byte_table(0x62, 2)),
        EncodingRecord::new(PlatformId::Windows, 0, byte_table(0x63, 2)),
        EncodingRecord::new(PlatformId::Windows, 10, byte_table(0x64, 2)),
    ];
    let data = font(Some(6), Some(cmap(records)?), None)?;
    assert_eq!(
        font_codepoints(&data, "merged.ttf")?,
        BTreeSet::from([
            0x41, 0x42, 0x43, 0x50, 0x51, 0x61, 0x2000, 0x2001, 0x2002, 0x1F601
        ])
    );
    Ok(())
}

#[test]
fn reads_the_subtables_a_font_compiler_writes() -> TestResult {
    let mappings = [('A', 1), ('\u{E9}', 2), ('\u{1F600}', 3)]
        .map(|(character, glyph)| (character, GlyphId::new(glyph)));
    let table = dump_table(&Cmap::from_mappings(mappings)?)?;
    let data = font(Some(4), Some(table), None)?;
    assert_eq!(
        font_codepoints(&data, "compiled.ttf")?,
        BTreeSet::from([0x41, 0xE9, 0x1F600])
    );
    Ok(())
}

/// A format 4 segment can reach its glyphs through a glyph array, and in a font of more than
/// 32,767 glyphs, such as a large CJK face, those ids are as valid as any other.
#[test]
fn format_4_glyph_arrays_reach_glyphs_above_32767() -> TestResult {
    let mappings = [('A', 40_000), ('B', 40_005), ('C', 40_002)]
        .map(|(character, glyph)| (character, GlyphId::new(glyph)));
    let table = dump_table(&Cmap::from_mappings(mappings)?)?;
    // Unordered glyphs for consecutive characters are cheapest as one segment with a glyph
    // array; the assertion keeps the test on that path.
    let uses_array = match read_cmap::Cmap::read(FontData::new(&table))?.subtable(0)? {
        read_cmap::CmapSubtable::Format4(subtable) => subtable
            .id_range_offsets()
            .iter()
            .any(|offset| offset.get() != 0),
        _ => false,
    };
    assert!(uses_array);
    let data = font(Some(40_010), Some(table), None)?;
    assert_eq!(
        font_codepoints(&data, "large.ttf")?,
        BTreeSet::from([0x41, 0x42, 0x43])
    );
    Ok(())
}

#[test]
fn missing_tables_are_named() -> TestResult {
    let no_cmap = font(Some(2), None, None)?;
    assert_eq!(
        parse_message(font_codepoints(&no_cmap, "a.ttf")).as_deref(),
        Some("font has no cmap table")
    );
    let table = cmap(vec![EncodingRecord::new(
        PlatformId::Unicode,
        3,
        byte_table(0x41, 1),
    )])?;
    let no_maxp = font(None, Some(table), None)?;
    assert_eq!(
        parse_message(font_codepoints(&no_maxp, "a.ttf")).as_deref(),
        Some("font has no maxp table")
    );
    Ok(())
}

#[test]
fn an_unreadable_unicode_subtable_fails_and_a_legacy_one_is_skipped() -> TestResult {
    let records = || {
        vec![
            EncodingRecord::new(PlatformId::Unicode, 3, byte_table(0x41, 1)),
            EncodingRecord::new(PlatformId::Macintosh, 0, byte_table(0x42, 1)),
        ]
    };
    let mut legacy_broken = cmap(records())?;
    break_subtable(&mut legacy_broken, 1)?;
    let data = font(Some(2), Some(legacy_broken), None)?;
    assert_eq!(font_codepoints(&data, "a.ttf")?, BTreeSet::from([0x41]));

    let mut unicode_broken = cmap(records())?;
    break_subtable(&mut unicode_broken, 0)?;
    let data = font(Some(2), Some(unicode_broken), None)?;
    let message = parse_message(font_codepoints(&data, "a.ttf")).ok_or("expected an error")?;
    assert!(
        message.starts_with("unreadable cmap subtable 0"),
        "{message}"
    );
    Ok(())
}

#[test]
fn a_legacy_multi_byte_format_under_unicode_is_refused() -> TestResult {
    let table = cmap(vec![EncodingRecord::new(
        PlatformId::Unicode,
        3,
        CmapSubtable::Format2(Cmap2::new(6 + 512, 0, vec![0; 256])),
    )])?;
    let data = font(Some(2), Some(table), None)?;
    assert_eq!(
        parse_message(font_codepoints(&data, "a.ttf")).as_deref(),
        Some("cmap subtable 0 uses format 2, which cannot be read")
    );
    Ok(())
}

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
