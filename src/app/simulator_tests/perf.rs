//! Local timings of the interface over the committed bundles: filter updates, view
//! construction with layout, scroll event handling, the draw pass, and a full offscreen frame,
//! left to right and right to left.
//!
//! Ignored by default. Run with the optimized profile for meaningful numbers:
//! `cargo test --release --lib perf -- --ignored --nocapture --test-threads=1`. The frame time
//! includes offscreen rendering and pixel readback, so it is an upper bound on a displayed frame.

use std::hint::black_box;
use std::time::{Duration, Instant};

use iced::mouse::{self, ScrollDelta};
use iced::{Event, Point, Size, window};
use iced_test::Simulator;
use iced_test::core::renderer::{Headless, Style};
use iced_test::core::{clipboard, theme::Base};
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::user_interface::{Cache, UserInterface};

use super::harness::{Harness, ui_error};
use super::screens::settings;
use crate::AppError;
use crate::app::context::Platform;
use crate::app::headless;
use crate::app::i18n::Locale;
use crate::app::load::prepare;
use crate::app::message::{FilterMessage, Message};
use crate::app::state::App;
use crate::app::theme::PALETTE_DARK;
use crate::app::view::{theme, view};
use crate::app::widget::measure_probe;

/// Samples per timed phase.
pub(super) const SAMPLES: usize = 101;
/// Search prefixes typed one after another, short and long, common and rare.
pub(super) const QUERIES: [&str; 10] = [
    "a", "ab", "sto", "stock", "new", "saint", "", "ki", "kiev", "x",
];
/// A point over the grid body at 1440 by 900 in both directions.
const OVER_GRID: Point = Point::new(760.0, 520.0);

pub(super) fn summary(label: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let median = samples.get(samples.len() / 2).copied().unwrap_or_default();
    let p95 = samples
        .get(samples.len() * 95 / 100)
        .copied()
        .unwrap_or_default();
    eprintln!(
        "{label}: median={median:?}, p95={p95:?}, samples={}",
        samples.len()
    );
}

fn real_app(locale: Locale) -> Result<Harness, AppError> {
    let (dataset, index) = crate::embedded::load()?;
    let data = prepare(dataset, Some(index))?;
    let app = App::with_data(Platform::Desktop, locale, PALETTE_DARK, data);
    Ok(Harness::from_app(app, Size::new(1440.0, 900.0)))
}

/// A headless renderer with every embedded face and script pack loaded, so each locale is
/// shaped in its real font.
fn renderer() -> Result<iced::Renderer, AppError> {
    let settings = settings();
    let created = headless::serialized(|| {
        block_on(<iced::Renderer as Headless>::new(
            crate::app::theme::SANS,
            settings.default_text_size,
            None,
        ))
    });
    let Some(renderer) = created else {
        return Err(AppError::Ui("no headless renderer is available".to_owned()));
    };
    // Fonts live in one font system shared by every renderer of the process.
    match iced_test::renderer::graphics::text::font_system().write() {
        Ok(mut fonts) => {
            for font in settings.fonts {
                fonts.load_font(font);
            }
        }
        Err(_poisoned) => return Err(AppError::Ui("the font system is poisoned".to_owned())),
    }
    Ok(renderer)
}

fn wheel_step() -> Event {
    Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Lines { x: 0.0, y: -3.0 },
    })
}

#[test]
#[ignore = "local interface timings over the committed bundles"]
fn measures_interface_phases() -> Result<(), AppError> {
    let mut harness = real_app(Locale::EnUs)?;
    eprintln!("rows in the default result: {}", harness.results()?.len());

    // Keystroke to updated state: one update per typed prefix, including the filter query,
    // selection preservation and option bookkeeping.
    let mut updates = Vec::with_capacity(SAMPLES);
    for index in 0..SAMPLES {
        let query = QUERIES[index % QUERIES.len()].to_owned();
        let started = Instant::now();
        harness.send(Message::Filter(FilterMessage::Search(query)));
        updates.push(started.elapsed());
    }
    summary("update(search)", updates);
    harness.send(Message::Filter(FilterMessage::Search(String::new())));

    // What iced does after every message that reaches `update`: build the view, diff it
    // against the previous tree and lay it out. One renderer is reused, as in the running
    // application; the first build is excluded because it has no cache to diff against.
    let mut renderer = renderer()?;
    let size = harness.app.viewport;
    let mut cache = UserInterface::build(view(&harness.app), size, Cache::default(), &mut renderer)
        .into_cache();
    let mut views = Vec::with_capacity(SAMPLES);
    let mut rebuilds = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let started = Instant::now();
        let element = view(&harness.app);
        views.push(started.elapsed());
        let interface = UserInterface::build(element, size, cache, &mut renderer);
        rebuilds.push(started.elapsed());
        cache = interface.into_cache();
    }
    drop(cache);
    summary("view()", views);
    summary("view() + diff + layout", rebuilds);

    // Wheel scrolling over the grid: event handling only, on one built interface.
    let mut ui: Simulator<'_, Message> = headless::serialized(|| {
        Simulator::with_size(settings(), harness.app.viewport, view(&harness.app))
    });
    ui.point_at(OVER_GRID);
    let mut scrolls = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let started = Instant::now();
        let _ = black_box(ui.simulate([wheel_step()]));
        scrolls.push(started.elapsed());
    }
    summary("scroll event", scrolls);
    drop(ui);

    frames(&harness, &mut renderer, "en-US")?;
    // Arabic lays out right to left and measures its right-aligned Arabic labels, which
    // left-to-right locales never do.
    frames(&real_app(Locale::Ar)?, &mut renderer, "ar")
}

/// Draw passes and full offscreen frames after each wheel step. Samples alternate between the
/// label width memo switched off and on, so both are measured under the same conditions.
fn frames(harness: &Harness, renderer: &mut iced::Renderer, locale: &str) -> Result<(), AppError> {
    let palette_theme = theme(&harness.app);
    let style = Style {
        text_color: palette_theme.base().text_color,
    };
    let cursor = mouse::Cursor::Available(OVER_GRID);
    let redraw = Event::Window(window::Event::RedrawRequested(Instant::now()));
    let mut messages = Vec::new();

    // The draw pass alone: every widget's `draw`, which is where labels are measured; the
    // renderer shapes and rasterizes the queued text later, outside this figure.
    let size = harness.app.viewport;
    let mut interface = UserInterface::build(view(&harness.app), size, Cache::default(), renderer);
    let mut draws = [Vec::with_capacity(SAMPLES), Vec::with_capacity(SAMPLES)];
    let mut measured = [0_usize; 2];
    for index in 0..2 * SAMPLES {
        let memo_on = index % 2 == 1;
        let _ = interface.update(
            &[wheel_step(), redraw.clone()],
            cursor,
            renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        measure_probe::set_bypass(!memo_on);
        let shaped = measure_probe::measured();
        let started = Instant::now();
        interface.draw(renderer, &palette_theme, &style, cursor);
        let elapsed = started.elapsed();
        measure_probe::set_bypass(false);
        if let (Some(samples), Some(count)) = (
            draws.get_mut(usize::from(memo_on)),
            measured.get_mut(usize::from(memo_on)),
        ) {
            samples.push(elapsed);
            *count += measure_probe::measured() - shaped;
        }
    }
    drop(interface);
    let [without, with] = draws;
    let [shaped_without, shaped_with] = measured;
    eprintln!(
        "{locale}: labels measured per draw: {:.1} without the memo, {:.1} with it",
        shaped_without as f64 / SAMPLES as f64,
        shaped_with as f64 / SAMPLES as f64,
    );
    summary(&format!("{locale}: draw pass, no width memo"), without);
    summary(&format!("{locale}: draw pass, width memo"), with);

    // A full offscreen frame after each scroll step: draw, render and read back.
    let mut ui: Simulator<'_, Message> = headless::serialized(|| {
        Simulator::with_size(settings(), harness.app.viewport, view(&harness.app))
    });
    ui.point_at(OVER_GRID);
    let mut frames = [Vec::with_capacity(31), Vec::with_capacity(31)];
    for index in 0..62 {
        let memo_on = index % 2 == 1;
        let _ = ui.simulate([wheel_step()]);
        measure_probe::set_bypass(!memo_on);
        let started = Instant::now();
        let snapshot = ui.snapshot(&palette_theme).map_err(ui_error)?;
        let elapsed = started.elapsed();
        measure_probe::set_bypass(false);
        if let Some(samples) = frames.get_mut(usize::from(memo_on)) {
            samples.push(elapsed);
        }
        drop(black_box(snapshot));
    }
    let [without, with] = frames;
    summary(
        &format!("{locale}: offscreen frame (draw + render + readback, 2x scale), no width memo"),
        without,
    );
    summary(
        &format!("{locale}: offscreen frame (draw + render + readback, 2x scale), width memo"),
        with,
    );
    Ok(())
}
