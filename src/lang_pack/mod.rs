//! Per-language game text packs: localized labels, search strings, and label-ordered sorts.
//!
//! English stays in the main bundles: its labels live in `StoredDataset.dictionary` and
//! `StoredDataset.localizations`, and its search and label-dependent sort data live in the
//! English [`StoredLanguageSection`] inside the filter index. Each other language ships as one
//! [`StoredLanguagePack`] file that pairs with exactly one dataset build. Symbols keep their
//! dataset [`SymbolId`](crate::model::SymbolId), so a pack only adds text and never renumbers
//! records. A pack stores nothing its reader can derive: search text and inverse sort ranks
//! are built when the pack is validated.

#[cfg(feature = "desktop")]
mod builder;
mod codec;
#[cfg(all(test, not(target_family = "wasm")))]
mod codec_tests;
mod digested;
mod fields;
#[cfg(feature = "desktop")]
mod files;
mod language;
#[cfg(feature = "desktop")]
mod legacy;
#[cfg(all(test, feature = "desktop"))]
mod legacy_tests;
mod lookup;
mod schema;
mod validate;
#[cfg(test)]
mod validate_tests;

#[cfg(feature = "desktop")]
pub use builder::{build_pack, import_pack, rebuild_pack, requested_keys};
#[cfg(feature = "desktop")]
pub use codec::encode_pack;
pub use codec::{decode_pack, dictionary_digest, pack_file_name, parse_pack_file_name};
pub(crate) use digested::DigestedDataset;
pub use fields::{
    LABEL_SORT_FIELDS, LANGUAGE_INDEPENDENT_SORT_FIELDS, LabelField, is_label_dependent,
};
#[cfg(feature = "desktop")]
pub use files::{load_pack, load_pack_for_rebuild, write_pack};
pub use language::GameLanguage;
pub use lookup::{Labels, ResolvedText, ValidatedLanguagePack, resolve_text};
pub use schema::{
    MAX_PACK_COMPRESSED_SIZE, MAX_PACK_DECOMPRESSED_SIZE, MAX_PACK_STRING_BYTES, PACK_DIRECTORY,
    PACK_FORMAT_VERSION, PACK_MAGIC, PackLabel, PackStringId, StoredLanguagePack,
    StoredLanguageSection, StoredOrder, StoredPackSection, TrigramPosting,
};
pub use validate::validate_pack;
pub(crate) use validate::validate_paired;
