//! Load generation, install, retry guard and pack result tests.

use std::sync::Arc;

use super::fixture::{app, loaded, loading};
use crate::AppError;
use crate::app::context::Platform;
use crate::app::handoff::Handoff;
use crate::app::i18n::{FontPack, Locale, Text};
use crate::app::message::{LoadMessage, Message};
use crate::app::state::{
    App, FontPackState, LaunchPaths, LoadProgress, Notice, PackFailure, Phase,
};
use crate::app::theme::PALETTE_DARK;
use crate::app::update::packs::{failure_kind, request_packs};
use crate::app::update::update;
use crate::lang_pack::GameLanguage;

/// Sends one load message and drops its task.
fn send(app: &mut App, message: LoadMessage) {
    let _task = update(app, Message::Load(message));
}

/// Application in which no load has started, as the browser boots.
fn waiting() -> App {
    App::new(
        Platform::Browser,
        LaunchPaths::default(),
        Locale::EnUs,
        PALETTE_DARK,
    )
}

/// Progress of the running load, if one is running.
fn progress(app: &App) -> Option<LoadProgress> {
    match &app.phase {
        Phase::Loading(progress) => Some(*progress),
        Phase::AwaitingPaint | Phase::Failed(_) | Phase::Ready(_) => None,
    }
}

/// A progress report of `generation`.
fn embedded_progress(generation: u64, fraction: f32) -> LoadMessage {
    LoadMessage::Progress {
        generation,
        stage: Text::LoadEmbedded,
        fraction,
    }
}

/// A failed result of `generation`.
fn failure(generation: u64) -> LoadMessage {
    LoadMessage::Finished {
        generation,
        result: Err(Arc::new(AppError::Worker)),
    }
}

#[test]
fn progress_of_another_generation_is_ignored() {
    let mut app = loading(Platform::Desktop);
    send(&mut app, embedded_progress(5, 0.5));
    assert_eq!(
        progress(&app).map(|shown| shown.stage),
        Some(Text::LoadStarting)
    );
    send(&mut app, embedded_progress(0, f32::NAN));
    let shown = progress(&app);
    assert_eq!(shown.map(|shown| shown.stage), Some(Text::LoadEmbedded));
    assert_eq!(shown.map(|shown| shown.fraction), Some(0.0));
}

#[test]
fn progress_shows_only_while_a_load_runs() -> Result<(), AppError> {
    let mut waiting = waiting();
    send(&mut waiting, embedded_progress(0, 0.5));
    assert!(matches!(waiting.phase, Phase::AwaitingPaint));

    let mut failed = loading(Platform::Desktop);
    send(&mut failed, failure(0));
    send(&mut failed, embedded_progress(0, 0.5));
    assert!(matches!(failed.phase, Phase::Failed(_)));

    let mut ready = app(Platform::Desktop)?;
    let generation = ready.load_generation;
    send(&mut ready, embedded_progress(generation, 0.5));
    assert!(ready.phase.is_ready());
    Ok(())
}

#[test]
fn a_finished_load_installs_once() -> Result<(), AppError> {
    let mut app = loading(Platform::Desktop);
    let handoff = Handoff::new(loaded()?);
    let finished = |handoff: &Handoff<_>| LoadMessage::Finished {
        generation: 0,
        result: Ok(handoff.clone()),
    };
    send(&mut app, finished(&handoff));
    assert!(app.phase.is_ready());
    assert!(app.data().is_some_and(|data| !data.results.is_empty()));
    app.filters.search = "kept".to_owned();
    send(&mut app, finished(&handoff));
    assert_eq!(app.filters.search, "kept");
    assert!(app.phase.is_ready());
    Ok(())
}

#[test]
fn failures_show_and_stale_results_do_not() {
    let mut app = loading(Platform::Desktop);
    send(&mut app, failure(3));
    assert!(matches!(app.phase, Phase::Loading(_)));
    send(&mut app, failure(0));
    assert!(matches!(app.phase, Phase::Failed(_)));
}

#[test]
fn a_result_without_a_running_load_is_ignored() -> Result<(), AppError> {
    let mut waiting = waiting();
    send(&mut waiting, failure(0));
    assert!(matches!(waiting.phase, Phase::AwaitingPaint));

    // A result that arrives after the load already failed leaves both the error card and the
    // undelivered data alone.
    let mut failed = loading(Platform::Desktop);
    send(&mut failed, failure(0));
    let handoff = Handoff::new(loaded()?);
    send(
        &mut failed,
        LoadMessage::Finished {
            generation: 0,
            result: Ok(handoff.clone()),
        },
    );
    assert!(matches!(failed.phase, Phase::Failed(_)));
    assert!(handoff.take().is_some());
    Ok(())
}

#[test]
fn a_result_whose_data_is_gone_fails_the_load() -> Result<(), AppError> {
    let mut app = loading(Platform::Desktop);
    let handoff = Handoff::new(loaded()?);
    drop(handoff.take());
    send(
        &mut app,
        LoadMessage::Finished {
            generation: 0,
            result: Ok(handoff),
        },
    );
    assert!(matches!(app.phase, Phase::Failed(_)));
    Ok(())
}

#[test]
fn retry_is_ignored_unless_the_load_failed() -> Result<(), AppError> {
    let mut app = app(Platform::Desktop)?;
    let generation = app.load_generation;
    send(&mut app, LoadMessage::Retry);
    send(&mut app, LoadMessage::Rebuild);
    assert_eq!(app.load_generation, generation);
    assert!(app.phase.is_ready());
    Ok(())
}

#[test]
fn pack_failures_are_classified() {
    let mismatch = AppError::PackMismatch("other build".to_owned());
    let fetch = AppError::Fetch("offline".to_owned());
    let corrupt = AppError::InvalidData("bad pack".to_owned());
    assert_eq!(failure_kind(&mismatch), PackFailure::Mismatch);
    assert_eq!(failure_kind(&fetch), PackFailure::Retryable);
    assert_eq!(failure_kind(&corrupt), PackFailure::Permanent);
}

#[test]
fn a_failed_pack_shows_a_notice_and_is_not_requested_again() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    // Set directly: a locale message would start a real pack load.
    app.locale = Locale::KoKr;
    send(
        &mut app,
        LoadMessage::LanguagePackFetched {
            language: GameLanguage::Korean,
            result: Err(Arc::new(AppError::PackMismatch("build 6".to_owned()))),
        },
    );
    assert_eq!(app.overlay.notice, Some(Notice::LanguagePackMismatch));
    assert_eq!(
        app.packs.language_failure(GameLanguage::Korean),
        Some(PackFailure::Mismatch)
    );
    let _task = request_packs(&mut app);
    assert_eq!(app.packs.pending_language, None);
    Ok(())
}

#[test]
fn results_for_a_language_no_longer_wanted_are_dropped() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    app.locale = Locale::KoKr;
    send(
        &mut app,
        LoadMessage::LanguagePackFetched {
            language: GameLanguage::French,
            result: Err(Arc::new(AppError::Fetch("offline".to_owned()))),
        },
    );
    assert_eq!(app.overlay.notice, None);
    assert_eq!(app.packs.language_failure(GameLanguage::French), None);
    Ok(())
}

/// Delivers a font pack result.
fn font_result(app: &mut App, pack: FontPack, result: Result<(), AppError>) {
    send(
        app,
        LoadMessage::FontPackLoaded {
            pack,
            result: result.map_err(Arc::new),
        },
    );
}

#[test]
fn font_pack_results_update_the_fixed_bookkeeping() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    // Arabic needs a font pack and shows English game text, so asking for its packs starts no
    // language pack load. Set directly: a locale message would request the font at once.
    app.locale = Locale::Ar;
    let pack = FontPack::NotoSansArabic;
    assert_eq!(app.packs.font(pack), FontPackState::Idle);
    let _task = request_packs(&mut app);
    assert_eq!(app.packs.font(pack), FontPackState::Pending);

    // A network failure is worth another attempt on the next locale message.
    font_result(&mut app, pack, Err(AppError::Fetch("offline".to_owned())));
    assert_eq!(app.overlay.notice, Some(Notice::FontPack));
    assert_eq!(
        app.packs.font(pack),
        FontPackState::Failed(PackFailure::Retryable)
    );
    let _task = request_packs(&mut app);
    assert_eq!(app.packs.font(pack), FontPackState::Pending);

    // An empty or rejected file would fail again, so it is not requested a second time and
    // the notice the viewer dismissed does not come back.
    font_result(
        &mut app,
        pack,
        Err(AppError::InvalidData("empty".to_owned())),
    );
    assert_eq!(
        app.packs.font(pack),
        FontPackState::Failed(PackFailure::Permanent)
    );
    app.overlay.notice = None;
    let _task = request_packs(&mut app);
    assert_eq!(
        app.packs.font(pack),
        FontPackState::Failed(PackFailure::Permanent)
    );
    assert_eq!(app.overlay.notice, None);
    Ok(())
}

#[test]
fn a_registered_font_pack_stays_loaded() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    app.locale = Locale::Ar;
    let pack = FontPack::NotoSansArabic;
    app.overlay.notice = Some(Notice::FontPack);
    font_result(&mut app, pack, Ok(()));
    assert_eq!(app.packs.font(pack), FontPackState::Loaded);
    // The font the notice reported has loaded, so the notice goes with it.
    assert_eq!(app.overlay.notice, None);

    // Neither a second answer nor another request moves a loaded pack.
    font_result(&mut app, pack, Err(AppError::Fetch("offline".to_owned())));
    let _task = request_packs(&mut app);
    assert_eq!(app.packs.font(pack), FontPackState::Loaded);
    assert_eq!(app.overlay.notice, None);
    Ok(())
}
