//! Interaction state kept in the checklist's widget tree.

use iced::Point;
use iced::advanced::widget::operation::Focusable;
use iced::touch::Finger;

use crate::app::widget::focus::Focus;
use crate::app::widget::paint::WidthMemo;

/// The pointer gesture in progress. One value holds it, so a thumb drag and a touch can never
/// both scroll the list, and a second finger cannot take over the first one's touch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Gesture {
    /// No gesture.
    #[default]
    Idle,
    /// Mouse drag of the scrollbar thumb.
    Thumb {
        /// Pointer offset inside the thumb.
        grab: f32,
    },
    /// A finger is down and has not left `TOUCH_SLOP`; lifting it is a tap.
    TouchTap {
        /// Finger being tracked.
        finger: Finger,
        /// Press position.
        start: Point,
        /// Row under the finger when the touch began; the tap toggles this row, so a list
        /// that moved under the finger cannot toggle a different option. `None` once the rows
        /// were replaced during the touch.
        row: Option<usize>,
    },
    /// The finger left the slop and scrolls the list.
    TouchScroll {
        /// Finger being tracked.
        finger: Finger,
        /// Previous position.
        last: Point,
    },
}

impl Gesture {
    /// Whether `finger` owns the gesture; its lift or loss ends it.
    #[must_use]
    pub(crate) fn is_held_by_finger(&self, finger: Finger) -> bool {
        match self {
            Self::TouchTap { finger: owner, .. } | Self::TouchScroll { finger: owner, .. } => {
                *owner == finger
            }
            Self::Idle | Self::Thumb { .. } => false,
        }
    }
}

/// Checklist tree state. Holds only transient interaction state, never option data.
#[derive(Debug, Default)]
pub(crate) struct ChecklistState {
    /// Vertical offset from the first row.
    pub(crate) offset: f32,
    /// Row under the pointer.
    pub(crate) hovered: Option<usize>,
    /// Keyboard-active row, outlined while the focus indicator is shown.
    pub(crate) active: Option<usize>,
    /// Keyboard focus and whether the active option is outlined.
    pub(crate) focus: Focus,
    /// Pointer gesture in progress.
    pub(crate) gesture: Gesture,
    /// Whether the pointer is over the scrollbar lane, for the thumb hover colour.
    pub(crate) lane_hovered: bool,
    /// Row count seen in the previous update, so a list whose rows were replaced returns to
    /// its top and forgets the active row.
    pub(crate) last_row_count: usize,
    /// Row revision seen in the previous update; a new one means the rows were replaced even
    /// when their number stayed.
    pub(crate) last_revision: u64,
    /// Widths of the right-to-left labels on screen, so each is measured once, not per draw.
    pub(crate) widths: WidthMemo,
}

impl ChecklistState {
    /// Ends the touch `finger` holds without tapping, for a lift that a layer above the list
    /// captured before the list could see it. A thumb drag stays.
    pub(crate) fn release_finger(&mut self, finger: Finger) {
        if self.gesture.is_held_by_finger(finger) {
            self.gesture = Gesture::Idle;
        }
    }
}

impl Focusable for ChecklistState {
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
