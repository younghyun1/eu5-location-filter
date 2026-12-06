//! Data load progress and results, desktop retry and rebuild, and language and font packs.

use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;

use super::packs;
use crate::AppError;
use crate::app::handoff::Handoff;
use crate::app::i18n::Text;
use crate::app::load::{self, LoadedData};
use crate::app::message::{LoadMessage, Message};
use crate::app::state::{App, LaunchPaths, LoadFailure, LoadProgress, Phase};

/// Handles loading messages. Stale generations are ignored. A finished load installs the data,
/// builds options, and requests the language and font packs of the current locale. Pack
/// failures set a notice and record the failure kind.
pub(super) fn load(app: &mut App, message: LoadMessage) -> Task<Message> {
    match message {
        LoadMessage::Painted => start_initial(app),
        LoadMessage::Progress {
            generation,
            stage,
            fraction,
        } => {
            // Progress belongs to the running load only: a report from an earlier generation,
            // or one that arrives after the load ended, must not bring the loading card back.
            if generation == app.load_generation && matches!(app.phase, Phase::Loading(_)) {
                app.phase = Phase::Loading(LoadProgress {
                    stage,
                    fraction: clamp_fraction(fraction),
                });
            }
            Task::none()
        }
        LoadMessage::Finished { generation, result } => finished(app, generation, result),
        LoadMessage::InstallPath(text) => {
            app.fields.install_path = text;
            Task::none()
        }
        LoadMessage::Retry => restart(app, false),
        LoadMessage::Rebuild => restart(app, true),
        LoadMessage::LanguagePackFetched { language, result } => {
            packs::fetched(app, language, result)
        }
        LoadMessage::LanguagePackValidated { language, result } => {
            packs::validated(app, language, result)
        }
        LoadMessage::FontPackLoaded { pack, result } => packs::font_loaded(app, pack, result),
    }
}

/// Starts the first load. The desktop calls this at boot. The browser waits for its first
/// painted frame, because its decode blocks the page's only thread, and it reports every frame
/// until the phase changes, so only the first report starts a load.
pub(crate) fn start_initial(app: &mut App) -> Task<Message> {
    if !matches!(app.phase, Phase::AwaitingPaint) {
        return Task::none();
    }
    let launch = app.launch.clone();
    begin(app, &launch, false)
}

/// Starts a load with a new generation, so anything the previous load still reports is
/// ignored.
fn begin(app: &mut App, launch: &LaunchPaths, force: bool) -> Task<Message> {
    app.load_generation = app.load_generation.wrapping_add(1);
    app.phase = Phase::Loading(LoadProgress {
        stage: if force {
            Text::LoadRebuild
        } else {
            Text::LoadStarting
        },
        fraction: 0.0,
    });
    load::start(launch, app.load_generation, force)
}

/// Desktop Retry and Rebuild from the error card. A typed installation directory overrides
/// the command-line one for this attempt only; an empty field falls back to it, as before.
fn restart(app: &mut App, force: bool) -> Task<Message> {
    if !app.platform.has_desktop_controls() || !matches!(app.phase, Phase::Failed(_)) {
        return Task::none();
    }
    let mut launch = app.launch.clone();
    let typed = app.fields.install_path.trim();
    if !typed.is_empty() {
        launch.game_dir = Some(PathBuf::from(typed));
    }
    begin(app, &launch, force)
}

/// Ends the running load: installs its data or shows its failure. A result of another
/// generation, or one that arrives when no load is running (the same message delivered a
/// second time), is ignored.
fn finished(
    app: &mut App,
    generation: u64,
    result: Result<Handoff<LoadedData>, Arc<AppError>>,
) -> Task<Message> {
    if generation != app.load_generation || !matches!(app.phase, Phase::Loading(_)) {
        return Task::none();
    }
    match result {
        Ok(handoff) => match handoff.take() {
            Some(data) => {
                app.install_data(data);
                // The option lists were built a moment ago and no pack is installed yet. The
                // dispatcher tries a queued view state after this, so the packs are requested
                // first and the view state can wait for the locale's language pack.
                let (packs, _text) = packs::request_packs(app);
                packs
            }
            // Only an install empties the slot, and an install also ends the load. An empty
            // slot while a load is running means the data is gone, so the load is shown as
            // failed instead of leaving the loading card up for good.
            None => {
                app.phase = Phase::Failed(LoadFailure {
                    error: Arc::new(AppError::Worker),
                });
                Task::none()
            }
        },
        Err(error) => {
            app.phase = Phase::Failed(LoadFailure { error });
            Task::none()
        }
    }
}

/// Progress for the bar: finite and within `0.0..=1.0`.
fn clamp_fraction(fraction: f32) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
