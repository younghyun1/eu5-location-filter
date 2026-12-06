//! Mouse input: hover, row and header clicks, header-edge resizing, thumb dragging,
//! middle-button panning and wheel scrolling. State changes without a message request a
//! redraw; handled events are captured.

use iced::Point;
use iced::advanced::Shell;
use iced::advanced::mouse::{Click, click};
use iced::mouse::{self, Button, Cursor, ScrollDelta};

use super::grid::ResultGrid;
use super::metrics::{Hit, Metrics};
use super::state::{Axis, Gesture, GridState, Pointer};
use super::thumbs::{grab_horizontal, grab_vertical, horizontal_offset, vertical_offset};
use crate::app::message::SelectionSource;
use crate::app::widget::input;

/// Dispatches one mouse event.
pub(super) fn handle<Message>(
    grid: &ResultGrid<'_, Message>,
    state: &mut GridState,
    metrics: &Metrics,
    event: &mouse::Event,
    cursor: Cursor,
    shell: &mut Shell<'_, Message>,
) {
    let bounds = metrics.frame.bounds;
    match event {
        mouse::Event::CursorMoved { position } => {
            moved(grid, state, metrics, *position, cursor, shell)
        }
        mouse::Event::ButtonPressed(button @ (Button::Left | Button::Middle)) => {
            let point = cursor.position_over(bounds);
            if *button == Button::Left && state.focus.press(point.is_some()) {
                shell.request_redraw();
            }
            if let Some(point) = point {
                press(grid, state, metrics, *button, point, shell);
            }
        }
        mouse::Event::ButtonReleased(button) => {
            if state.gesture.is_held_by_button(*button) {
                state.gesture = Gesture::Idle;
                shell.capture_event();
                shell.request_redraw();
            }
        }
        mouse::Event::WheelScrolled { delta } => {
            if cursor.is_over(bounds) {
                wheel(state, metrics, *delta, cursor, shell);
            }
        }
        mouse::Event::CursorLeft => {
            if state.hovered_row.is_some()
                || state.hovered_edge.is_some()
                || state.hovered_lane.is_some()
            {
                state.hovered_row = None;
                state.hovered_edge = None;
                state.hovered_lane = None;
                shell.request_redraw();
            }
        }
        mouse::Event::CursorEntered | mouse::Event::ButtonPressed(_) => {}
    }
}

/// Left or middle press inside the grid. While another pointer or button owns a gesture the
/// press does nothing, so it cannot end, redirect or replace that gesture. Otherwise the left
/// button sorts, starts a resize, selects, or grabs a thumb, and the middle button starts a pan.
fn press<Message>(
    grid: &ResultGrid<'_, Message>,
    state: &mut GridState,
    metrics: &Metrics,
    button: Button,
    point: Point,
    shell: &mut Shell<'_, Message>,
) {
    if state.gesture.is_held_by_button(button) {
        // The release that should have ended this button's gesture never arrived.
        state.gesture = Gesture::Idle;
    }
    if !state.gesture.is_idle() {
        return;
    }
    if button == Button::Middle {
        state.gesture = Gesture::Pan { last: point };
    } else {
        left_press(grid, state, metrics, point, shell);
    }
    shell.capture_event();
    shell.request_redraw();
}

/// What a left press does to the thing under it.
fn left_press<Message>(
    grid: &ResultGrid<'_, Message>,
    state: &mut GridState,
    metrics: &Metrics,
    point: Point,
    shell: &mut Shell<'_, Message>,
) {
    match metrics.hit(point) {
        Some(Hit::Edge(index)) => {
            if let Some(slot) = metrics.strip.slot(index) {
                state.gesture = Gesture::Resize {
                    column: slot.id,
                    start_x: point.x,
                    start_width: slot.width,
                    by: Pointer::Mouse,
                };
            }
        }
        Some(Hit::Header(index)) => {
            if let Some(slot) = metrics.strip.slot(index) {
                state.active_column = Some(slot.id);
                grid.request_sort(shell, slot.id);
            }
        }
        Some(Hit::Row(row)) => {
            let click = Click::new(point, Button::Left, state.last_click);
            state.last_click = Some(click);
            let selected = grid.select_row(state, shell, row, SelectionSource::Pointer);
            if let (Some(id), click::Kind::Double) = (selected, click.kind()) {
                grid.request_detail(shell, id);
            }
        }
        Some(Hit::VerticalLane) => grab_vertical(state, metrics, point),
        Some(Hit::HorizontalLane) => grab_horizontal(state, metrics, point),
        None => {}
    }
}

/// Pointer movement: continues the mouse's own gesture, or updates hover when there is none.
/// A finger's gesture is left alone.
fn moved<Message>(
    grid: &ResultGrid<'_, Message>,
    state: &mut GridState,
    metrics: &Metrics,
    position: Point,
    cursor: Cursor,
    shell: &mut Shell<'_, Message>,
) {
    let frame = &metrics.frame;
    match state.gesture {
        Gesture::Resize {
            column,
            start_x,
            start_width,
            by: Pointer::Mouse,
        } => {
            let width = start_width + frame.to_inline(position.x - start_x);
            grid.request_column_width(shell, metrics, column, width);
            shell.capture_event();
        }
        Gesture::VerticalThumb { grab } => {
            let offset = vertical_offset(metrics, position.y - frame.vertical_lane.y - grab);
            set_offsets(state, metrics.offset_x, offset, shell);
            shell.capture_event();
        }
        Gesture::HorizontalThumb { grab } => {
            let offset = horizontal_offset(metrics, frame.lane_inline(position.x) - grab);
            set_offsets(state, offset, metrics.offset_y, shell);
            shell.capture_event();
        }
        Gesture::Pan { last } => {
            // Content follows the pointer physically in both directions.
            let offset = metrics.clamp_x(metrics.offset_x - frame.to_inline(position.x - last.x));
            state.gesture = Gesture::Pan { last: position };
            set_offsets(state, offset, metrics.offset_y, shell);
            shell.capture_event();
        }
        Gesture::Idle => hover(state, metrics, cursor, shell),
        Gesture::Resize {
            by: Pointer::Finger(_),
            ..
        }
        | Gesture::Touch { .. } => {}
    }
}

/// Stores offsets and requests a redraw when they changed.
pub(super) fn set_offsets<Message>(
    state: &mut GridState,
    x: f32,
    y: f32,
    shell: &mut Shell<'_, Message>,
) {
    if x != state.offset_x || y != state.offset_y {
        state.offset_x = x;
        state.offset_y = y;
        shell.request_redraw();
    }
}

/// Scrolls to the given offsets, then recomputes hover: the content moved under a cursor that
/// stayed where it was, so another row is under it now.
pub(super) fn scroll_to<Message>(
    state: &mut GridState,
    metrics: &Metrics,
    x: f32,
    y: f32,
    cursor: Cursor,
    shell: &mut Shell<'_, Message>,
) {
    let mut moved = *metrics;
    moved.offset_x = x;
    moved.offset_y = y;
    set_offsets(state, x, y, shell);
    hover(state, &moved, cursor, shell);
}

/// Before a frame is drawn: when layout moved the rows under a pointer that stayed, the hover
/// follows the row that is under it now, as it does after a wheel or key scroll.
pub(super) fn redraw<Message>(
    state: &mut GridState,
    metrics: &Metrics,
    cursor: Cursor,
    shell: &mut Shell<'_, Message>,
) {
    if state.hover_stale {
        state.hover_stale = false;
        hover(state, metrics, cursor, shell);
    }
}

/// Recomputes the hovered row, resize edge and scrollbar lane under the cursor.
pub(super) fn hover<Message>(
    state: &mut GridState,
    metrics: &Metrics,
    cursor: Cursor,
    shell: &mut Shell<'_, Message>,
) {
    let hit = cursor
        .position_over(metrics.frame.bounds)
        .and_then(|point| metrics.hit(point));
    let row = match hit {
        Some(Hit::Row(row)) => Some(row),
        _ => None,
    };
    let edge = match hit {
        Some(Hit::Edge(index)) => metrics.strip.slot(index).map(|slot| slot.id),
        _ => None,
    };
    let lane = match hit {
        Some(Hit::VerticalLane) => Some(Axis::Vertical),
        Some(Hit::HorizontalLane) => Some(Axis::Horizontal),
        _ => None,
    };
    if row != state.hovered_row || edge != state.hovered_edge || lane != state.hovered_lane {
        state.hovered_row = row;
        state.hovered_edge = edge;
        state.hovered_lane = lane;
        shell.request_redraw();
    }
}

/// Wheel scrolling: vertical rows, horizontal columns, Shift turning a vertical wheel into a
/// horizontal one. A positive delta moves the view up, and left on screen in both directions.
fn wheel<Message>(
    state: &mut GridState,
    metrics: &Metrics,
    delta: ScrollDelta,
    cursor: Cursor,
    shell: &mut Shell<'_, Message>,
) {
    let (mut dx, mut dy) = input::wheel_pixels(delta);
    if state.modifiers.shift() && dx == 0.0 {
        dx = dy;
        dy = 0.0;
    }
    let x = metrics.clamp_x(metrics.offset_x - metrics.frame.to_inline(dx));
    let y = metrics.clamp_y(metrics.offset_y - dy);
    scroll_to(state, metrics, x, y, cursor, shell);
    shell.capture_event();
}
