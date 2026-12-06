//! Keyboard focus of a custom widget together with how it arrived, shared by the focus ring,
//! the splitter, the result grid and the checklist.
//!
//! The focus indicator follows the site's focus-visible rule: a mouse or touch press focuses a
//! widget so its keys work and Tab continues from it, but draws no indicator; focus from a
//! focus operation (Tab, F6, focus return) draws it, and so does a pointer-focused widget from
//! the first key it handles, because the keyboard is then in use.

use iced::advanced::widget::operation::Focusable;

/// Whether a widget has keyboard focus, and whether its focus indicator is drawn.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Focus {
    /// Not focused.
    #[default]
    None,
    /// Focused by a mouse or touch press; no indicator.
    Pointer,
    /// Focused by a focus operation, or by a press followed by a handled key; indicator drawn.
    Keyboard,
}

impl Focus {
    /// Whether the widget receives keys.
    #[must_use]
    pub(crate) const fn is_focused(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Whether the focus indicator is drawn.
    #[must_use]
    pub(crate) const fn is_visible(self) -> bool {
        matches!(self, Self::Keyboard)
    }

    /// Applies a mouse or touch press: one inside the widget focuses it without an indicator,
    /// one anywhere else unfocuses it. Returns whether the state changed, so the caller can
    /// request a redraw.
    pub(crate) fn press(&mut self, inside: bool) -> bool {
        let next = if inside { Self::Pointer } else { Self::None };
        let changed = *self != next;
        *self = next;
        changed
    }

    /// Records that the focused widget handled a key, which shows the indicator from then on.
    /// Returns whether the state changed.
    pub(crate) fn used_keyboard(&mut self) -> bool {
        let changed = matches!(self, Self::Pointer);
        if changed {
            *self = Self::Keyboard;
        }
        changed
    }
}

impl Focusable for Focus {
    fn is_focused(&self) -> bool {
        Self::is_focused(*self)
    }

    fn focus(&mut self) {
        *self = Self::Keyboard;
    }

    fn unfocus(&mut self) {
        *self = Self::None;
    }
}

#[cfg(test)]
mod tests {
    use iced::advanced::widget::operation::Focusable;

    use super::Focus;

    #[test]
    fn a_press_inside_focuses_without_an_indicator_and_one_outside_unfocuses() {
        let mut focus = Focus::None;
        assert!(focus.press(true));
        assert_eq!(focus, Focus::Pointer);
        assert!(focus.is_focused() && !focus.is_visible());
        assert!(!focus.press(true), "a second press inside changes nothing");
        assert!(focus.press(false));
        assert_eq!(focus, Focus::None);
        assert!(!focus.press(false), "a press outside an unfocused widget");
    }

    #[test]
    fn a_press_hides_the_indicator_of_keyboard_focus() {
        let mut focus = Focus::Keyboard;
        assert!(focus.press(true));
        assert_eq!(focus, Focus::Pointer);
        let mut focus = Focus::Keyboard;
        assert!(focus.press(false));
        assert_eq!(focus, Focus::None);
    }

    #[test]
    fn focus_operations_show_the_indicator() {
        let mut focus = Focus::None;
        Focusable::focus(&mut focus);
        assert_eq!(focus, Focus::Keyboard);
        assert!(Focusable::is_focused(&focus) && focus.is_visible());
        Focusable::unfocus(&mut focus);
        assert_eq!(focus, Focus::None);
        assert!(!Focusable::is_focused(&focus));
    }

    #[test]
    fn a_handled_key_shows_the_indicator_of_pointer_focus_only() {
        let mut focus = Focus::Pointer;
        assert!(focus.used_keyboard());
        assert_eq!(focus, Focus::Keyboard);
        assert!(!focus.used_keyboard());
        let mut unfocused = Focus::None;
        assert!(!unfocused.used_keyboard());
        assert_eq!(unfocused, Focus::None);
    }
}
