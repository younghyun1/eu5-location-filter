//! Checklist event handling against the tree state: wheel and touch scrolling, the touch
//! gesture, focus from presses, rows that were replaced, and toggles without a message.

use iced::advanced::Shell;
use iced::advanced::widget::Operation;
use iced::keyboard::{self, Key, Location, Modifiers, key::Named};
use iced::mouse::{self, Cursor, ScrollDelta};
use iced::touch::{self, Finger};
use iced::{Event, Point, Rectangle};

use super::list::Checklist;
use super::model::ChecklistModel;
use super::state::{ChecklistState, Gesture};
use super::tests::Rows;
use crate::app::widget::ReleaseFinger;
use crate::app::widget::focus::Focus;

/// Seven rows of 28 px, so longer lists scroll.
const BOUNDS: Rectangle = Rectangle {
    x: 10.0,
    y: 20.0,
    width: 200.0,
    height: 196.0,
};
/// A point on the fourth row of an unscrolled list.
const ROW_3: Point = Point::new(60.0, 20.0 + 3.0 * 28.0 + 10.0);

/// A toggle the list published.
#[derive(Clone, Debug, PartialEq)]
struct Toggled(u32, bool);

/// A list of `count` unchecked rows that publishes every toggle.
fn list(count: usize) -> Checklist<'static, Toggled, Rows> {
    Checklist::new(Rows(vec![("Option", false); count]))
        .on_toggle(|option, checked| Some(Toggled(option, checked)))
}

/// Delivers one event with the pointer at `at`, or with no pointer, as during a touch.
fn send<M: ChecklistModel>(
    list: &Checklist<'_, Toggled, M>,
    state: &mut ChecklistState,
    event: Event,
    at: Option<Point>,
) -> Vec<Toggled> {
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let cursor = match at {
        Some(point) => Cursor::Available(point),
        None => Cursor::Unavailable,
    };
    list.handle_event(state, &event, BOUNDS, cursor, &mut shell);
    messages
}

fn wheel(y: f32) -> Event {
    Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Pixels { x: 0.0, y },
    })
}

fn pressed(finger: u64, position: Point) -> Event {
    Event::Touch(touch::Event::FingerPressed {
        id: Finger(finger),
        position,
    })
}

fn moved(finger: u64, position: Point) -> Event {
    Event::Touch(touch::Event::FingerMoved {
        id: Finger(finger),
        position,
    })
}

fn lifted(finger: u64, position: Point) -> Event {
    Event::Touch(touch::Event::FingerLifted {
        id: Finger(finger),
        position,
    })
}

#[test]
fn a_non_finite_wheel_delta_does_not_move_the_list() {
    let list = list(100);
    let mut state = ChecklistState::default();
    let _ = send(&list, &mut state, wheel(-100.0), Some(ROW_3));
    assert!((state.offset - 100.0).abs() < 1e-3);
    for delta in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let _ = send(&list, &mut state, wheel(delta), Some(ROW_3));
        assert!((state.offset - 100.0).abs() < 1e-3, "{delta}");
    }
}

#[test]
fn a_touch_scroll_starts_from_the_press_position() {
    let list = list(100);
    let mut state = ChecklistState::default();
    let _ = send(&list, &mut state, pressed(1, ROW_3), None);
    for step in [3.0, 6.0, 9.0] {
        let position = Point::new(ROW_3.x, ROW_3.y - step);
        let _ = send(&list, &mut state, moved(1, position), None);
    }
    assert!(
        (state.offset - 9.0).abs() < 1e-3,
        "content caught up with the finger: {}",
        state.offset
    );
    let end = Point::new(ROW_3.x, ROW_3.y - 9.0);
    assert!(
        send(&list, &mut state, lifted(1, end), None).is_empty(),
        "a scroll is not a tap"
    );
    assert_eq!(state.gesture, Gesture::Idle);
}

#[test]
fn a_tap_toggles_the_row_it_pressed_and_a_second_finger_does_not_take_over() {
    let list = list(100);
    let mut state = ChecklistState::default();
    let _ = send(&list, &mut state, pressed(1, ROW_3), None);
    let other = Point::new(60.0, 30.0);
    let _ = send(&list, &mut state, pressed(2, other), None);
    assert!(
        send(&list, &mut state, lifted(2, other), None).is_empty(),
        "the second finger's lift is not a tap"
    );
    assert_eq!(
        send(&list, &mut state, lifted(1, ROW_3), None),
        [Toggled(3, true)]
    );
    assert_eq!(state.active, Some(3));
}

#[test]
fn a_lift_after_the_rows_were_replaced_publishes_nothing() {
    let mut state = ChecklistState::default();
    let _ = send(&list(100), &mut state, pressed(1, ROW_3), None);
    assert!(matches!(
        state.gesture,
        Gesture::TouchTap { row: Some(3), .. }
    ));
    // The option search narrowed the list while the finger was down, so the row under it is
    // no longer the option that was pressed.
    let narrowed = list(40);
    assert!(send(&narrowed, &mut state, lifted(1, ROW_3), None).is_empty());
    assert_eq!(state.gesture, Gesture::Idle);
}

#[test]
fn replaced_rows_return_the_list_to_its_top() {
    let mut state = ChecklistState::default();
    let _ = send(&list(100), &mut state, wheel(-500.0), Some(ROW_3));
    assert!((state.offset - 500.0).abs() < 1e-3);
    let moved_pointer = Event::Mouse(mouse::Event::CursorMoved { position: ROW_3 });
    let _ = send(&list(100), &mut state, moved_pointer.clone(), Some(ROW_3));
    assert!(
        (state.offset - 500.0).abs() < 1e-3,
        "the same rows keep their position"
    );
    let _ = send(&list(60), &mut state, moved_pointer, Some(ROW_3));
    assert!(state.offset.abs() < 1e-3, "{}", state.offset);
}

#[test]
fn replaced_rows_forget_the_keyboard_active_option() {
    let space = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(Named::Space),
        modified_key: Key::Named(Named::Space),
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Space),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: Some(" ".into()),
        repeat: false,
    });
    let mut state = ChecklistState {
        focus: Focus::Keyboard,
        ..ChecklistState::default()
    };
    // Scrolled near the end of a long list with the last row active.
    let _ = send(&list(100), &mut state, wheel(-5_000.0), Some(ROW_3));
    state.active = Some(99);
    // The option search leaves sixty rows. Row 59 would be off screen once the list is back
    // at its top, so Space must act on the first visible row instead.
    let narrowed = list(60);
    assert_eq!(send(&narrowed, &mut state, space, None), [Toggled(0, true)]);
    assert!(state.offset.abs() < 1e-3, "{}", state.offset);
    assert_eq!(state.active, Some(0));
}

#[test]
fn rows_replaced_with_the_same_count_return_the_list_to_its_top() {
    let mut state = ChecklistState::default();
    let _ = send(&list(100), &mut state, wheel(-500.0), Some(ROW_3));
    let moved_pointer = Event::Mouse(mouse::Event::CursorMoved { position: ROW_3 });
    let _ = send(&list(100), &mut state, moved_pointer.clone(), Some(ROW_3));
    assert!((state.offset - 500.0).abs() < 1e-3, "the same rows stay");
    // Another query matched as many options as the last one, so only the revision shows that
    // every row now holds another option.
    let replaced = list(100).revision(1);
    let _ = send(&replaced, &mut state, moved_pointer, Some(ROW_3));
    assert!(state.offset.abs() < 1e-3, "{}", state.offset);
}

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
fn a_lift_the_list_never_saw_is_ended_by_the_release_operation_without_a_tap() {
    let list = list(100);
    let mut state = ChecklistState::default();
    let _ = send(&list, &mut state, pressed(1, ROW_3), None);
    // A second finger is refused while finger 1 still counts as down.
    let _ = send(&list, &mut state, pressed(2, ROW_3), None);
    assert!(send(&list, &mut state, lifted(2, ROW_3), None).is_empty());

    ReleaseFinger(Finger(1)).custom(None, BOUNDS, &mut state);
    assert_eq!(
        state.gesture,
        Gesture::Idle,
        "ended, and no row was toggled"
    );
    let _ = send(&list, &mut state, pressed(2, ROW_3), None);
    assert_eq!(
        send(&list, &mut state, lifted(2, ROW_3), None),
        [Toggled(3, true)]
    );
}

/// Rows whose option index names nothing, as a row past the end of a facet's options does.
struct Unknown;

impl ChecklistModel for Unknown {
    fn row_count(&self) -> usize {
        3
    }

    fn label(&self, _row: usize) -> &str {
        "Unknown"
    }

    fn is_checked(&self, _row: usize) -> bool {
        false
    }

    fn option(&self, _row: usize) -> u32 {
        u32::MAX
    }
}

#[test]
fn a_toggle_without_a_message_publishes_nothing() {
    let list = Checklist::new(Unknown)
        .on_toggle(|option, checked| (option != u32::MAX).then_some(Toggled(option, checked)));
    let mut state = ChecklistState::default();
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let at = Point::new(60.0, 30.0);
    assert!(send(&list, &mut state, press, Some(at)).is_empty());
    assert_eq!(state.active, Some(0), "the row still became the active one");
}
