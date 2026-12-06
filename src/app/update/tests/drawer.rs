//! The drawer's phases, and the one test of whether the header search is covered that Ctrl+F
//! and the browser's search field share.

use iced::time::Duration;
use iced::{Point, Rectangle, Size};

use super::fixture::{app, loading};
use crate::AppError;
use crate::app::context::Platform;
use crate::app::layout::Drawer;
use crate::app::message::{HostMessage, KeyCommand, Message, OverlayMessage, SettingsMessage};
use crate::app::state::{App, DrawerPhase, FocusRegion, Surface};
use crate::app::update::host::search_overlay_bounds;
use crate::app::update::surfaces::search_covered;
use crate::app::update::update;

/// Sends one message and drops its task.
fn send(app: &mut App, message: Message) {
    let _task = update(app, message);
}

/// A ready application in the narrow layout.
fn narrow(platform: Platform) -> Result<App, AppError> {
    let mut app = app(platform)?;
    send(&mut app, Message::WindowResized(Size::new(400.0, 800.0)));
    Ok(app)
}

fn open(app: &mut App, drawer: Drawer) {
    send(app, Message::Overlay(OverlayMessage::OpenDrawer(drawer)));
}

fn close(app: &mut App) {
    send(app, Message::Overlay(OverlayMessage::CloseDrawer));
}

/// Delivers a frame one second on, which is past the end of any slide.
fn settle(app: &mut App) {
    let later = app.appearance.now + Duration::from_secs(1);
    send(app, Message::Frame(later));
}

#[test]
fn a_drawer_opens_slides_out_and_closes() -> Result<(), AppError> {
    let mut app = narrow(Platform::Browser)?;
    assert_eq!(app.drawer_phase(), DrawerPhase::Closed);
    open(&mut app, Drawer::Filters);
    // Open from the start of the slide in, not only once it has settled.
    assert_eq!(app.drawer_phase(), DrawerPhase::Open(Drawer::Filters));
    settle(&mut app);
    assert_eq!(app.drawer_phase(), DrawerPhase::Open(Drawer::Filters));

    close(&mut app);
    assert_eq!(app.drawer_phase(), DrawerPhase::Closing(Drawer::Filters));
    assert_eq!(app.drawer_phase().open(), None);
    settle(&mut app);
    assert_eq!(app.drawer_phase(), DrawerPhase::Closed);
    Ok(())
}

#[test]
fn a_closing_drawer_can_be_replaced_or_dismissed() -> Result<(), AppError> {
    let mut app = narrow(Platform::Browser)?;
    open(&mut app, Drawer::Filters);
    settle(&mut app);
    close(&mut app);
    // Opening the other drawer during the slide out takes over.
    open(&mut app, Drawer::Details);
    assert_eq!(app.drawer_phase(), DrawerPhase::Open(Drawer::Details));

    close(&mut app);
    assert_eq!(app.drawer_phase(), DrawerPhase::Closing(Drawer::Details));
    // The wide layout docks the panes, so a drawer caught sliding out goes at once.
    send(&mut app, Message::WindowResized(Size::new(1200.0, 800.0)));
    assert_eq!(app.drawer_phase(), DrawerPhase::Closed);
    Ok(())
}

#[test]
fn without_motion_there_is_no_closing_phase() -> Result<(), AppError> {
    let mut app = narrow(Platform::Desktop)?;
    send(&mut app, Message::Settings(SettingsMessage::Motion(false)));
    open(&mut app, Drawer::Details);
    assert_eq!(app.drawer_phase(), DrawerPhase::Open(Drawer::Details));
    close(&mut app);
    assert_eq!(app.drawer_phase(), DrawerPhase::Closed);
    Ok(())
}

#[test]
fn a_motion_change_keeps_an_open_drawer_and_ends_a_closing_one() -> Result<(), AppError> {
    let mut app = narrow(Platform::Desktop)?;
    open(&mut app, Drawer::Filters);
    send(&mut app, Message::Settings(SettingsMessage::Motion(false)));
    assert_eq!(app.drawer_phase(), DrawerPhase::Open(Drawer::Filters));
    send(&mut app, Message::Settings(SettingsMessage::Motion(true)));
    assert_eq!(app.drawer_phase(), DrawerPhase::Open(Drawer::Filters));

    settle(&mut app);
    close(&mut app);
    assert_eq!(app.drawer_phase(), DrawerPhase::Closing(Drawer::Filters));
    send(&mut app, Message::Settings(SettingsMessage::Motion(false)));
    assert_eq!(app.drawer_phase(), DrawerPhase::Closed);
    Ok(())
}

#[test]
fn the_search_field_is_hidden_exactly_while_the_search_is_covered() -> Result<(), AppError> {
    let bounds = Rectangle::new(Point::new(10.0, 8.0), Size::new(300.0, 36.0));
    let anchored = |app: &mut App| {
        send(app, Message::Host(HostMessage::SearchAnchor(bounds)));
    };
    let agree = |app: &App, covered: bool, what: &str| {
        assert_eq!(search_covered(app), covered, "{what}");
        assert_eq!(search_overlay_bounds(app).is_none(), covered, "{what}");
    };

    let mut app = narrow(Platform::Browser)?;
    anchored(&mut app);
    agree(&app, false, "ready");
    app.overlay.surface = Some(Surface::ColumnMenu);
    agree(&app, false, "a menu is not modal");
    app.overlay.surface = Some(Surface::About);
    agree(&app, true, "About dialog");
    app.overlay.surface = None;

    open(&mut app, Drawer::Filters);
    agree(&app, true, "open drawer");
    settle(&mut app);
    close(&mut app);
    agree(&app, true, "drawer sliding out");
    settle(&mut app);
    agree(&app, false, "drawer closed");

    let mut veiled = loading(Platform::Browser);
    anchored(&mut veiled);
    agree(&veiled, true, "loading veil");
    Ok(())
}

#[test]
fn search_focus_is_ignored_while_a_drawer_slides_out() -> Result<(), AppError> {
    let mut app = narrow(Platform::Browser)?;
    open(&mut app, Drawer::Filters);
    settle(&mut app);
    close(&mut app);
    assert_eq!(app.drawer_phase(), DrawerPhase::Closing(Drawer::Filters));
    // An open menu shows whether the key was taken: focusing the search closes it.
    app.overlay.surface = Some(Surface::ColumnMenu);
    app.focus.region = FocusRegion::Grid;
    send(&mut app, Message::Key(KeyCommand::FocusSearch));
    assert_eq!(app.overlay.surface, Some(Surface::ColumnMenu));
    assert_eq!(app.focus.region, FocusRegion::Grid);

    settle(&mut app);
    send(&mut app, Message::Key(KeyCommand::FocusSearch));
    assert_eq!(app.overlay.surface, None);
    assert_eq!(app.focus.region, FocusRegion::Header);
    Ok(())
}
