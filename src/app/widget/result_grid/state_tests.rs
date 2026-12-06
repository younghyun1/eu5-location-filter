//! Grid tests of focus from presses, touch scrolling and hover after keyboard scrolling.

use iced::Point;
use iced::advanced::Shell;
use iced::keyboard::{self, Key, Location, Modifiers, key::Named};
use iced::mouse::{self, Button, Cursor};

use super::keys;
use super::metrics::Metrics;
use super::state::GridState;
use super::test_bench::{
    BODY, BOUNDS, Bench, Published, lifted, mouse_event, moved, pressed, touch_event,
};
use crate::app::widget::focus::Focus;
use crate::model::LocationId;

#[test]
fn a_touch_scroll_starts_from_the_press_position() {
    let bench = Bench::new(100);
    let grid = bench.grid(None);
    let mut state = GridState::default();
    let start = Point::new(300.0, 300.0);
    let _ = touch_event(&grid, &mut state, pressed(1, start));
    for step in [3.0, 6.0, 9.0] {
        let _ = touch_event(&grid, &mut state, moved(1, Point::new(300.0, 300.0 - step)));
    }
    assert!(
        (state.offset_y - 9.0).abs() < 1e-3,
        "content caught up with the finger: {}",
        state.offset_y
    );
}

#[test]
fn presses_focus_without_the_ring_and_presses_elsewhere_unfocus() {
    let bench = Bench::new(100);
    let grid = bench.grid(None);
    let outside = Point::new(900.0, 100.0);

    let mut state = GridState::default();
    let _ = touch_event(&grid, &mut state, pressed(1, BODY));
    assert_eq!(state.focus, Focus::Pointer, "a tap focuses the grid");
    let _ = touch_event(&grid, &mut state, lifted(1, BODY));
    let _ = touch_event(&grid, &mut state, pressed(1, outside));
    assert_eq!(state.focus, Focus::None, "a tap elsewhere unfocuses it");

    let mut state = GridState {
        focus: Focus::Keyboard,
        ..GridState::default()
    };
    let press = mouse::Event::ButtonPressed(Button::Left);
    let _ = mouse_event(&grid, &mut state, press, BODY);
    assert_eq!(state.focus, Focus::Pointer);
    let _ = mouse_event(&grid, &mut state, press, outside);
    assert_eq!(state.focus, Focus::None);
}

#[test]
fn a_key_that_scrolls_moves_the_hover_to_the_row_under_the_pointer() {
    let bench = Bench::new(100);
    // Row 17 is the last one the 554 px body shows, and only in part.
    let grid = bench.grid(Some(LocationId(17)));
    let mut state = GridState {
        focus: Focus::Pointer,
        ..GridState::default()
    };
    let at = Point::new(300.0, 36.0 + 16.0 * 32.0 + 5.0);
    let position = mouse::Event::CursorMoved { position: at };
    let _ = mouse_event(&grid, &mut state, position, at);
    assert_eq!(state.hovered_row, Some(16));

    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let metrics = Metrics::new(&grid, BOUNDS, &state);
    let arrow_down = keyboard::Event::KeyPressed {
        key: Key::Named(Named::ArrowDown),
        modified_key: Key::Named(Named::ArrowDown),
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::ArrowDown),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    };
    keys::handle(
        &grid,
        &mut state,
        &metrics,
        &arrow_down,
        Cursor::Available(at),
        &mut shell,
    );
    assert_eq!(messages, [Published::Select(LocationId(18))]);
    assert!(state.offset_y > 0.0, "row 18 was scrolled into view");
    assert_eq!(
        state.hovered_row,
        Some(17),
        "the rows moved up under a pointer that stayed"
    );
    assert_eq!(
        state.focus,
        Focus::Keyboard,
        "the handled key shows the ring"
    );
}
