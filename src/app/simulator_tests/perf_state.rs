//! Local timings of state changes over the committed bundles: installing the dataset, building
//! the option lists, resolving the selected location of a view state, a search keystroke, a
//! locale change with and without a language pack, and the view-state report that follows
//! every message once a browser host is connected.
//!
//! Ignored by default. Run with `cargo test --lib perf -- --ignored --nocapture
//! --test-threads=1`. Each figure is one constructor or one `update` call, without `view`.

use std::hint::black_box;
use std::time::{Duration, Instant};

use super::perf::{QUERIES, SAMPLES, summary};
use crate::AppError;
use crate::app::context::Platform;
use crate::app::handoff::Handoff;
use crate::app::i18n::Locale;
use crate::app::load::{prepare, validate_pack_bytes};
use crate::app::message::{FilterMessage, LoadMessage, Message, SettingsMessage};
use crate::app::state::App;
use crate::app::theme::PALETTE_DARK;
use crate::app::update::update;
use crate::app::view_model::view_state::{decode, resolve};
use crate::app::view_model::{FacetId, FacetOptions, FacetSymbols};
use crate::lang_pack::GameLanguage;

/// Samples of the phases that decode the bundles or a language pack first.
const SLOW_SAMPLES: usize = 11;
/// Provinces selected for the report timing: enough to pass the view-state length limit, which
/// is the most the encoder ever does for one report.
const SELECTED_PROVINCES: u32 = 300;

/// A ready application over the committed bundles.
fn real_app(platform: Platform) -> Result<App, AppError> {
    let (dataset, index) = crate::embedded::load()?;
    let data = prepare(dataset, Some(index))?;
    Ok(App::with_data(platform, Locale::EnUs, PALETTE_DARK, data))
}

/// Applies one message and drops its task.
fn send(app: &mut App, message: Message) {
    let _task = update(app, message);
}

/// Applies one message and returns how long `update` took.
fn timed(app: &mut App, message: Message) -> Duration {
    let started = Instant::now();
    send(app, message);
    started.elapsed()
}

fn median(samples: &[Duration]) -> Duration {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    sorted.get(sorted.len() / 2).copied().unwrap_or_default()
}

fn missing_data() -> AppError {
    AppError::InvalidData("no dataset is installed".to_owned())
}

#[test]
#[ignore = "local state-change timings over the committed bundles"]
fn measures_state_updates() -> Result<(), AppError> {
    installs()?;
    let mut app = real_app(Platform::Desktop)?;
    option_builds(&app)?;
    selections(&app)?;
    let search = searches(&mut app);
    locale_changes(&mut app);
    pack_changes(&mut app)?;
    reports(search)
}

/// Installing a decoded dataset: option lists and the first result set, on the thread that
/// draws the interface.
fn installs() -> Result<(), AppError> {
    let mut samples = Vec::with_capacity(SLOW_SAMPLES);
    for _ in 0..SLOW_SAMPLES {
        let (dataset, index) = crate::embedded::load()?;
        let data = prepare(dataset, Some(index))?;
        let started = Instant::now();
        let app = App::with_data(Platform::Desktop, Locale::EnUs, PALETTE_DARK, data);
        samples.push(started.elapsed());
        drop(black_box(app));
    }
    summary("install a decoded dataset", samples);
    Ok(())
}

/// Collecting the symbols each facet uses, once per dataset, and building every option list
/// from them, which each locale and game-language change repeats.
fn option_builds(app: &App) -> Result<(), AppError> {
    let Some(data) = app.data() else {
        return Err(missing_data());
    };
    let mut collects = Vec::with_capacity(SAMPLES);
    let mut samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let started = Instant::now();
        let symbols = FacetSymbols::collect(&data.dataset);
        collects.push(started.elapsed());
        drop(black_box(symbols));
        let started = Instant::now();
        let options = FacetOptions::build(data.engine.labels(), Locale::EnUs, &data.facet_symbols);
        samples.push(started.elapsed());
        drop(black_box(options));
    }
    summary("collect the symbols of every facet", collects);
    summary("build every option list", samples);
    Ok(())
}

/// Resolving a view state that selects the last location, the longest search for a key. The
/// host sends at most one view state per page load.
fn selections(app: &App) -> Result<(), AppError> {
    let Some(data) = app.data() else {
        return Err(missing_data());
    };
    let key = data
        .dataset
        .stored
        .locations
        .last()
        .and_then(|record| data.dataset.symbol(record.key));
    let raw = match key.map(|key| decode(&format!("s1~l.{key}"))) {
        Some(Ok(raw)) => raw,
        Some(Err(_)) | None => {
            return Err(AppError::InvalidData(
                "the last location key is not plain view-state text".to_owned(),
            ));
        }
    };
    let mut samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let started = Instant::now();
        let view = resolve(&raw, &data.options, &data.dataset);
        samples.push(started.elapsed());
        assert!(view.selected.is_some());
    }
    summary("resolve a view state selecting the last location", samples);
    Ok(())
}

/// One search keystroke; returns the median, which the report timing is compared with.
fn searches(app: &mut App) -> Duration {
    let mut samples = Vec::with_capacity(SAMPLES);
    for index in 0..SAMPLES {
        let query = QUERIES[index % QUERIES.len()].to_owned();
        samples.push(timed(app, Message::Filter(FilterMessage::Search(query))));
    }
    send(app, Message::Filter(FilterMessage::Search(String::new())));
    let middle = median(&samples);
    summary("update(search)", samples);
    middle
}

/// A locale change between two locales that both show English game text, so only the catalog
/// labels change.
fn locale_changes(app: &mut App) {
    let mut samples = Vec::with_capacity(SAMPLES);
    for index in 0..SAMPLES {
        let locale = if index % 2 == 0 {
            Locale::ItIt
        } else {
            Locale::EnUs
        };
        samples.push(timed(
            app,
            Message::Settings(SettingsMessage::Locale(locale)),
        ));
    }
    summary("update(locale), English game text on both sides", samples);
}

/// Installing the Korean pack, then leaving it for a locale with English game text. The pack
/// is decoded and validated outside the timed calls, as the desktop does on a worker thread.
fn pack_changes(app: &mut App) -> Result<(), AppError> {
    let language = GameLanguage::Korean;
    let Some(bytes) = crate::embedded::language_pack(language) else {
        return Err(AppError::InvalidData(
            "no Korean pack is embedded".to_owned(),
        ));
    };
    let mut installs = Vec::with_capacity(SLOW_SAMPLES);
    let mut leaves = Vec::with_capacity(SLOW_SAMPLES);
    for _ in 0..SLOW_SAMPLES {
        let pack = match app.data() {
            Some(data) => validate_pack_bytes(bytes, &data.dataset, language)?,
            None => return Err(missing_data()),
        };
        // Set directly: a locale message would start a second pack load on a worker thread.
        app.locale = Locale::KoKr;
        app.packs.pending_language = Some(language);
        installs.push(timed(
            app,
            Message::Load(LoadMessage::LanguagePackValidated {
                language,
                result: Ok(Handoff::new(pack)),
            }),
        ));
        let active = app.data().map(|data| data.engine.active_language());
        assert_eq!(active, Some(language));
        leaves.push(timed(
            app,
            Message::Settings(SettingsMessage::Locale(Locale::EnUs)),
        ));
        let active = app.data().map(|data| data.engine.active_language());
        assert_eq!(active, Some(GameLanguage::English));
    }
    summary("update(language pack validated), Korean", installs);
    summary("update(locale), ko-KR to en-US", leaves);
    Ok(())
}

/// The view-state report after a message that changes nothing, with and without a connected
/// host, against the median of a whole search update.
fn reports(search: Duration) -> Result<(), AppError> {
    let mut app = real_app(Platform::Browser)?;
    let provinces: Vec<_> = match app.data() {
        Some(data) => {
            let list = data.options.get(FacetId::Province);
            (0..SELECTED_PROVINCES)
                .filter_map(|index| list.value(index))
                .collect()
        }
        None => return Err(missing_data()),
    };
    eprintln!("provinces selected: {}", provinces.len());
    for value in provinces {
        send(
            &mut app,
            Message::Filter(FilterMessage::Toggle {
                facet: FacetId::Province,
                value,
                selected: true,
            }),
        );
    }
    // Samples alternate, so both are measured under the same conditions.
    let mut frames = [Vec::with_capacity(SAMPLES), Vec::with_capacity(SAMPLES)];
    for index in 0..2 * SAMPLES {
        let connected = index % 2 == 1;
        app.host.connected = connected;
        let now = app.appearance.now;
        let elapsed = timed(&mut app, Message::Frame(now));
        if let Some(samples) = frames.get_mut(usize::from(connected)) {
            samples.push(elapsed);
        }
    }
    let [without, with] = frames;
    eprintln!(
        "view-state report: {:?} per message, against {search:?} for a search update",
        median(&with).saturating_sub(median(&without)),
    );
    summary("update(frame), no host", without);
    summary("update(frame), host connected", with);
    Ok(())
}
