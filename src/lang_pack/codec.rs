//! Pack envelope, file naming, and the pairing digest.
//!
//! The envelope is the one the location and index bundles use: `PACK_MAGIC`, the payload
//! length as a little-endian `u64`, then the bitcode payload, all inside one zstd frame.

use super::{
    GameLanguage, MAX_PACK_COMPRESSED_SIZE, MAX_PACK_DECOMPRESSED_SIZE, PACK_MAGIC,
    StoredLanguagePack,
};
use crate::AppError;
use crate::envelope::{Envelope, Frame};

/// Extension every pack file name ends with.
const PACK_EXTENSION: &str = ".bitcode.zst";

/// Pack envelope. Packs are written one-shot, so the frame header records the content size
/// and the window never exceeds the payload; the browser decoder rejects a pack whose window
/// is over the decompressed limit, which a streamed level-22 frame always is.
pub(super) const ENVELOPE: Envelope = Envelope {
    magic: PACK_MAGIC,
    name: "language pack",
    max_compressed: MAX_PACK_COMPRESSED_SIZE,
    max_expanded: MAX_PACK_DECOMPRESSED_SIZE,
    frame: Frame::Sized,
};

/// File name of a pack for one dataset build; `None` for English, which has no pack file.
#[must_use]
pub fn pack_file_name(language: GameLanguage, build_id: u64) -> Option<String> {
    if language.is_embedded() {
        return None;
    }
    Some(format!("{}.{build_id}{PACK_EXTENSION}", language.code()))
}

/// Language and build ID of a pack file name, the inverse of [`pack_file_name`].
///
/// A name matches only as `<code>.<digits>.bitcode.zst` with the code of a packed language and
/// a build ID that fits `u64`, so temporary files, other bundles and a language whose code is
/// a prefix of another never match. `build.rs` repeats this rule because a build script
/// cannot call crate code.
#[must_use]
pub fn parse_pack_file_name(name: &str) -> Option<(GameLanguage, u64)> {
    let (code, build) = name.strip_suffix(PACK_EXTENSION)?.rsplit_once('.')?;
    let language = GameLanguage::from_code(code).filter(|language| !language.is_embedded())?;
    if build.is_empty() || !build.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let build_id = build.parse::<u64>().ok()?;
    Some((language, build_id))
}

/// FNV-1a 64 over each dictionary entry as a little-endian `u32` byte length plus its bytes.
///
/// This pairs a pack or an index with dictionary content, not only with a build ID; it is
/// not a security measure, so a non-cryptographic hash is enough.
#[must_use]
pub fn dictionary_digest(dictionary: &[String]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for value in dictionary {
        let length = u32::try_from(value.len()).unwrap_or(u32::MAX);
        for byte in length.to_le_bytes().into_iter().chain(value.bytes()) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(PRIME);
        }
    }
    hash
}

/// Decodes a pack envelope without pairing it.
///
/// Rejects frames over `MAX_PACK_COMPRESSED_SIZE`, a wrong magic, a declared payload that
/// would expand past `MAX_PACK_DECOMPRESSED_SIZE`, and a length header that disagrees with
/// the payload, before bitcode decoding runs.
pub fn decode_pack(compressed: &[u8]) -> Result<StoredLanguagePack, AppError> {
    ENVELOPE.decode(compressed)
}

/// Encodes a pack as one level-22 zstd frame inside the `PACK_MAGIC` envelope.
#[cfg(feature = "desktop")]
pub fn encode_pack(pack: &StoredLanguagePack) -> Result<Vec<u8>, AppError> {
    ENVELOPE.encode(pack)
}
