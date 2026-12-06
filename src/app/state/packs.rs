//! Language and font pack bookkeeping. Every collection here has a fixed size, so repeated
//! locale messages cannot grow memory.

use crate::app::i18n::FontPack;
use crate::lang_pack::GameLanguage;

/// Why a pack failed, which decides whether it is fetched again on the next locale change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PackFailure {
    /// Network or I/O failure; a later selection tries again.
    Retryable,
    /// Corrupt, oversized or not embedded; never retried in this session.
    Permanent,
    /// Built for another dataset; never retried in this session.
    Mismatch,
}

/// Where one font pack is in its load. A request moves `Idle` or a retryable failure to
/// `Pending`, and its answer moves that to `Loaded` or `Failed`. Fonts cannot be unloaded, so
/// `Loaded` is never left.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum FontPackState {
    /// Never requested.
    #[default]
    Idle,
    /// Requested and not yet answered, so a second request is not started.
    Pending,
    /// Registered with the renderer.
    Loaded,
    /// The last request failed; the kind decides whether the next locale message tries again.
    Failed(PackFailure),
}

/// Pack state for the session.
#[derive(Clone, Debug, Default)]
pub(crate) struct PackState {
    /// Language whose pack is loading, so a second request for it is not started.
    pub(crate) pending_language: Option<GameLanguage>,
    /// Last failure per language, indexed by position in `GameLanguage::ALL`.
    pub(crate) language_failures: [Option<PackFailure>; GameLanguage::ALL.len()],
    /// State of each font pack, indexed by `FontPack::index`.
    fonts: [FontPackState; FontPack::COUNT],
}

impl PackState {
    /// State of a font pack. A pack outside the table, which `FontPack::index` never produces,
    /// reads as loaded, so it would never be requested.
    #[must_use]
    pub(crate) fn font(&self, pack: FontPack) -> FontPackState {
        match self.fonts.get(pack.index()) {
            Some(state) => *state,
            None => FontPackState::Loaded,
        }
    }

    /// Moves a font pack to `state`.
    pub(crate) fn set_font(&mut self, pack: FontPack, state: FontPackState) {
        if let Some(slot) = self.fonts.get_mut(pack.index()) {
            *slot = state;
        }
    }

    /// Last recorded failure for a language.
    #[must_use]
    pub(crate) fn language_failure(&self, language: GameLanguage) -> Option<PackFailure> {
        GameLanguage::ALL
            .iter()
            .position(|candidate| *candidate == language)
            .and_then(|index| self.language_failures.get(index).copied().flatten())
    }

    /// Records or clears the failure for a language.
    pub(crate) fn set_language_failure(
        &mut self,
        language: GameLanguage,
        failure: Option<PackFailure>,
    ) {
        let index = GameLanguage::ALL
            .iter()
            .position(|candidate| *candidate == language);
        if let Some(slot) = index.and_then(|index| self.language_failures.get_mut(index)) {
            *slot = failure;
        }
    }
}
