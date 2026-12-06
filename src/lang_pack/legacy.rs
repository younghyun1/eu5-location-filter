//! Reader for the previous pack schema, used only to rebuild packs in place.
//!
//! Schema 1 stored the search text of every location and the inverse ranks of every order.
//! Both are derived now, so a schema-1 pack still holds everything a rebuild needs: the
//! pairing fields, the strings, the names and the labels. Decoding it here lets `reindex`
//! upgrade existing packs without the game installation. The application never loads a
//! schema-1 pack. At the next pack schema step, replace these types with the layout that step
//! retires, so exactly one previous schema stays readable.

use bitcode::Decode;
#[cfg(test)]
use bitcode::Encode;

use super::codec::ENVELOPE;
use super::{
    GameLanguage, PackLabel, PackStringId, StoredLanguagePack, StoredPackSection, TrigramPosting,
};
use crate::AppError;
use crate::filter::SortField;
use crate::model::{ImportDiagnostic, LocationId};

/// Schema version this module reads.
const PREVIOUS_FORMAT_VERSION: u16 = 1;

/// Schema-1 order: both permutations and both inverse rank arrays. It is decoded only to step
/// over the retired layout; nothing reads it.
#[derive(Decode)]
#[cfg_attr(test, derive(Encode))]
pub(super) struct PreviousOrder {
    pub(super) field: SortField,
    pub(super) ascending: Vec<LocationId>,
    pub(super) descending: Vec<LocationId>,
    pub(super) ascending_ranks: Vec<u32>,
    pub(super) descending_ranks: Vec<u32>,
}

/// Schema-1 section: stored search text, postings and orders. A rebuild recomputes all three,
/// so it is decoded and dropped.
#[derive(Decode, Default)]
#[cfg_attr(test, derive(Encode))]
pub(super) struct PreviousSection {
    pub(super) searchable: Vec<String>,
    pub(super) trigrams: Vec<TrigramPosting>,
    pub(super) orders: Vec<PreviousOrder>,
}

/// Schema-1 payload; the fields before `section` are those of [`StoredLanguagePack`].
#[derive(Decode)]
#[cfg_attr(test, derive(Encode))]
pub(super) struct PreviousPack {
    pub(super) format_version: u16,
    pub(super) app_id: u32,
    pub(super) build_id: u64,
    pub(super) location_count: u32,
    pub(super) symbol_count: u32,
    pub(super) dictionary_digest: u64,
    pub(super) language: GameLanguage,
    pub(super) strings: Vec<String>,
    pub(super) location_names: Vec<Option<PackStringId>>,
    pub(super) labels: Vec<PackLabel>,
    pub(super) diagnostics: Vec<ImportDiagnostic>,
    pub(super) section: PreviousSection,
}

/// Decodes a schema-1 pack and carries its text into the current layout with an empty
/// section, which the caller rebuilds. The schema version is kept as read, so the result does
/// not validate until it has been rebuilt.
pub(super) fn decode_previous_schema(compressed: &[u8]) -> Result<StoredLanguagePack, AppError> {
    let previous: PreviousPack = ENVELOPE.decode(compressed)?;
    if previous.format_version != PREVIOUS_FORMAT_VERSION {
        return Err(AppError::InvalidData(format!(
            "language pack schema {} is neither the current nor the previous one",
            previous.format_version
        )));
    }
    Ok(StoredLanguagePack {
        format_version: previous.format_version,
        app_id: previous.app_id,
        build_id: previous.build_id,
        location_count: previous.location_count,
        symbol_count: previous.symbol_count,
        dictionary_digest: previous.dictionary_digest,
        language: previous.language,
        strings: previous.strings,
        location_names: previous.location_names,
        labels: previous.labels,
        diagnostics: previous.diagnostics,
        section: StoredPackSection::default(),
    })
}
