//! Language and font pack requests and results. Every request is bounded by the fixed-size
//! bookkeeping in `PackState`, and a permanent failure of either kind of pack, recorded while
//! the locale needs that pack, is never fetched again in a session.

use std::sync::Arc;

use iced::Task;

use super::filters::after_language_change;
use crate::AppError;
use crate::app::handoff::Handoff;
use crate::app::i18n::FontPack;
use crate::app::load;
use crate::app::message::Message;
use crate::app::state::{App, FontPackState, Notice, PackFailure, Phase};
use crate::lang_pack::{GameLanguage, ValidatedLanguagePack};

/// Whether a pack request rebuilt everything that shows game text: the option lists, the
/// results and the detail. A caller that is about to rebuild the option lists and the detail
/// for another reason, such as a new locale, must not build them a second time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GameText {
    /// Nothing was rebuilt.
    Kept,
    /// A pack was dropped, so everything was rebuilt with English game text.
    Rebuilt,
}

/// Requests the font pack and game language pack the current locale needs, and reports
/// whether doing so already rebuilt the game text.
pub(super) fn request_packs(app: &mut App) -> (Task<Message>, GameText) {
    let font = request_font(app);
    let (language, text) = request_language(app);
    (Task::batch([font, language]), text)
}

/// Requests the locale's script font unless it is registered, loading, or failed for a reason
/// that would fail again. Fonts cannot be unloaded, so a loaded pack stays.
fn request_font(app: &mut App) -> Task<Message> {
    let Some(pack) = app.locale.font_pack() else {
        return Task::none();
    };
    match app.packs.font(pack) {
        FontPackState::Idle | FontPackState::Failed(PackFailure::Retryable) => {
            app.packs.set_font(pack, FontPackState::Pending);
            load::font_pack(pack)
        }
        FontPackState::Pending
        | FontPackState::Loaded
        | FontPackState::Failed(PackFailure::Permanent | PackFailure::Mismatch) => Task::none(),
    }
}

/// Switches game text to the locale's language: English drops any pack at once, another
/// language is requested unless it is already active, loading, or failed permanently.
fn request_language(app: &mut App) -> (Task<Message>, GameText) {
    let wanted = app.locale.game_language();
    let active = match app.data() {
        Some(data) => data.engine.active_language(),
        None => return (Task::none(), GameText::Kept),
    };
    if wanted == active {
        return (Task::none(), GameText::Kept);
    }
    if wanted.is_embedded() {
        return (Task::none(), revert_to_english(app));
    }
    if app.packs.pending_language == Some(wanted) {
        return (Task::none(), GameText::Kept);
    }
    match app.packs.language_failure(wanted) {
        Some(PackFailure::Permanent | PackFailure::Mismatch) => {
            return (Task::none(), revert_to_english(app));
        }
        Some(PackFailure::Retryable) | None => {}
    }
    let request = match app.data() {
        Some(data) => load::language_pack(wanted, &data.engine),
        None => return (Task::none(), GameText::Kept),
    };
    app.packs.pending_language = Some(wanted);
    (request, GameText::Kept)
}

/// Browser: validates fetched pack bytes inside update and installs the pack.
pub(super) fn fetched(
    app: &mut App,
    language: GameLanguage,
    result: Result<Arc<Vec<u8>>, Arc<AppError>>,
) -> Task<Message> {
    if !accepts_result(app, language) {
        return Task::none();
    }
    match result {
        Ok(bytes) => {
            let validated = match app.data() {
                Some(data) => load::validate_fetched_pack(&bytes, &data.engine, language),
                None => return Task::none(),
            };
            match validated {
                Ok(pack) => install(app, language, pack),
                Err(error) => failed(app, language, &error),
            }
        }
        Err(error) => failed(app, language, error.as_ref()),
    }
    Task::none()
}

/// Desktop: installs a pack validated off the UI thread.
pub(super) fn validated(
    app: &mut App,
    language: GameLanguage,
    result: Result<Handoff<ValidatedLanguagePack>, Arc<AppError>>,
) -> Task<Message> {
    if !accepts_result(app, language) {
        return Task::none();
    }
    match result {
        Ok(handoff) => {
            // `None` means an earlier delivery of the same message already took the pack.
            if let Some(pack) = handoff.take() {
                install(app, language, pack);
            }
        }
        Err(error) => failed(app, language, error.as_ref()),
    }
    Task::none()
}

/// Records a font pack result. A failure of the face the current locale needs shows the font
/// notice and is classified like a language pack failure, so only a network or I/O failure is
/// requested again by a later locale message; an empty or rejected file would fail the same
/// way every time, and in the browser every host message asks for the locale's packs.
///
/// A failure of a face the locale no longer needs, because it changed while the face was
/// loading, shows no notice: nothing on screen lacks that face. It is not recorded either, as
/// a language pack result for a language no longer wanted is dropped, so a later locale that
/// needs the face requests it again and reports that attempt's outcome.
pub(super) fn font_loaded(
    app: &mut App,
    pack: FontPack,
    result: Result<(), Arc<AppError>>,
) -> Task<Message> {
    match result {
        Ok(()) => {
            app.packs.set_font(pack, FontPackState::Loaded);
            // Text the grid and checklists already drew without this face must be reshaped.
            crate::app::theme::note_font_registered();
            // The bar has one font notice for every pack, and a request for the previous
            // locale's face can finish after the current locale's face failed. The notice
            // stays while the face the current locale needs is failing.
            if !current_font_failed(app) {
                clear_notice(app, &[Notice::FontPack]);
            }
        }
        // A registered face stays registered whatever a second answer for the same pack says.
        Err(_late) if app.packs.font(pack) == FontPackState::Loaded => {}
        Err(_stale) if app.locale.font_pack() != Some(pack) => {
            app.packs.set_font(pack, FontPackState::Idle);
        }
        Err(error) => {
            let kind = failure_kind(error.as_ref());
            app.packs.set_font(pack, FontPackState::Failed(kind));
            app.overlay.notice = Some(Notice::FontPack);
        }
    }
    Task::none()
}

/// Whether the font pack the current locale needs has failed.
fn current_font_failed(app: &App) -> bool {
    app.locale
        .font_pack()
        .is_some_and(|pack| matches!(app.packs.font(pack), FontPackState::Failed(_)))
}

/// Clears the pending mark and decides whether a result is still wanted: the locale may have
/// moved to another language, or the pack may already be active.
fn accepts_result(app: &mut App, language: GameLanguage) -> bool {
    if app.packs.pending_language == Some(language) {
        app.packs.pending_language = None;
    }
    let active = app.data().map(|data| data.engine.active_language());
    language == app.locale.game_language() && active.is_some() && active != Some(language)
}

/// Installs a validated pack and rebuilds everything that shows game text.
fn install(app: &mut App, language: GameLanguage, pack: ValidatedLanguagePack) {
    let outcome = match &mut app.phase {
        Phase::Ready(data) => data.engine.install_language_pack(pack),
        Phase::AwaitingPaint | Phase::Loading(_) | Phase::Failed(_) => return,
    };
    match outcome {
        Ok(()) => {
            app.packs.set_language_failure(language, None);
            clear_notice(app, &[Notice::LanguagePack, Notice::LanguagePackMismatch]);
            after_language_change(app);
        }
        Err(error) => failed(app, language, &error),
    }
}

/// Removes the notice when a pack it reported has loaded after all, for example on a retry
/// after a network failure; otherwise the bar would go on saying that English names or the
/// embedded font are shown. The bar has one slot, so a notice about something else stays.
fn clear_notice(app: &mut App, reported: &[Notice]) {
    if app
        .overlay
        .notice
        .is_some_and(|notice| reported.contains(&notice))
    {
        app.overlay.notice = None;
    }
}

/// Records why a pack failed, shows the matching notice, and falls back to English names.
fn failed(app: &mut App, language: GameLanguage, error: &AppError) {
    let kind = failure_kind(error);
    app.packs.set_language_failure(language, Some(kind));
    app.overlay.notice = Some(match kind {
        PackFailure::Mismatch => Notice::LanguagePackMismatch,
        PackFailure::Retryable | PackFailure::Permanent => Notice::LanguagePack,
    });
    // Nothing follows that would rebuild the game text again, so the outcome is not needed.
    let _rebuilt = revert_to_english(app);
}

/// Classifies a pack failure: another build's pack, a network or I/O failure worth retrying,
/// or a corrupt or missing pack that would fail again.
pub(super) fn failure_kind(error: &AppError) -> PackFailure {
    if matches!(error, AppError::PackMismatch(_)) {
        PackFailure::Mismatch
    } else if error.is_retryable() {
        PackFailure::Retryable
    } else {
        PackFailure::Permanent
    }
}

/// Drops an installed pack so game text is English again, and reports whether one was
/// installed, in which case everything that shows game text was rebuilt.
fn revert_to_english(app: &mut App) -> GameText {
    let dropped = match &mut app.phase {
        Phase::Ready(data) => data.engine.drop_language_pack().is_some(),
        Phase::AwaitingPaint | Phase::Loading(_) | Phase::Failed(_) => false,
    };
    if dropped {
        after_language_change(app);
        GameText::Rebuilt
    } else {
        GameText::Kept
    }
}
