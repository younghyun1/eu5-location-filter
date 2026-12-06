//! Touch across layers: a finger whose lift a layer above the grid captured, delivered through
//! the real view tree, which keeps its widget state between events as the running application
//! does.

use iced::mouse::{self, Button, Cursor};
use iced::touch::{self, Finger};
use iced::{Event, Point};

use super::harness::{Harness, Kept, NARROW, ui_error};
use super::selectors::grid_text;
use crate::AppError;
use crate::app::i18n::{Locale, Text, t};
use crate::app::message::{GridMessage, Message};
use crate::app::state::{App, Notice};
use crate::app::widget::ReleaseFinger;

/// Whether `messages` select a location in the grid.
fn selects(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|message| matches!(message, Message::Grid(GridMessage::Select { .. })))
}

/// One finger event at `position`, with the cursor there as the window places it.
fn finger(kept: &mut Kept, app: &App, event: touch::Event, at: Point) -> Vec<Message> {
    kept.update(app, &[Event::Touch(event)], Cursor::Available(at))
}

/// A left click at `at`.
fn click(kept: &mut Kept, app: &App, at: Point) -> Vec<Message> {
    let events = [
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(mouse::Event::ButtonPressed(Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
    ];
    kept.update(app, &events, Cursor::Available(at))
}

#[test]
fn a_lift_the_notice_bar_captured_does_not_leave_the_grid_refusing_presses() -> Result<(), AppError>
{
    let mut harness = Harness::new(NARROW)?;
    harness.app.overlay.notice = Some(Notice::FontPack);
    let (row, other_row, dismiss) = {
        let mut ui = harness.ui();
        let row = grid_text(&mut ui, "Brevik").map_err(ui_error)?.bounds();
        let other_row = grid_text(&mut ui, "Eskarra").map_err(ui_error)?.bounds();
        let dismiss = ui
            .find(t(Locale::EnUs, Text::NoticeDismiss))
            .map_err(ui_error)?
            .bounds();
        (row.center(), other_row.center(), dismiss.center())
    };
    let mut kept = Kept::new()?;
    let (one, two) = (Finger(1), Finger(2));

    // Finger 1 touches a row; finger 2 presses Dismiss and holds it.
    let pressed = |id, position| touch::Event::FingerPressed { id, position };
    let lifted = |id, position| touch::Event::FingerLifted { id, position };
    let _ = finger(&mut kept, &harness.app, pressed(one, row), row);
    let _ = finger(&mut kept, &harness.app, pressed(two, dismiss), dismiss);
    // The pressed button captures finger 1's lift before the body sees it, so no row is tapped.
    assert!(finger(&mut kept, &harness.app, lifted(one, row), row).is_empty());
    let _ = finger(&mut kept, &harness.app, lifted(two, dismiss), dismiss);

    // The grid still counts finger 1 as down and refuses a click.
    assert!(!selects(&click(&mut kept, &harness.app, other_row)));

    // The application hears every lift, captured or not, and ends finger 1's gesture.
    let _ = kept.operate(&harness.app, ReleaseFinger(one));
    assert!(selects(&click(&mut kept, &harness.app, other_row)));
    Ok(())
}
