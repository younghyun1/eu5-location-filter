//! Splitter event handling against its tree state: which pointer owns a drag, and focus.

use iced::advanced::Shell;
use iced::advanced::widget::Operation;
use iced::keyboard::{self, Key, Location, Modifiers, key::Named};
use iced::mouse::{self, Button, Cursor};
use iced::touch::{self, Finger};
use iced::{Event, Point, Rectangle};

use super::handle::Splitter;
use super::state::{Drag, SplitterState};
use crate::app::layout::{Direction, PANE_KEY_STEP, PaneEdge};
use crate::app::widget::ReleaseFinger;
use crate::app::widget::focus::Focus;

/// The 8 px strip at the inline end of a 280 px rail.
const BOUNDS: Rectangle = Rectangle {
    x: 280.0,
    y: 56.0,
    width: 8.0,
    height: 800.0,
};
const ON: Point = Point::new(284.0, 300.0);
const OFF: Point = Point::new(600.0, 300.0);

/// A rail splitter that publishes the requested width.
fn splitter() -> Splitter<'static, f32> {
    Splitter::new(PaneEdge::Start, Direction::Ltr, 280.0).on_resize(|width| width)
}

/// Delivers one event with the pointer at `at`.
fn send(state: &mut SplitterState, event: Event, at: Point) -> Vec<f32> {
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    splitter().handle_event(state, &event, BOUNDS, Cursor::Available(at), &mut shell);
    messages
}

fn left_press() -> Event {
    Event::Mouse(mouse::Event::ButtonPressed(Button::Left))
}

fn left_release() -> Event {
    Event::Mouse(mouse::Event::ButtonReleased(Button::Left))
}

fn cursor_moved(position: Point) -> Event {
    Event::Mouse(mouse::Event::CursorMoved { position })
}

fn finger(id: u64, event: fn(Finger, Point) -> touch::Event, position: Point) -> Event {
    Event::Touch(event(Finger(id), position))
}

fn finger_pressed(id: Finger, position: Point) -> touch::Event {
    touch::Event::FingerPressed { id, position }
}

fn finger_moved(id: Finger, position: Point) -> touch::Event {
    touch::Event::FingerMoved { id, position }
}

fn finger_lifted(id: Finger, position: Point) -> touch::Event {
    touch::Event::FingerLifted { id, position }
}

#[test]
fn a_mouse_press_during_a_touch_drag_leaves_the_drag_with_the_finger() {
    let mut state = SplitterState::default();
    let _ = send(&mut state, finger(7, finger_pressed, ON), ON);
    let touch_drag = state.drag;
    assert!(matches!(
        touch_drag,
        Drag::Touch {
            finger: Finger(7),
            ..
        }
    ));

    let _ = send(&mut state, left_press(), ON);
    assert_eq!(state.drag, touch_drag, "the mouse press starts no drag");
    assert!(
        send(&mut state, cursor_moved(OFF), OFF).is_empty(),
        "the mouse does not move the pane"
    );
    let _ = send(&mut state, left_release(), OFF);
    assert_eq!(state.drag, touch_drag, "the mouse release ends nothing");

    let dragged = Point::new(ON.x + 20.0, ON.y);
    assert_eq!(
        send(&mut state, finger(7, finger_moved, dragged), dragged),
        [300.0]
    );
    let _ = send(&mut state, finger(7, finger_lifted, dragged), dragged);
    assert_eq!(state.drag, Drag::Idle);
}

#[test]
fn a_finger_does_not_take_a_mouse_drag_or_another_fingers_drag() {
    let mut state = SplitterState::default();
    let _ = send(&mut state, left_press(), ON);
    let mouse_drag = state.drag;
    assert!(matches!(mouse_drag, Drag::Mouse { .. }));
    let _ = send(&mut state, finger(1, finger_pressed, ON), ON);
    let _ = send(&mut state, finger(1, finger_lifted, ON), ON);
    assert_eq!(state.drag, mouse_drag);
    let dragged = Point::new(ON.x - 30.0, ON.y);
    assert_eq!(send(&mut state, cursor_moved(dragged), dragged), [250.0]);
    let _ = send(&mut state, left_release(), dragged);
    assert_eq!(state.drag, Drag::Idle);

    let _ = send(&mut state, finger(1, finger_pressed, ON), ON);
    let _ = send(&mut state, finger(2, finger_pressed, ON), ON);
    let _ = send(&mut state, finger(2, finger_lifted, ON), ON);
    assert!(matches!(
        state.drag,
        Drag::Touch {
            finger: Finger(1),
            ..
        }
    ));
}

#[test]
fn a_lift_the_splitter_never_saw_is_ended_by_the_release_operation() {
    let mut state = SplitterState::default();
    let _ = send(&mut state, finger(3, finger_pressed, ON), ON);
    // The lift went to a layer above, so the drag stays and keeps refusing the mouse.
    let _ = send(&mut state, left_press(), ON);
    assert!(matches!(
        state.drag,
        Drag::Touch {
            finger: Finger(3),
            ..
        }
    ));
    let _ = send(&mut state, left_release(), ON);

    ReleaseFinger(Finger(4)).custom(None, BOUNDS, &mut state);
    assert!(
        matches!(state.drag, Drag::Touch { .. }),
        "not finger 4's drag"
    );
    ReleaseFinger(Finger(3)).custom(None, BOUNDS, &mut state);
    assert_eq!(state.drag, Drag::Idle);
    let _ = send(&mut state, left_press(), ON);
    assert!(matches!(state.drag, Drag::Mouse { .. }));

    // A mouse drag is not a finger's to end.
    ReleaseFinger(Finger(3)).custom(None, BOUNDS, &mut state);
    assert!(matches!(state.drag, Drag::Mouse { .. }));
}

#[test]
fn a_press_focuses_without_the_accent_and_an_arrow_key_shows_it() {
    let mut state = SplitterState::default();
    let _ = send(&mut state, left_press(), ON);
    let _ = send(&mut state, left_release(), ON);
    assert_eq!(state.focus, Focus::Pointer);

    let arrow_right = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(Named::ArrowRight),
        modified_key: Key::Named(Named::ArrowRight),
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::ArrowRight),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    assert_eq!(send(&mut state, arrow_right, OFF), [280.0 + PANE_KEY_STEP]);
    assert_eq!(state.focus, Focus::Keyboard);

    let _ = send(&mut state, left_press(), OFF);
    assert_eq!(state.focus, Focus::None, "a press elsewhere unfocuses");
}
