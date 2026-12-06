//! Tests for the less common `cmap` subtable formats and encodings, and for malformed format 4
//! tables, on fonts assembled in memory.

use std::collections::BTreeSet;
use std::error::Error;

use fontcull_write_fonts::tables::cmap::{
    Cmap, Cmap6, Cmap10, Cmap12, Cmap13, Cmap14, CmapSubtable, ConstantMapGroup, EncodingRecord,
    NonDefaultUvs, PlatformId, SequentialMapGroup, UvsMapping, VariationSelector,
};
use fontcull_write_fonts::types::{GlyphId, Uint24};

use super::cmap::font_codepoints;
use super::cmap_tests::{TestResult, break_subtable, byte_table, cmap, font};

/// The codepoints of a font with `glyphs` glyphs whose `cmap` has only `records`.
fn codepoints(glyphs: u16, records: Vec<EncodingRecord>) -> Result<BTreeSet<u32>, Box<dyn Error>> {
    let data = font(Some(glyphs), Some(cmap(records)?), None)?;
    Ok(font_codepoints(&data, "a.ttf")?)
}

/// Fonts built for Windows may carry Unicode only in Windows-platform subtables, the BMP in a
/// 16-bit format and the full repertoire in a 32-bit one.
#[test]
fn windows_unicode_subtables_count_on_their_own() -> TestResult {
    let windows = |cmap: Cmap, encoding: u16| {
        cmap.encoding_records
            .into_iter()
            .find(|record| {
                record.platform_id == PlatformId::Windows && record.encoding_id == encoding
            })
            .ok_or("the compiler wrote no such subtable")
    };
    let bmp = Cmap::from_mappings([('A', GlyphId::new(1))])?;
    let full = Cmap::from_mappings([('B', GlyphId::new(2)), ('\u{1F600}', GlyphId::new(3))])?;
    let records = vec![windows(bmp, 1)?, windows(full, 10)?];
    assert_eq!(
        codepoints(4, records)?,
        BTreeSet::from([0x41, 0x42, 0x1F600])
    );
    Ok(())
}

#[test]
fn format_6_runs_count_their_real_glyphs() -> TestResult {
    let run = Cmap6::new(10 + 2 * 4, 0, 0x41, 4, vec![1, 0, 2, 3]);
    let records = vec![EncodingRecord::new(
        PlatformId::Unicode,
        3,
        CmapSubtable::Format6(run),
    )];
    // Glyph 3 is past the last of three glyphs.
    assert_eq!(codepoints(3, records)?, BTreeSet::from([0x41, 0x43]));
    Ok(())
}

/// A format 10 run maps consecutive 32-bit codes and ends at U+10FFFF, even when its start code
/// is so close to the top of the 32-bit range that the next code would overflow.
#[test]
fn format_10_runs_stop_at_the_end_of_unicode() -> TestResult {
    let run = |start: u32, glyphs: Vec<u16>| -> Result<BTreeSet<u32>, Box<dyn Error>> {
        let length = 20 + 2 * u32::try_from(glyphs.len())?;
        let table = Cmap10::new(length, 0, start, glyphs);
        codepoints(
            3,
            vec![EncodingRecord::new(
                PlatformId::Unicode,
                4,
                CmapSubtable::Format10(table),
            )],
        )
    };
    assert_eq!(run(u32::MAX, vec![1, 1])?, BTreeSet::new());
    assert_eq!(
        run(0x10FFFE, vec![1, 2, 1])?,
        BTreeSet::from([0x10FFFE, 0x10FFFF])
    );
    assert_eq!(
        run(0x1F600, vec![1, 0, 2])?,
        BTreeSet::from([0x1F600, 0x1F602])
    );
    Ok(())
}

/// U+10FFFF is the last Unicode scalar value, so a group that ends there keeps it and a group
/// that runs past it stops there.
#[test]
fn groups_end_at_u_10ffff_inclusive() -> TestResult {
    let sequential = Cmap12::new(0, vec![SequentialMapGroup::new(0x10FFFE, 0x11_0001, 1)]);
    let records = vec![EncodingRecord::new(
        PlatformId::Unicode,
        4,
        CmapSubtable::Format12(sequential),
    )];
    assert_eq!(
        codepoints(6, records)?,
        BTreeSet::from([0x10FFFE, 0x10FFFF])
    );

    let constant = Cmap13::new(28, 0, 1, vec![ConstantMapGroup::new(0x10FFFD, 0x10FFFF, 2)]);
    let records = vec![EncodingRecord::new(
        PlatformId::Unicode,
        6,
        CmapSubtable::Format13(constant),
    )];
    assert_eq!(
        codepoints(3, records)?,
        BTreeSet::from([0x10FFFD, 0x10FFFE, 0x10FFFF])
    );
    Ok(())
}

/// Variation sequences pick a variant of a codepoint that another subtable maps; one for a
/// codepoint nothing else maps adds no coverage, and a damaged one hides none.
#[test]
fn variation_sequences_are_not_coverage() -> TestResult {
    let han = NonDefaultUvs::new(1, vec![UvsMapping::new(Uint24::new(0x4E00), 1)]);
    let selector = VariationSelector::new(Uint24::new(0xFE00), None, Some(han));
    // Header, one selector record and the non-default table with one mapping.
    let sequences = Cmap14::new(10 + 11 + 4 + 5, 1, vec![selector]);
    let records = vec![
        EncodingRecord::new(PlatformId::Unicode, 3, byte_table(0x41, 1)),
        EncodingRecord::new(PlatformId::Unicode, 5, CmapSubtable::Format14(sequences)),
    ];
    let mut table = cmap(records)?;
    let data = font(Some(2), Some(table.clone()), None)?;
    assert_eq!(font_codepoints(&data, "a.ttf")?, BTreeSet::from([0x41]));
    break_subtable(&mut table, 1)?;
    let data = font(Some(2), Some(table), None)?;
    assert_eq!(font_codepoints(&data, "a.ttf")?, BTreeSet::from([0x41]));
    Ok(())
}

/// A format 4 segment written as its start code, end code, delta and range offset.
type Segment = [u16; 4];

/// Writes a `cmap` table with one (0, 3) format 4 subtable word by word, so a test can give it
/// segments that a font compiler would never write. `glyph_array` follows the segments.
fn raw_format_4(segments: &[Segment], glyph_array: &[u16]) -> Result<Vec<u8>, Box<dyn Error>> {
    let seg_count = u16::try_from(segments.len())?;
    // Version, one encoding record, and the record: platform, encoding and a 32-bit offset.
    let mut words = vec![0, 1, 0, 3, 0, 12];
    // read-fonts sizes the glyph array from the bytes that follow, not from the length field.
    let length = u16::try_from(16 + 8 * segments.len() + 2 * glyph_array.len()).unwrap_or(u16::MAX);
    // Format, length, language, doubled segment count and three unused search hints.
    words.extend([4, length, 0, 2 * seg_count, 0, 0, 0]);
    words.extend(segments.iter().map(|segment| segment[1]));
    words.push(0);
    for field in [0, 2, 3] {
        words.extend(segments.iter().map(|segment| segment[field]));
    }
    words.extend(glyph_array);
    Ok(words.into_iter().flat_map(u16::to_be_bytes).collect())
}

/// The segment that ends every format 4 table, as a font compiler writes it.
const END_SEGMENT: Segment = [0xFFFF, 0xFFFF, 1, 0];

/// Some fonts end a format 4 table with a range offset of 0xFFFF. Read through the glyph array,
/// that offset lands 32,766 entries in, so a long enough array maps U+FFFF to a real glyph.
#[test]
fn the_format_4_end_segment_is_never_coverage() -> TestResult {
    let mut glyph_array = vec![0_u16; 0x7FFF];
    *glyph_array.get_mut(0x7FFE).ok_or("array too short")? = 1;
    // U+0041 adds -0x40 (0xFFC0) to reach glyph 1.
    let segments = [[0x41, 0x41, 0xFFC0, 0], [0xFFFF, 0xFFFF, 0, 0xFFFF]];
    let data = font(Some(2), Some(raw_format_4(&segments, &glyph_array)?), None)?;
    assert_eq!(font_codepoints(&data, "a.ttf")?, BTreeSet::from([0x41]));
    Ok(())
}

/// Overlapping segments are malformed; a code in two of them maps to whatever glyph the lookup
/// that the subsetter and the text shaper use returns, here the later segment's.
#[test]
fn overlapping_format_4_segments_follow_the_lookup() -> TestResult {
    // U+0041 to U+0044 read entries 0 to 3 and U+0042 to U+0046 entries 4 to 8. A range offset
    // counts bytes from its own position, two bytes per remaining segment before the array.
    let segments = [[0x41, 0x44, 0, 6], [0x42, 0x46, 0, 4 + 2 * 4], END_SEGMENT];
    let glyph_array = [1, 1, 1, 1, 1, 1, 0, 0, 0];
    let data = font(Some(2), Some(raw_format_4(&segments, &glyph_array)?), None)?;
    assert_eq!(
        font_codepoints(&data, "a.ttf")?,
        BTreeSet::from([0x41, 0x42, 0x43])
    );
    Ok(())
}
