//! The loading and error veils hold keyboard focus and keep surfaces closed.

use std::sync::Arc;

use super::fixture::app;
use crate::AppError;
use crate::app::context::Platform;
use crate::app::i18n::Locale;
use crate::app::layout::Drawer;
use crate::app::message::{KeyCommand, LoadMessage, Message, OverlayMessage};
use crate::app::state::{App, FocusRegion, LaunchPaths, Phase, Surface};
use crate::app::theme::PALETTE_DARK;
use crate::app::update::focus::surface_open;
use crate::app::update::update;

/// Sends one message and drops its task.
fn send(app: &mut App, message: Message) {
    let _task = update(app, message);
}

/// Desktop application whose first load failed.
fn failed() -> App {
    let mut app = App::new(
        Platform::Desktop,
        LaunchPaths::default(),
        Locale::EnUs,
        PALETTE_DARK,
    );
    let generation = app.load_generation;
    send(
        &mut app,
        Message::Load(LoadMessage::Finished {
            generation,
            result: Err(Arc::new(AppError::Worker)),
        }),
    );
    app
}

#[test]
fn a_veil_holds_focus_like_an_open_surface() -> Result<(), AppError> {
    let mut failed = failed();
    assert!(matches!(failed.phase, Phase::Failed(_)));
    assert!(surface_open(&failed));
    send(&mut failed, Message::Key(KeyCommand::NextRegion));
    assert_eq!(failed.focus.region, FocusRegion::Header);
    send(&mut failed, Message::Key(KeyCommand::PreviousRegion));
    assert_eq!(failed.focus.region, FocusRegion::Header);

    let loading = App::new(
        Platform::Browser,
        LaunchPaths::default(),
        Locale::EnUs,
        PALETTE_DARK,
    );
    assert!(surface_open(&loading));

    let ready = app(Platform::Desktop)?;
    assert!(!surface_open(&ready));
    Ok(())
}

#[test]
fn nothing_opens_beneath_a_veil() {
    let mut app = failed();
    send(
        &mut app,
        Message::WindowResized(iced::Size::new(400.0, 800.0)),
    );
    for message in [
        OverlayMessage::Open(Surface::About),
        OverlayMessage::Toggle(Surface::ColumnMenu),
        OverlayMessage::OpenDrawer(Drawer::Filters),
    ] {
        send(&mut app, Message::Overlay(message));
        assert_eq!(app.overlay.surface, None, "{message:?}");
        assert_eq!(app.panes.drawer, None, "{message:?}");
        assert_eq!(app.focus.return_to, None, "{message:?}");
    }
}
