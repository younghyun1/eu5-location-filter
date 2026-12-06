//! Host snapshot, view-state queueing, reporting and search overlay tests.

use std::sync::Arc;

use iced::Rectangle;

use super::fixture::{LAND, app, korean_pack, loaded, loading};
use crate::AppError;
use crate::app::context::Platform;
use crate::app::handoff::Handoff;
use crate::app::i18n::Locale;
use crate::app::message::{HostMessage, HostSnapshot, LoadMessage, Message};
use crate::app::state::{App, LaunchPaths, Notice, Surface};
use crate::app::theme::{PALETTE_DARK, PALETTE_LIGHT};
use crate::app::update::host::{canonical_view_state, search_overlay_bounds};
use crate::app::update::update;
use crate::app::view_model::view_state::escape_into;
use crate::lang_pack::GameLanguage;

/// Browser application before any data.
fn booting() -> App {
    App::new(
        Platform::Browser,
        LaunchPaths::default(),
        Locale::EnUs,
        PALETTE_DARK,
    )
}

/// A snapshot as the first host message produces it.
fn first_message(view_state: Option<&str>) -> HostSnapshot {
    HostSnapshot {
        palette: Some(PALETTE_LIGHT),
        locale: Some(Locale::EnUs),
        reduced_motion: Some(true),
        view_state: view_state.map(str::to_owned),
        connected: true,
        search_text: None,
    }
}

/// Sends one host snapshot and drops its task.
fn send(app: &mut App, snapshot: HostSnapshot) {
    let _task = update(app, Message::Host(HostMessage::Update(snapshot)));
}

#[test]
fn a_view_state_waits_for_data_and_blocks_reporting() {
    let mut app = booting();
    send(&mut app, first_message(Some("s1~q.river")));
    assert!(app.host.connected);
    assert_eq!(app.host.pending_view_state.as_deref(), Some("s1~q.river"));
    assert_eq!(app.appearance.fade.target(), PALETTE_LIGHT);
    // Reduced motion applies the palette without a fade.
    assert_eq!(app.appearance.palette, PALETTE_LIGHT);
    assert_eq!(canonical_view_state(&app), None);
    assert_eq!(app.host.last_reported, None);
}

#[test]
fn reporting_starts_when_connected_and_ready() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    assert_eq!(canonical_view_state(&app), None);
    send(&mut app, first_message(None));
    let reported = app.host.last_reported.clone();
    assert!(
        reported
            .as_deref()
            .is_some_and(|state| state.starts_with("s1"))
    );
    assert_eq!(canonical_view_state(&app), reported);
    Ok(())
}

#[test]
fn a_pending_view_state_is_consumed_once_data_is_ready() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    send(&mut app, first_message(Some("s1")));
    assert_eq!(app.host.pending_view_state, None);
    assert!(app.filters.search.is_empty());
    Ok(())
}

#[test]
fn the_first_host_palette_applies_at_once_and_later_ones_fade() {
    let mut app = booting();
    send(
        &mut app,
        HostSnapshot {
            reduced_motion: Some(false),
            ..first_message(None)
        },
    );
    assert!(app.host.connected);
    // With motion on, the first palette is still drawn in full and no fade runs.
    assert!(!app.appearance.reduced_motion);
    assert_eq!(app.appearance.palette, PALETTE_LIGHT);
    assert_eq!(app.appearance.fade.target(), PALETTE_LIGHT);
    assert!(!app.appearance.fade.is_animating(app.appearance.now));

    // A later palette is a theme change: the mix starts from what is on screen.
    send(
        &mut app,
        HostSnapshot {
            palette: Some(PALETTE_DARK),
            connected: true,
            ..HostSnapshot::default()
        },
    );
    assert_eq!(app.appearance.fade.target(), PALETTE_DARK);
    assert!(app.appearance.fade.is_animating(app.appearance.now));
    assert_eq!(app.appearance.palette, PALETTE_LIGHT);
}

/// A ready ko-KR application whose Korean pack is still loading. Both are set directly,
/// because a locale message would start a real pack load.
fn awaiting_korean() -> Result<App, AppError> {
    let mut app = app(Platform::Browser)?;
    app.locale = Locale::KoKr;
    app.packs.pending_language = Some(GameLanguage::Korean);
    Ok(app)
}

/// The first host message of a ko-KR page whose address carries `view_state`.
pub(super) fn korean_message(view_state: &str) -> HostSnapshot {
    HostSnapshot {
        locale: Some(Locale::KoKr),
        ..first_message(Some(view_state))
    }
}

/// A view state that searches for `query` and selects `stockholm`.
pub(super) fn search_and_select(query: &str) -> String {
    let mut text = String::from("s1~q.");
    escape_into(&mut text, query);
    text.push_str("~l.stockholm");
    text
}

#[test]
fn a_localized_view_state_waits_for_the_language_pack() -> Result<(), AppError> {
    let mut app = awaiting_korean()?;
    // The search matches the Korean name only, so it finds nothing in the English text.
    let link = search_and_select("스톡");
    send(&mut app, korean_message(&link));
    assert_eq!(app.host.pending_view_state.as_deref(), Some(link.as_str()));
    assert!(app.filters.search.is_empty());
    // Nothing is reported while it waits, so the parent keeps the link in its address.
    assert_eq!(canonical_view_state(&app), None);
    assert_eq!(app.host.last_reported, None);

    let _task = update(
        &mut app,
        Message::Load(LoadMessage::LanguagePackValidated {
            language: GameLanguage::Korean,
            result: Ok(Handoff::new(korean_pack()?)),
        }),
    );
    assert_eq!(app.host.pending_view_state, None);
    assert_eq!(app.filters.search, "스톡");
    assert_eq!(app.selection, Some(LAND));
    let reported = app.host.last_reported.clone();
    assert_eq!(reported.as_deref(), Some(link.as_str()));
    assert_eq!(canonical_view_state(&app), reported);
    Ok(())
}

#[test]
fn a_failed_language_pack_releases_the_view_state_in_english() -> Result<(), AppError> {
    let mut app = awaiting_korean()?;
    let link = search_and_select("stock");
    send(&mut app, korean_message(&link));
    assert_eq!(app.host.pending_view_state.as_deref(), Some(link.as_str()));

    let _task = update(
        &mut app,
        Message::Load(LoadMessage::LanguagePackFetched {
            language: GameLanguage::Korean,
            result: Err(Arc::new(AppError::Fetch("offline".to_owned()))),
        }),
    );
    assert_eq!(app.overlay.notice, Some(Notice::LanguagePack));
    assert_eq!(app.host.pending_view_state, None);
    assert_eq!(app.filters.search, "stock");
    assert_eq!(app.selection, Some(LAND));
    assert_eq!(app.host.last_reported.as_deref(), Some(link.as_str()));
    Ok(())
}

#[test]
fn a_locale_change_releases_a_waiting_view_state() -> Result<(), AppError> {
    let mut app = awaiting_korean()?;
    let link = search_and_select("stock");
    send(&mut app, korean_message(&link));
    assert!(app.host.pending_view_state.is_some());
    // The viewer switches the site to a language with English game text; the Korean pack is
    // still marked as loading, but the locale no longer wants it.
    send(
        &mut app,
        HostSnapshot {
            locale: Some(Locale::EnUs),
            connected: true,
            ..HostSnapshot::default()
        },
    );
    assert_eq!(app.packs.pending_language, Some(GameLanguage::Korean));
    assert_eq!(app.host.pending_view_state, None);
    assert_eq!(app.selection, Some(LAND));
    assert_eq!(app.host.last_reported.as_deref(), Some(link.as_str()));
    Ok(())
}

#[test]
fn a_view_state_queued_before_the_data_applies_when_it_arrives() -> Result<(), AppError> {
    let mut app = loading(Platform::Browser);
    let link = search_and_select("stock");
    send(&mut app, first_message(Some(&link)));
    assert_eq!(app.host.pending_view_state.as_deref(), Some(link.as_str()));
    let generation = app.load_generation;
    let _task = update(
        &mut app,
        Message::Load(LoadMessage::Finished {
            generation,
            result: Ok(Handoff::new(loaded()?)),
        }),
    );
    assert_eq!(app.host.pending_view_state, None);
    assert_eq!(app.selection, Some(LAND));
    assert_eq!(app.host.last_reported.as_deref(), Some(link.as_str()));
    Ok(())
}

#[test]
fn a_search_typed_with_a_view_state_is_applied_on_top_of_it() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    send(
        &mut app,
        HostSnapshot {
            search_text: Some("alp".to_owned()),
            ..first_message(Some("s1~q.stock~k."))
        },
    );
    // The view state replaced the filters first, then the newer typed search replaced its
    // search and kept the rest of it.
    assert_eq!(app.filters.search, "alp");
    assert!(app.filters.kinds.is_empty());
    Ok(())
}

#[test]
fn host_search_text_applies_like_typed_search() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    send(
        &mut app,
        HostSnapshot {
            search_text: Some("stock".to_owned()),
            ..HostSnapshot::default()
        },
    );
    assert_eq!(app.filters.search, "stock");
    assert!(!app.host.connected);
    Ok(())
}

#[test]
fn the_search_overlay_hides_under_modal_surfaces() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    assert_eq!(search_overlay_bounds(&app), None);
    let bounds = Rectangle::new(iced::Point::new(10.0, 8.0), iced::Size::new(300.0, 36.0));
    let _task = update(&mut app, Message::Host(HostMessage::SearchAnchor(bounds)));
    assert_eq!(search_overlay_bounds(&app), Some(bounds));
    let broken = Rectangle::new(iced::Point::new(f32::NAN, 8.0), iced::Size::new(1.0, 1.0));
    let _task = update(&mut app, Message::Host(HostMessage::SearchAnchor(broken)));
    assert_eq!(app.host.search_anchor, Some(bounds));
    app.overlay.surface = Some(Surface::About);
    assert_eq!(search_overlay_bounds(&app), None);
    app.overlay.surface = Some(Surface::ColumnMenu);
    assert_eq!(search_overlay_bounds(&app), Some(bounds));
    let mut loading = booting();
    loading.host.search_anchor = Some(bounds);
    assert_eq!(search_overlay_bounds(&loading), None);
    Ok(())
}
