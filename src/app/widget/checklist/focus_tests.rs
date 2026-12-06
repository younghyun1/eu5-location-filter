//! Focus from presses: a click or a tap focuses the list without the active-option outline, and
//! a press anywhere else unfocuses it, including a touch on a layer above the list.

use iced::mouse::{self, Cursor};
use iced::{Event, Point};

use super::input_tests::{ROW_3, lifted, list, pressed, send, send_under};
use super::state::{ChecklistState, Gesture};
use crate::app::widget::focus::Focus;

#[test]
fn presses_focus_without_the_outline_and_presses_elsewhere_unfocus() {
    let list = list(100);
    let outside = Point::new(400.0, 400.0);

    let mut state = ChecklistState::default();
    let _ = send(&list, &mut state, pressed(1, ROW_3), None);
    assert_eq!(state.focus, Focus::Pointer, "a tap focuses the list");
    let _ = send(&list, &mut state, lifted(1, ROW_3), None);
    let _ = send(&list, &mut state, pressed(1, outside), None);
    assert_eq!(state.focus, Focus::None, "a tap elsewhere unfocuses it");

    let mut state = ChecklistState {
        focus: Focus::Keyboard,
        ..ChecklistState::default()
    };
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let _ = send(&list, &mut state, press.clone(), Some(ROW_3));
    assert_eq!(state.focus, Focus::Pointer);
    let _ = send(&list, &mut state, press, Some(outside));
    assert_eq!(state.focus, Focus::None);
}

#[test]
fn a_touch_on_a_layer_above_unfocuses_the_list_without_a_tap() {
    let list = list(100);
    // A dialog card over the list lets the touch through but levitates the cursor.
    let above = Cursor::Levitating(ROW_3);

    let mut state = ChecklistState {
        focus: Focus::Pointer,
        ..ChecklistState::default()
    };
    let _ = send_under(&list, &mut state, pressed(1, ROW_3), above);
    assert_eq!(
        state.focus,
        Focus::None,
        "like a mouse press on the card, it is a press outside the list"
    );
    assert_eq!(state.gesture, Gesture::Idle, "no tap or scroll starts");
    assert!(
        send_under(&list, &mut state, lifted(1, ROW_3), above).is_empty(),
        "the row under the card is not toggled"
    );

    // A mouse press on the card unfocuses the list the same way.
    let mut state = ChecklistState {
        focus: Focus::Keyboard,
        ..ChecklistState::default()
    };
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    assert!(send_under(&list, &mut state, press, above).is_empty());
    assert_eq!(state.focus, Focus::None);
}
