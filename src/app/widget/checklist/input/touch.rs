//! Touch handling of the checklist: a drag scrolls the list, a short touch is a tap that toggles
//! the row under the press. Only the finger that started a touch continues or ends it.

use iced::advanced::Shell;
use iced::{mouse, touch};

use super::super::geometry::Geometry;
use super::super::list::Checklist;
use super::super::model::ChecklistModel;
use super::super::state::{ChecklistState, Gesture};
use super::{refresh_hover, set_offset};
use crate::app::widget::input;

impl<Message, M: ChecklistModel> Checklist<'_, Message, M> {
    /// Touch: drag past `TOUCH_SLOP` scrolls, a shorter touch is a tap that toggles the row
    /// under the press.
    pub(super) fn handle_touch(
        &self,
        state: &mut ChecklistState,
        geometry: &Geometry,
        event: touch::Event,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, Message>,
    ) {
        match event {
            touch::Event::FingerPressed { id, position } => {
                // A dialog card or a drawer above the list lets a touch through (only mouse
                // presses are captured there) but levitates the cursor, so a touch on such a
                // layer is a press outside the list, as a mouse press there is.
                let point = match cursor {
                    mouse::Cursor::Available(point) => Some(point),
                    mouse::Cursor::Levitating(_) => None,
                    mouse::Cursor::Unavailable => Some(position),
                };
                // Focus follows a finger press as it follows a mouse press.
                let inside = point.filter(|point| geometry.bounds.contains(*point));
                if state.focus.press(inside.is_some()) {
                    shell.request_redraw();
                }
                let Some(point) = inside else {
                    return;
                };
                // A second finger, or a finger during a thumb drag, does not take the list
                // over; the same finger pressing again lost its lift and starts afresh.
                if matches!(state.gesture, Gesture::Idle) || state.gesture.is_held_by_finger(id) {
                    state.gesture = Gesture::TouchTap {
                        finger: id,
                        start: position,
                        row: geometry.row_at(point, state.offset),
                    };
                }
                if geometry.is_scrollable() {
                    shell.capture_event();
                }
            }
            touch::Event::FingerMoved { id, position } => {
                if !state.gesture.is_held_by_finger(id) {
                    return;
                }
                let last = match state.gesture {
                    Gesture::TouchTap { start, .. } => input::drag_origin(start, position),
                    Gesture::TouchScroll { last, .. } => Some(last),
                    Gesture::Idle | Gesture::Thumb { .. } => None,
                };
                if let Some(last) = last {
                    state.gesture = Gesture::TouchScroll {
                        finger: id,
                        last: position,
                    };
                    if geometry.is_scrollable()
                        && set_offset(
                            state,
                            geometry.clamp(state.offset + (last.y - position.y)),
                            shell,
                        )
                    {
                        refresh_hover(state, geometry, cursor, shell);
                    }
                }
                if geometry.is_scrollable() {
                    shell.capture_event();
                }
            }
            touch::Event::FingerLifted { id, .. } => {
                if !state.gesture.is_held_by_finger(id) {
                    return;
                }
                let tapped = match state.gesture {
                    Gesture::TouchTap { row, .. } => row,
                    _ => None,
                };
                state.gesture = Gesture::Idle;
                if let Some(row) = tapped.filter(|row| *row < geometry.count) {
                    state.active = Some(row);
                    self.toggle(row, shell);
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            touch::Event::FingerLost { id, .. } => {
                if state.gesture.is_held_by_finger(id) {
                    state.gesture = Gesture::Idle;
                }
            }
        }
    }
}
