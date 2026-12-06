//! Grid tests of focus from presses, touch scrolling, hover after keyboard scrolling, and the
//! scroll position after the result set was replaced.

use iced::Point;
use iced::advanced::Shell;
use iced::keyboard::{self, Key, Location, Modifiers, key::Named};
use iced::mouse::{self, Button, Cursor};

use super::grid::ResultGrid;
use super::keys;
use super::metrics::Metrics;
use super::state::{Gesture, GridState};
use super::test_bench::{
    BODY, BOUNDS, Bench, Published, lifted, mouse_event, moved, pressed, redraw_event, touch_event,
    touch_event_under,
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
fn a_touch_on_a_layer_above_neither_focuses_nor_taps_the_grid() {
    let bench = Bench::new(100);
    let grid = bench.grid(None);
    let mut state = GridState {
        focus: Focus::Pointer,
        ..GridState::default()
    };
    // A dialog card over the body lets the touch through but levitates the cursor.
    let above = Cursor::Levitating(BODY);
    let _ = touch_event_under(&grid, &mut state, pressed(1, BODY), above);
    assert_eq!(
        state.focus,
        Focus::None,
        "like a mouse press on the card, it is a press outside the grid"
    );
    assert_eq!(state.gesture, Gesture::Idle, "no tap or scroll starts");
    assert!(
        touch_event_under(&grid, &mut state, lifted(1, BODY), above).is_empty(),
        "the row under the card is not selected"
    );

    // The same touch with nothing above focuses the grid and taps the row.
    let _ = touch_event(&grid, &mut state, pressed(2, BODY));
    assert_eq!(state.focus, Focus::Pointer);
    assert_eq!(
        touch_event(&grid, &mut state, lifted(2, BODY)),
        [Published::Select(LocationId(0))]
    );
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

/// Runs the reconciliation `layout` runs after every rebuild.
fn sync(grid: &ResultGrid<'_, Published>, state: &mut GridState) {
    let metrics = Metrics::new(grid, BOUNDS, state);
    grid.sync(state, &metrics);
}

#[test]
fn a_replaced_result_set_returns_to_the_top_or_to_the_selected_row() {
    let bench = Bench::new(1000);
    let mut state = GridState {
        offset_x: 100.0,
        offset_y: 20_000.0,
        ..GridState::default()
    };
    sync(&bench.grid(None), &mut state);
    assert!(
        (state.offset_y - 20_000.0).abs() < 1e-3,
        "the same result set keeps its position"
    );

    sync(&bench.grid(None).revision(1), &mut state);
    assert!(state.offset_y.abs() < 1e-3, "no selection: back to the top");
    assert!(
        (state.offset_x - 100.0).abs() < 1e-3,
        "the horizontal offset is about columns and stays"
    );

    state.offset_y = 20_000.0;
    let selected = LocationId(500);
    sync(&bench.grid(Some(selected)).revision(2), &mut state);
    let top = 500.0 * 32.0;
    let body_height = 600.0 - 36.0 - 10.0;
    assert!(
        top >= state.offset_y && top + 32.0 <= state.offset_y + body_height,
        "the selected row is inside the viewport at offset {}",
        state.offset_y
    );

    let kept = state.offset_y;
    sync(&bench.grid(Some(selected)).revision(2), &mut state);
    assert!((state.offset_y - kept).abs() < 1e-3);
}

#[test]
fn a_replaced_result_set_moves_the_hover_to_the_row_now_under_the_pointer() {
    let bench = Bench::new(1000);
    let mut state = GridState {
        offset_y: 20_000.0,
        ..GridState::default()
    };
    let at = Point::new(300.0, 36.0 + 3.0 * 32.0 + 5.0);
    let position = mouse::Event::CursorMoved { position: at };
    let _ = mouse_event(&bench.grid(None), &mut state, position, at);
    assert_eq!(
        state.hovered_row,
        Some(628),
        "20,000 px down, three rows in"
    );

    // The result set is replaced and the grid returns to its top under a pointer that stayed.
    let replaced = bench.grid(None).revision(1);
    sync(&replaced, &mut state);
    assert!(state.offset_y.abs() < 1e-3);
    redraw_event(&replaced, &mut state, at);
    assert_eq!(state.hovered_row, Some(3));

    // Only a move made by layout is followed. Otherwise a redraw leaves the hover alone, so a
    // touch, which moves the cursor without a cursor event, lights no row.
    let outside = Point::new(900.0, 100.0);
    let left = mouse::Event::CursorMoved { position: outside };
    let _ = mouse_event(&replaced, &mut state, left, outside);
    assert_eq!(state.hovered_row, None);
    redraw_event(&replaced, &mut state, at);
    assert_eq!(state.hovered_row, None);
}
