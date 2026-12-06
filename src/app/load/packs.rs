//! Language pack decoding and validation for both targets, the browser pack path, and font
//! registration. Decoding runs off the UI thread on desktop and inside update in the browser.

use std::borrow::Cow;

use iced::Task;

use crate::AppError;
use crate::app::i18n::FontPack;
use crate::app::message::{LoadMessage, Message};
use crate::filter::FilterEngine;
use crate::lang_pack::{
    GameLanguage, PACK_DIRECTORY, ValidatedLanguagePack, decode_pack, pack_file_name,
};

/// Desktop: decodes compressed pack bytes and validates them against the dataset for
/// `expected`, on a worker thread that has the dataset and the engine's dictionary digest but
/// not the engine. The pack is paired by that digest, as `validate_fetched_pack` pairs it
/// through the engine, so neither target hashes the whole dictionary again for every pack.
/// Pairing failures are `AppError::PackMismatch`, structural ones `InvalidData`, as classified
/// in the language pack contract.
#[cfg(feature = "desktop")]
pub(crate) fn validate_pack_bytes(
    bytes: &[u8],
    dataset: &crate::model::Dataset,
    dictionary_digest: u64,
    expected: GameLanguage,
) -> Result<ValidatedLanguagePack, AppError> {
    let stored = decode_pack(bytes)?;
    crate::lang_pack::validate_paired(stored, dataset, expected, dictionary_digest)
}

/// Browser: decodes fetched pack bytes and validates them through `engine`, with the same
/// checks and error classes as `validate_pack_bytes`. The engine pairs the pack by the
/// dictionary digest it computed once when it was restored; this runs inside update on the
/// page's only thread, where hashing the whole dictionary again for every pack would add to
/// the pause.
pub(crate) fn validate_fetched_pack(
    bytes: &[u8],
    engine: &FilterEngine,
    expected: GameLanguage,
) -> Result<ValidatedLanguagePack, AppError> {
    let stored = decode_pack(bytes)?;
    engine.validate_language_pack(stored, expected)
}

/// Path of the pack for `language` and `build_id` relative to the frame document, or `None`
/// for English, which has no pack. The build ID in the name keeps a cached pack from pairing
/// with a newer dataset.
#[cfg_attr(
    not(all(feature = "web", target_family = "wasm")),
    allow(dead_code, reason = "only the browser loader fetches pack files")
)]
#[must_use]
pub(crate) fn pack_fetch_path(language: GameLanguage, build_id: u64) -> Option<String> {
    pack_file_name(language, build_id).map(|name| format!("{PACK_DIRECTORY}/{name}"))
}

/// The `FontPackLoaded` message for a registration outcome.
pub(crate) fn font_message(pack: FontPack, result: Result<(), AppError>) -> Message {
    Message::Load(LoadMessage::FontPackLoaded {
        pack,
        result: result.map_err(std::sync::Arc::new),
    })
}

/// Registers font bytes with the renderer and answers with `FontPackLoaded`. The renderer keeps
/// the face for the rest of the session; the caller records that so it is never loaded twice.
pub(crate) fn register_font(pack: FontPack, bytes: impl Into<Cow<'static, [u8]>>) -> Task<Message> {
    iced::font::load(bytes).map(move |result| {
        font_message(
            pack,
            result.map_err(|error| {
                AppError::Ui(format!(
                    "font pack {} was rejected: {error:?}",
                    pack.file_stem()
                ))
            }),
        )
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{pack_fetch_path, validate_fetched_pack, validate_pack_bytes};
    use crate::AppError;
    use crate::filter::FilterEngine;
    use crate::filter::test_fixture::{fixture, fixture_pack};
    use crate::lang_pack::{GameLanguage, dictionary_digest, encode_pack};

    #[test]
    fn fetch_path_is_relative_and_carries_the_build() {
        assert_eq!(
            pack_fetch_path(GameLanguage::Korean, 7).as_deref(),
            Some("lang/ko.7.bitcode.zst")
        );
        assert_eq!(pack_fetch_path(GameLanguage::English, 7), None);
    }

    #[test]
    fn garbage_bytes_fail_without_panicking() {
        let engine = FilterEngine::new(Arc::new(fixture()));
        let (dataset, digest) = (engine.dataset(), engine.dictionary_digest());
        let french = GameLanguage::French;
        assert!(validate_pack_bytes(&[], dataset, digest, french).is_err());
        assert!(validate_pack_bytes(b"not a pack", dataset, digest, french).is_err());
        assert!(validate_fetched_pack(&[], &engine, french).is_err());
        assert!(validate_fetched_pack(b"not a pack", &engine, french).is_err());
    }

    #[test]
    fn both_paths_accept_and_reject_the_same_packs() -> Result<(), AppError> {
        let dataset = Arc::new(fixture());
        let engine = FilterEngine::new(Arc::clone(&dataset));
        let bytes = encode_pack(&fixture_pack(&dataset))?;
        let digest = engine.dictionary_digest();
        assert_eq!(digest, dictionary_digest(&dataset.stored.dictionary));
        let korean = GameLanguage::Korean;
        assert!(validate_pack_bytes(&bytes, &dataset, digest, korean).is_ok());
        assert!(validate_fetched_pack(&bytes, &engine, korean).is_ok());
        // Asked for as another language, the pack is a mismatch on either path.
        let french = GameLanguage::French;
        assert!(matches!(
            validate_pack_bytes(&bytes, &dataset, digest, french),
            Err(AppError::PackMismatch(_))
        ));
        assert!(matches!(
            validate_fetched_pack(&bytes, &engine, french),
            Err(AppError::PackMismatch(_))
        ));
        // So is a pack built for a dataset with another dictionary.
        let mut other = fixture();
        if let Some(text) = other.stored.dictionary.first_mut() {
            text.push('x');
        }
        let other = Arc::new(other);
        let other_engine = FilterEngine::new(Arc::clone(&other));
        let other_digest = other_engine.dictionary_digest();
        assert!(matches!(
            validate_pack_bytes(&bytes, &other, other_digest, korean),
            Err(AppError::PackMismatch(_))
        ));
        assert!(matches!(
            validate_fetched_pack(&bytes, &other_engine, korean),
            Err(AppError::PackMismatch(_))
        ));
        Ok(())
    }
}
