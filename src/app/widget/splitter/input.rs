//! Event handling of the splitter: pointer, touch and arrow-key input turned into requested
//! widths, with one pointer owning a drag from its press to its release.

use iced::advanced::Shell;
use iced::keyboard::{self, key::Named};
use iced::touch::Finger;
use iced::{Event, Point, Rectangle, mouse, touch};

use super::handle::Splitter;
use super::state::{Drag, SplitterState};
use crate::app::widget::input;

impl<Message> Splitter<'_, Message> {
    /// Handles one event for a splitter laid out in `bounds`.
    pub(super) fn handle_event(
        &self,
        state: &mut SplitterState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, Message>,
    ) {
        let was_active = state.is_active();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                self.press(state, cursor.position_over(bounds), None, shell);
            }
            // The window state moves the cursor to the touch location, so `cursor` also
            // reflects overlays above the splitter, which the raw position would not.
            Event::Touch(touch::Event::FingerPressed { id, .. }) => {
                self.press(state, cursor.position_over(bounds), Some(*id), shell);
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                state.hovered = cursor.is_over(bounds);
                if matches!(state.drag, Drag::Mouse { .. }) {
                    self.drag_to(state, position.x, shell);
                }
            }
            Event::Touch(touch::Event::FingerMoved { id, position })
                if state.drag.is_held_by_finger(*id) =>
            {
                self.drag_to(state, position.x, shell);
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if matches!(state.drag, Drag::Mouse { .. }) =>
            {
                state.drag = Drag::Idle;
                shell.capture_event();
            }
            Event::Touch(
                touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. },
            ) if state.drag.is_held_by_finger(*id) => {
                state.drag = Drag::Idle;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorLeft) => state.hovered = false,
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if state.focus.is_focused()
                    && !shell.is_event_captured()
                    && input::is_plain(*modifiers) =>
            {
                let sign = match key {
                    keyboard::Key::Named(Named::ArrowLeft) => Some(-1.0),
                    keyboard::Key::Named(Named::ArrowRight) => Some(1.0),
                    _ => None,
                };
                if let Some(sign) = sign {
                    self.step(sign, shell);
                    // The keyboard is in use, so the accent line shows from here on.
                    let _ = state.focus.used_keyboard();
                }
            }
            _ => {}
        }
        if state.is_active() != was_active {
            shell.request_redraw();
        }
    }

    /// A left mouse press (`finger` is `None`) or a finger press. `position` is where it landed
    /// on the splitter, or `None` when it landed elsewhere, which unfocuses, as does a press a
    /// control above the splitter already captured. On the splitter the press takes focus for
    /// the arrow keys and starts a drag, unless another pointer is dragging already.
    fn press(
        &self,
        state: &mut SplitterState,
        position: Option<Point>,
        finger: Option<Finger>,
        shell: &mut Shell<'_, Message>,
    ) {
        let position = match position {
            Some(position) if !shell.is_event_captured() => position,
            Some(_) | None => {
                let _ = state.focus.press(false);
                return;
            }
        };
        // A press by the pointer that already drags means its release was lost; it starts the
        // drag afresh. Any other pointer leaves the drag with its owner.
        let free = match (state.drag, finger) {
            (Drag::Idle, _) | (Drag::Mouse { .. }, None) => true,
            (Drag::Touch { finger: owner, .. }, Some(finger)) => owner == finger,
            (Drag::Mouse { .. }, Some(_)) | (Drag::Touch { .. }, None) => false,
        };
        if !free {
            return;
        }
        let (start_x, start_width) = (position.x, self.width);
        state.drag = match finger {
            Some(finger) => Drag::Touch {
                finger,
                start_x,
                start_width,
            },
            None => Drag::Mouse {
                start_x,
                start_width,
            },
        };
        let _ = state.focus.press(true);
        shell.capture_event();
    }
}
