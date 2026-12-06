//! Menus, dialogs, drawers, notices and links, with the opener bookkeeping that returns
//! keyboard focus when a surface closes. The drawer transitions here are the only code that
//! writes `PaneState::drawer` and the drawer animation.

use iced::Task;
use iced::time::Instant;
use iced::widget::{Id, operation};

use crate::app::ids;
use crate::app::layout::{Drawer, LayoutMode};
use crate::app::links;
use crate::app::message::{Message, OverlayMessage};
use crate::app::state::{App, DrawerPhase, Surface, drawer_animation};

/// Opens and closes menus, dialogs and drawers (recording the opener for focus return),
/// toggles licence texts, dismisses notices and opens links.
///
/// Nothing opens while the loading or error veil covers the window: every opener is beneath
/// the veil, so a request to open can only come from a control that should not be reachable.
pub(super) fn overlay(app: &mut App, message: OverlayMessage) -> Task<Message> {
    let covered = !app.phase.is_ready();
    match message {
        OverlayMessage::Open(_) | OverlayMessage::Toggle(_) | OverlayMessage::OpenDrawer(_)
            if covered =>
        {
            Task::none()
        }
        OverlayMessage::Open(surface) => open_surface(app, surface),
        OverlayMessage::Toggle(surface) => {
            if app.overlay.surface == Some(surface) {
                close_surface(app)
            } else {
                open_surface(app, surface)
            }
        }
        OverlayMessage::Close => close_topmost(app),
        OverlayMessage::OpenDrawer(drawer) => open_drawer(app, drawer),
        OverlayMessage::CloseDrawer => close_drawer(app),
        OverlayMessage::SetLicensesExpanded(expanded) => {
            app.overlay.licenses_expanded = expanded;
            Task::none()
        }
        OverlayMessage::DismissNotice => {
            app.overlay.notice = None;
            Task::none()
        }
        OverlayMessage::OpenLink(link) => {
            // A link that cannot be opened has no surface to report on; the button stays
            // available, so the user can try again.
            let _unopened = links::open(link);
            Task::none()
        }
    }
}

/// Opener of each surface, focused again when it closes.
fn opener(surface: Surface) -> Id {
    match surface {
        Surface::ColumnMenu => ids::COLUMNS_BUTTON,
        Surface::LanguageMenu => ids::LANGUAGE_BUTTON,
        Surface::AppearanceMenu => ids::APPEARANCE_BUTTON,
        Surface::About => ids::ABOUT_BUTTON,
    }
}

/// Opens one surface, replacing any other; desktop menus do not exist in the browser.
fn open_surface(app: &mut App, surface: Surface) -> Task<Message> {
    let desktop_only = matches!(surface, Surface::LanguageMenu | Surface::AppearanceMenu);
    if desktop_only && !app.platform.has_desktop_controls() {
        return Task::none();
    }
    if surface == Surface::About {
        app.overlay.licenses_expanded = false;
    }
    app.overlay.surface = Some(surface);
    app.focus.return_to = Some(opener(surface));
    Task::none()
}

/// Closes the open surface and focuses its opener.
fn close_surface(app: &mut App) -> Task<Message> {
    if app.overlay.surface.take().is_none() {
        return Task::none();
    }
    return_focus(app)
}

/// Closes the topmost surface: a menu or dialog above an open drawer.
pub(super) fn close_topmost(app: &mut App) -> Task<Message> {
    if app.overlay.surface.is_some() {
        close_surface(app)
    } else if app.drawer_phase().open().is_some() {
        close_drawer(app)
    } else {
        Task::none()
    }
}

/// Opens a narrow-layout drawer and starts its slide; ignored in the wide layout, where the
/// panes are docked.
pub(super) fn open_drawer(app: &mut App, drawer: Drawer) -> Task<Message> {
    if app.layout_mode != LayoutMode::Narrow {
        return Task::none();
    }
    // The subscription reads `appearance.now` to decide whether frames are needed, so the
    // clock moves to the start of the slide.
    let now = Instant::now();
    app.appearance.now = now;
    app.overlay.surface = None;
    app.panes.drawer = Some(drawer);
    app.overlay.drawer_motion.go_mut(true, now);
    app.focus.return_to = Some(match drawer {
        Drawer::Filters => ids::FILTERS_BUTTON,
        Drawer::Details => ids::DETAILS_BUTTON,
    });
    Task::none()
}

/// Closes the drawer from its Close button, its scrim or Escape, and focuses its opener.
fn close_drawer(app: &mut App) -> Task<Message> {
    if app.drawer_phase() == DrawerPhase::Closed {
        return Task::none();
    }
    begin_close(app);
    return_focus(app)
}

/// Starts the slide out. The drawer stays in `PaneState::drawer` until the slide ends, so the
/// view can draw it sliding out; without motion there is no slide and it goes at once.
fn begin_close(app: &mut App) {
    // The subscription reads `appearance.now` to decide whether frames are needed, so the
    // clock moves to the start of the slide.
    let now = Instant::now();
    app.appearance.now = now;
    app.overlay.drawer_motion.go_mut(false, now);
    if app.appearance.reduced_motion || !app.overlay.drawer_motion.is_animating(now) {
        finish_close(app);
    }
}

/// Ends a close: the drawer is no longer drawn.
fn finish_close(app: &mut App) {
    app.panes.drawer = None;
}

/// Ends a close whose slide has run out; called with the time of every animation frame.
pub(super) fn settle_drawer(app: &mut App, now: Instant) {
    let closing = matches!(app.drawer_phase(), DrawerPhase::Closing(_));
    if closing && !app.overlay.drawer_motion.is_animating(now) {
        finish_close(app);
    }
}

/// Rebuilds the drawer animation for a new motion setting, because an animation's duration is
/// fixed when it is built. An open drawer stays open; one caught sliding out is closed, since
/// the rebuilt animation rests at its target.
pub(super) fn retime_drawer(app: &mut App, reduced_motion: bool) {
    let open = app.drawer_phase().open().is_some();
    app.overlay.drawer_motion = drawer_animation(open, reduced_motion);
    if !open {
        finish_close(app);
    }
}

/// Removes the drawer without a slide, for a switch to the wide layout, where the panes are
/// docked. Its opener is not in the wide header, so no focus returns to it.
pub(super) fn dismiss_drawer(app: &mut App) {
    if app.drawer_phase() == DrawerPhase::Closed {
        return;
    }
    app.overlay.drawer_motion = drawer_animation(false, app.appearance.reduced_motion);
    finish_close(app);
    app.focus.return_to = None;
}

/// Whether the header search cannot take input: the loading or error veil is up, the About
/// dialog is open, or a drawer and its scrim are drawn over the header. That includes a drawer
/// that is sliding out, during which the browser's search field is still hidden.
pub(super) fn search_covered(app: &App) -> bool {
    !app.phase.is_ready()
        || app.overlay.surface == Some(Surface::About)
        || app.drawer_phase() != DrawerPhase::Closed
}

/// Focuses the recorded opener, if any.
fn return_focus(app: &mut App) -> Task<Message> {
    match app.focus.return_to.take() {
        Some(id) => operation::focus(id),
        None => Task::none(),
    }
}
