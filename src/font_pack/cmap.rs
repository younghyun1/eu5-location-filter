//! Reads the Unicode character map and the version string from font bytes.

use std::collections::BTreeSet;

use fontcull_read_fonts::tables::cmap::{
    Cmap4, CmapIterLimits, CmapSubtable, EncodingRecord, PlatformId,
};
use fontcull_read_fonts::tables::name::{NameId, NameRecord};
use fontcull_read_fonts::{FontRef, ReadError, TableProvider};

use crate::AppError;

/// Windows encoding of a `cmap` subtable that covers the Unicode Basic Multilingual Plane.
const WINDOWS_UNICODE_BMP: u16 = 1;

/// Windows encoding of a `cmap` subtable that covers the whole Unicode repertoire.
const WINDOWS_UNICODE_FULL: u16 = 10;

/// Unicode encoding of a `cmap` subtable that holds only variation sequences (format 14).
const UNICODE_VARIATION_SEQUENCES: u16 = 5;

/// One past U+10FFFF, the last Unicode scalar value; no code from here on is a character.
const UNICODE_END: u32 = 0x11_0000;

/// The last code a format 4 subtable can contribute. The table's final segment names U+FFFF only
/// to end the table, and some fonts give that segment a range offset of 0xFFFF, which read
/// through the glyph array maps the noncharacter to whatever bytes lie there.
const FORMAT_4_LAST_CODE: u32 = 0xFFFE;

/// How the encoding of a `cmap` subtable relates to Unicode, before its format is read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    /// Unicode in every format.
    Unicode,
    /// Unicode only in the 32-bit formats 12 and 13, which this encoding is defined for.
    UnicodeIfWide,
    /// No Unicode coverage (a legacy character set, or variation sequences), never read.
    Other,
}

fn encoding(record: &EncodingRecord) -> Encoding {
    match record.platform_id() {
        // Variation sequences only choose among glyphs that another subtable maps, so they add
        // no coverage, and a damaged one cannot hide any.
        PlatformId::Unicode => match record.encoding_id() {
            UNICODE_VARIATION_SEQUENCES => Encoding::Other,
            _ => Encoding::Unicode,
        },
        PlatformId::Windows => match record.encoding_id() {
            WINDOWS_UNICODE_BMP => Encoding::Unicode,
            WINDOWS_UNICODE_FULL => Encoding::UnicodeIfWide,
            _ => Encoding::Other,
        },
        PlatformId::Macintosh | PlatformId::ISO | PlatformId::Custom | PlatformId::Unknown => {
            Encoding::Other
        }
    }
}

/// Returns every Unicode codepoint the font maps to a real glyph.
///
/// All Unicode `cmap` subtables are merged, so a codepoint counts when any of them maps it. A
/// real glyph is neither glyph 0, the missing-glyph box, nor a glyph past the count in `maxp`,
/// which would draw nothing. Codes past U+10FFFF never count. Variation-sequence subtables (format
/// 14) only choose variants of codepoints that another subtable maps, so they add nothing and
/// the Unicode encoding reserved for them is not read. Any other Unicode subtable that cannot be
/// read is an error rather than silently missing coverage. `label` names the font in errors.
pub(super) fn font_codepoints(data: &[u8], label: &str) -> Result<BTreeSet<u32>, AppError> {
    let font = match FontRef::from_index(data, 0) {
        Ok(font) => font,
        Err(error) => {
            return Err(malformed(label, format!("unreadable font: {error}")));
        }
    };
    let glyph_count = match font.maxp() {
        Ok(maxp) => u32::from(maxp.num_glyphs()),
        Err(ReadError::TableIsMissing(_)) => {
            return Err(malformed(label, "font has no maxp table"));
        }
        Err(error) => {
            return Err(malformed(label, format!("unreadable maxp table: {error}")));
        }
    };
    let cmap = match font.cmap() {
        Ok(cmap) => cmap,
        Err(ReadError::TableIsMissing(_)) => {
            return Err(malformed(label, "font has no cmap table"));
        }
        Err(error) => {
            return Err(malformed(label, format!("unreadable cmap table: {error}")));
        }
    };
    // The limits end a format 12 group at the last glyph and any format 12 or 13 group at the
    // end of Unicode, so a malformed group cannot walk billions of codepoints. read-fonts ends a
    // group before `max_char`, so the exclusive bound keeps U+10FFFF.
    let limits = CmapIterLimits {
        max_char: UNICODE_END,
        glyph_count,
    };
    let mut found = BTreeSet::new();
    for (index, record) in cmap.encoding_records().iter().enumerate() {
        let wanted = encoding(record);
        if wanted == Encoding::Other {
            continue;
        }
        let subtable = match record.subtable(cmap.offset_data()) {
            Ok(subtable) => subtable,
            Err(error) => {
                return Err(malformed(
                    label,
                    format!("unreadable cmap subtable {index}: {error}"),
                ));
            }
        };
        let wide = matches!(
            subtable,
            CmapSubtable::Format12(_) | CmapSubtable::Format13(_)
        );
        if wanted == Encoding::UnicodeIfWide && !wide {
            continue;
        }
        match &subtable {
            // The array index is the character code; the read-fonts iterator skips this format.
            CmapSubtable::Format0(table) => {
                for (code, glyph) in (0_u32..).zip(table.glyph_id_array()) {
                    if is_real_glyph(u32::from(*glyph), glyph_count) {
                        found.insert(code);
                    }
                }
            }
            CmapSubtable::Format4(table) => add_format_4(table, glyph_count, &mut found),
            // The read-fonts iterator adds the array index to the start code unchecked, which
            // overflows for a start code near u32::MAX.
            CmapSubtable::Format10(table) => {
                let first = table.start_char_code();
                for (offset, glyph) in (0_u32..).zip(table.glyph_id_array()) {
                    let code = match first.checked_add(offset) {
                        Some(code) if code < UNICODE_END => code,
                        _ => break,
                    };
                    if is_real_glyph(u32::from(glyph.get()), glyph_count) {
                        found.insert(code);
                    }
                }
            }
            CmapSubtable::Format6(_) | CmapSubtable::Format12(_) | CmapSubtable::Format13(_) => {
                for (code, glyph) in subtable.iter_with_limits(limits) {
                    if is_real_glyph(glyph.to_u32(), glyph_count) {
                        found.insert(code);
                    }
                }
            }
            CmapSubtable::Format14(_) => {}
            // Format 2 serves legacy multi-byte character sets and format 8 mixed 16- and 32-bit
            // codes; neither has a mapping in read-fonts, so the coverage of a font that uses one
            // for Unicode is refused rather than undercounted.
            CmapSubtable::Format2(_) | CmapSubtable::Format8(_) => {
                return Err(malformed(
                    label,
                    format!(
                        "cmap subtable {index} uses format {}, which cannot be read",
                        subtable.format()
                    ),
                ));
            }
        }
    }
    Ok(found)
}

/// Adds the codes of a format 4 subtable that map to a real glyph.
///
/// Each code goes through the read-fonts lookup, which the subsetter's character map and the
/// application's text shaper also use, so coverage agrees with what they draw. The read-fonts
/// iterator is not used: in overlapping segments it resolves a glyph-array code against a
/// different segment start than the lookup does, so it can report a glyph the lookup never
/// returns. Segments are walked in table order from the first code no earlier segment named,
/// which bounds even malformed, overlapping segments at 65,535 lookups.
fn add_format_4(table: &Cmap4, glyph_count: u32, found: &mut BTreeSet<u32>) {
    let mut next = 0_u32;
    for (start, end) in table.start_code().iter().zip(table.end_code()) {
        let first = next.max(u32::from(start.get()));
        let last = u32::from(end.get()).min(FORMAT_4_LAST_CODE);
        for code in first..=last {
            if table
                .map_codepoint(code)
                .is_some_and(|glyph| is_real_glyph(glyph.to_u32(), glyph_count))
            {
                found.insert(code);
            }
        }
        next = next.max(last.saturating_add(1));
    }
}

/// A parse error at the start of the font named `label`.
fn malformed(label: &str, message: impl Into<String>) -> AppError {
    AppError::parse(label, 0, message)
}

fn is_real_glyph(glyph: u32, glyph_count: u32) -> bool {
    glyph != 0 && glyph < glyph_count
}

/// Returns the version string (`name` ID 5) of a font, or `None` when it has no readable one.
///
/// Records in a Unicode encoding (the Unicode and Windows platforms) are read in table order and
/// the first that is well-formed UTF-16 wins. A record with an unpaired surrogate or an odd byte
/// length is skipped, so a damaged string is never recorded with replacement characters. Legacy
/// Macintosh records are ignored; current fonts repeat them in Windows records.
pub(super) fn font_version(data: &[u8]) -> Option<String> {
    let font = match FontRef::from_index(data, 0) {
        Ok(font) => font,
        Err(_) => return None,
    };
    let name = match font.name() {
        Ok(name) => name,
        Err(_) => return None,
    };
    let strings = name.string_data();
    name.name_record()
        .iter()
        .filter(|record| record.name_id() == NameId::VERSION_STRING && record.is_unicode())
        .find_map(|record| utf16_string(strings.as_bytes(), record))
}

/// Decodes one name record's big-endian UTF-16 string, or `None` when it is out of bounds or
/// malformed.
fn utf16_string(strings: &[u8], record: &NameRecord) -> Option<String> {
    let start = match usize::try_from(record.string_offset().to_u32()) {
        Ok(start) => start,
        Err(_) => return None,
    };
    let end = start.checked_add(usize::from(record.length()))?;
    let (units, rest) = strings.get(start..end)?.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    let decoded: Result<String, _> =
        char::decode_utf16(units.iter().map(|unit| u16::from_be_bytes(*unit))).collect();
    decoded.ok()
}
