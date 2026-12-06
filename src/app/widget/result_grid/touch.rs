//! Touch input: a drag scrolls along the axis it locks to after `TOUCH_SLOP`, a press on a
//! header edge resizes that column, and a movement below the slop is a tap that selects a row
//! or sorts by a header. Only the finger that started a gesture continues or ends it. There is
//! no fling.

use iced::Point;
use iced::advanced::Shell;
use iced::mouse::Cursor;
use iced::touch::{self, Finger};

use super::grid::ResultGrid;
use super::metrics::{Hit, Metrics};
use super::pointer::set_offsets;
use super::state::{Axis, Gesture, GridState, Pointer};
use crate::app::message::SelectionSource;
use crate::app::widget::input;

/// Dispatches one touch event. `cursor` is the window's cursor, which the window moves to every
/// touch; a layer above the grid that covers the touch levitates it.
pub(super) fn handle<Message>(
    grid: &ResultGrid<'_, Message>,
    state: &mut GridState,
    metrics: &Metrics,
    event: &touch::Event,
    cursor: Cursor,
    shell: &mut Shell<'_, Message>,
) {
    match *event {
        touch::Event::FingerPressed { id, position } => {
            pressed(state, metrics, id, position, cursor, shell)
        }
        touch::Event::FingerMoved { id, position } => {
            moved(grid, state, metrics, id, position, shell)
        }
        touch::Event::FingerLifted { id, position: _ } => lifted(grid, state, metrics, id, shell),
        touch::Event::FingerLost { id, position: _ } => {
            if state.gesture.is_held_by_finger(id) {
                state.gesture = Gesture::Idle;
                shell.request_redraw();
            }
        }
    }
}

/// A finger down: focus follows it as it follows a mouse press, and inside the grid it starts
/// a resize on a header edge, else a tap or scroll, unless another pointer owns a gesture.
///
/// Whether the press is inside comes from the cursor, not the raw position. A dialog card, the
/// notice bar or a drawer above the grid lets a touch through to the layers beneath (only mouse
/// presses are captured there) but levitates the cursor, so a touch on such a layer counts as
/// a press outside the grid, exactly as a mouse press there does.
fn pressed<Message>(
    state: &mut GridState,
    metrics: &Metrics,
    finger: Finger,
    position: Point,
    cursor: Cursor,
    shell: &mut Shell<'_, Message>,
) {
    let bounds = metrics.frame.bounds;
    let inside = match cursor {
        Cursor::Available(point) => bounds.contains(point),
        Cursor::Levitating(_) => false,
        // Without a cursor the touch position is all there is.
        Cursor::Unavailable => bounds.contains(position),
    };
    if state.focus.press(inside) {
        shell.request_redraw();
    }
    if !inside {
        return;
    }
    if state.gesture.is_held_by_finger(finger) {
        // The lift that should have ended this finger's gesture never arrived.
        state.gesture = Gesture::Idle;
    }
    if state.gesture.is_idle() {
        let edge = match metrics.hit(position) {
            Some(Hit::Edge(index)) => metrics.strip.slot(index),
            _ => None,
        };
        state.gesture = match edge {
            Some(slot) => {
                shell.request_redraw();
                Gesture::Resize {
                    column: slot.id,
                    start_x: position.x,
                    start_width: slot.width,
                    by: Pointer::Finger(finger),
                }
            }
            None => Gesture::Touch {
                finger,
                start: position,
                last: position,
                axis: None,
            },
        };
    }
    shell.capture_event();
}

/// Continues the finger's own resize, or scrolls along the locked axis with content following
/// the finger.
fn moved<Message>(
    grid: &ResultGrid<'_, Message>,
    state: &mut GridState,
    metrics: &Metrics,
    finger: Finger,
    position: Point,
    shell: &mut Shell<'_, Message>,
) {
    match state.gesture {
        Gesture::Resize {
            column,
            start_x,
            start_width,
            by: Pointer::Finger(owner),
        } if owner == finger => {
            let width = start_width + metrics.frame.to_inline(position.x - start_x);
            grid.request_column_width(shell, metrics, column, width);
            shell.capture_event();
        }
        Gesture::Touch {
            finger: owner,
            start,
            last,
            axis,
        } if owner == finger => {
            let (axis, last) = match axis {
                Some(axis) => (axis, last),
                None => match input::drag_origin(start, position) {
                    Some(origin) => (dominant_axis(start, position), origin),
                    None => {
                        shell.capture_event();
                        return;
                    }
                },
            };
            let (offset_x, offset_y) = match axis {
                Axis::Horizontal => (
                    metrics
                        .clamp_x(metrics.offset_x - metrics.frame.to_inline(position.x - last.x)),
                    metrics.offset_y,
                ),
                Axis::Vertical => (
                    metrics.offset_x,
                    metrics.clamp_y(metrics.offset_y - (position.y - last.y)),
                ),
            };
            state.gesture = Gesture::Touch {
                finger,
                start,
                last: position,
                axis: Some(axis),
            };
            set_offsets(state, offset_x, offset_y, shell);
            shell.capture_event();
        }
        _ => {}
    }
}

/// Axis a drag from `start` to `now` moved along most; a tie scrolls vertically.
fn dominant_axis(start: Point, now: Point) -> Axis {
    if (now.x - start.x).abs() > (now.y - start.y).abs() {
        Axis::Horizontal
    } else {
        Axis::Vertical
    }
}

/// Ends the finger's own resize or scroll; a finger that never left the slop taps what it
/// pressed.
fn lifted<Message>(
    grid: &ResultGrid<'_, Message>,
    state: &mut GridState,
    metrics: &Metrics,
    finger: Finger,
    shell: &mut Shell<'_, Message>,
) {
    if !state.gesture.is_held_by_finger(finger) {
        return;
    }
    let tapped = match state.gesture {
        Gesture::Touch {
            start, axis: None, ..
        } => Some(start),
        _ => None,
    };
    let resized = state.gesture.resized_column().is_some();
    state.gesture = Gesture::Idle;
    if let Some(start) = tapped {
        match metrics.hit(start) {
            Some(Hit::Row(row)) => {
                grid.select_row(state, shell, row, SelectionSource::Pointer);
            }
            Some(Hit::Header(index)) => {
                if let Some(slot) = metrics.strip.slot(index) {
                    state.active_column = Some(slot.id);
                    grid.request_sort(shell, slot.id);
                }
            }
            Some(Hit::Edge(_) | Hit::VerticalLane | Hit::HorizontalLane) | None => {}
        }
    }
    if tapped.is_some() || resized {
        shell.request_redraw();
    }
    shell.capture_event();
}
