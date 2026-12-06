//! Interaction state kept in the grid's widget tree between frames.

use std::cell::RefCell;

use iced::Point;
use iced::advanced::mouse::Click;
use iced::advanced::widget::operation::Focusable;
use iced::keyboard::Modifiers;
use iced::mouse::Button;
use iced::touch::Finger;

use crate::app::view_model::ColumnId;
use crate::app::widget::focus::Focus;
use crate::app::widget::paint::WidthMemo;
use crate::model::LocationId;

/// Dominant axis a touch drag locked to after `TOUCH_SLOP`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Axis {
    /// Horizontal pan.
    Horizontal,
    /// Vertical scroll.
    Vertical,
}

/// Pointer that owns a column resize.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pointer {
    /// The left mouse button.
    Mouse,
    /// One finger.
    Finger(Finger),
}

/// The pointer gesture in progress. One value holds it, so two gestures can never write the
/// offsets or a column width at once: a press starts a gesture only from `Idle`, moves continue
/// it only from the pointer that started it, and only that pointer's release ends it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Gesture {
    /// No gesture.
    #[default]
    Idle,
    /// Header edge drag of a column.
    Resize {
        /// Column being resized.
        column: ColumnId,
        /// Screen x at drag start.
        start_x: f32,
        /// Column width at drag start.
        start_width: f32,
        /// Mouse or finger that drags the edge.
        by: Pointer,
    },
    /// Left-button drag of the vertical thumb.
    VerticalThumb {
        /// Pointer offset from the thumb start.
        grab: f32,
    },
    /// Left-button drag of the horizontal thumb.
    HorizontalThumb {
        /// Pointer offset from the thumb start.
        grab: f32,
    },
    /// Middle-button pan; content follows the pointer physically in both directions.
    Pan {
        /// Previous pointer position.
        last: Point,
    },
    /// A finger on the body or a header: a tap until it leaves `TOUCH_SLOP`, then a scroll
    /// along the axis it locked to.
    Touch {
        /// Finger being tracked.
        finger: Finger,
        /// Press position, for the tap-versus-drag decision and the tapped target.
        start: Point,
        /// Previous position.
        last: Point,
        /// Locked axis once movement passed `TOUCH_SLOP`; `None` is still a tap.
        axis: Option<Axis>,
    },
}

impl Gesture {
    /// Whether a press may start a gesture.
    #[must_use]
    pub(crate) const fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    /// Whether releasing `button` ends the gesture: the left button for a mouse resize and the
    /// thumb drags, the middle button for the pan. A press of that same button while the
    /// gesture is still held means its release was lost, so it also ends the gesture.
    #[must_use]
    pub(crate) fn is_held_by_button(&self, button: Button) -> bool {
        match self {
            Self::Resize {
                by: Pointer::Mouse, ..
            }
            | Self::VerticalThumb { .. }
            | Self::HorizontalThumb { .. } => button == Button::Left,
            Self::Pan { .. } => button == Button::Middle,
            Self::Idle
            | Self::Resize {
                by: Pointer::Finger(_),
                ..
            }
            | Self::Touch { .. } => false,
        }
    }

    /// Whether `finger` owns the gesture; its lift or loss ends it.
    #[must_use]
    pub(crate) fn is_held_by_finger(&self, finger: Finger) -> bool {
        match self {
            Self::Resize {
                by: Pointer::Finger(owner),
                ..
            }
            | Self::Touch { finger: owner, .. } => *owner == finger,
            Self::Idle
            | Self::Resize {
                by: Pointer::Mouse, ..
            }
            | Self::VerticalThumb { .. }
            | Self::HorizontalThumb { .. }
            | Self::Pan { .. } => false,
        }
    }

    /// Column whose edge is being dragged, for the accent divider.
    #[must_use]
    pub(crate) const fn resized_column(&self) -> Option<ColumnId> {
        match self {
            Self::Resize { column, .. } => Some(*column),
            _ => None,
        }
    }
}

/// Grid tree state.
#[derive(Debug, Default)]
pub(crate) struct GridState {
    /// Horizontal offset from the inline start of the content.
    pub(crate) offset_x: f32,
    /// Vertical offset from the first row.
    pub(crate) offset_y: f32,
    /// Row under the pointer.
    pub(crate) hovered_row: Option<usize>,
    /// Column whose resize edge is under the pointer.
    pub(crate) hovered_edge: Option<ColumnId>,
    /// Scrollbar lane under the pointer, for the hovered thumb colour.
    pub(crate) hovered_lane: Option<Axis>,
    /// Set when layout moved the vertical offset (a replaced result set, a selection scrolled
    /// into view, fewer rows), which leaves the hovered row pointing at the row that used to be
    /// under the pointer. Layout has no cursor, so the next redraw event recomputes the hover.
    pub(crate) hover_stale: bool,
    /// Pointer gesture in progress.
    pub(crate) gesture: Gesture,
    /// Keyboard-active column; starts at the sorted column.
    pub(crate) active_column: Option<ColumnId>,
    /// Keyboard focus and whether the focus ring and active-column underline are drawn.
    pub(crate) focus: Focus,
    /// Latest modifiers, for Shift with the wheel and Shift with arrows.
    pub(crate) modifiers: Modifiers,
    /// Selection seen in the previous update, so an external selection change scrolls it into
    /// view once.
    pub(crate) last_selected: Option<LocationId>,
    /// Row index of `last_selected` when known. It is only a hint: it is checked against the
    /// borrowed IDs before use, so a changed result set costs one scan instead of a wrong row.
    pub(crate) selected_index: Option<usize>,
    /// Result revision seen in the previous layout, so a replaced result set returns the view
    /// to its top or to the selected row once.
    pub(crate) last_revision: u64,
    /// Previous left click on a row, for double-click detection.
    pub(crate) last_click: Option<Click>,
    /// Reused cell text buffer; `draw` only has shared access to the tree, hence the cell. Use
    /// `try_borrow_mut` and skip the cell on failure rather than panicking.
    pub(crate) buffer: RefCell<String>,
    /// Widths of the right-to-left labels on screen, so each is measured once, not per draw.
    pub(crate) widths: WidthMemo,
}

impl GridState {
    /// Ends the gesture `finger` holds, for a lift that a layer above the grid captured before
    /// the grid could see it. A gesture of another pointer stays.
    pub(crate) fn release_finger(&mut self, finger: Finger) {
        if self.gesture.is_held_by_finger(finger) {
            self.gesture = Gesture::Idle;
        }
    }
}

impl Focusable for GridState {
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
