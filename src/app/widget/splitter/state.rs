//! Interaction state of one splitter: the drag and its owner, hover and focus.

use iced::advanced::widget::operation::Focusable;
use iced::touch::Finger;

use crate::app::widget::focus::Focus;

/// Drag in progress and the pointer that owns it. A drag starts only from `Idle`, so a mouse
/// press during a touch drag (or a second finger) cannot take the drag from its owner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Drag {
    /// No drag.
    #[default]
    Idle,
    /// Left mouse button drag.
    Mouse {
        /// Screen x at drag start.
        start_x: f32,
        /// Pane width at drag start.
        start_width: f32,
    },
    /// Touch drag.
    Touch {
        /// Finger that drags.
        finger: Finger,
        /// Screen x at drag start.
        start_x: f32,
        /// Pane width at drag start.
        start_width: f32,
    },
}

impl Drag {
    /// Screen x and pane width at drag start.
    #[must_use]
    pub(super) const fn origin(&self) -> Option<(f32, f32)> {
        match self {
            Self::Idle => None,
            Self::Mouse {
                start_x,
                start_width,
            }
            | Self::Touch {
                start_x,
                start_width,
                ..
            } => Some((*start_x, *start_width)),
        }
    }

    /// Whether `finger` owns the drag.
    #[must_use]
    pub(super) fn is_held_by_finger(&self, finger: Finger) -> bool {
        matches!(self, Self::Touch { finger: owner, .. } if *owner == finger)
    }
}

/// Splitter tree state.
#[derive(Debug, Default)]
pub(crate) struct SplitterState {
    /// Drag in progress.
    pub(crate) drag: Drag,
    /// Pointer over the hit area.
    pub(crate) hovered: bool,
    /// Keyboard focus and whether the accent line is shown for it.
    pub(crate) focus: Focus,
}

impl SplitterState {
    /// Whether the line is drawn in its active style.
    pub(super) fn is_active(&self) -> bool {
        !matches!(self.drag, Drag::Idle) || self.hovered || self.focus.is_visible()
    }
}

impl SplitterState {
    /// Ends the drag `finger` holds, for a lift that a layer above the splitter captured before
    /// the splitter could see it. A mouse drag stays.
    pub(crate) fn release_finger(&mut self, finger: Finger) {
        if self.drag.is_held_by_finger(finger) {
            self.drag = Drag::Idle;
        }
    }
}

impl Focusable for SplitterState {
    fn is_focused(&self) -> bool {
        self.focus.is_focused()
    }

    fn focus(&mut self) {
        Focusable::focus(&mut self.focus);
    }

    fn unfocus(&mut self) {
        Focusable::unfocus(&mut self.focus);
    }
}
