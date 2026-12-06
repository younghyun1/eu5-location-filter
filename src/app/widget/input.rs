//! Input rules shared by the custom widgets, so the result grid, the checklists, the splitters
//! and the focus rings agree on what a wheel step, a plain key press, Space and a touch drag
//! are.

use iced::Point;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::mouse::ScrollDelta;

use crate::app::layout::TOUCH_SLOP;
use crate::app::widget::window;

/// Wheel delta in logical pixels as `(x, y)`. A non-finite component counts as zero: an offset
/// computed from it would clamp to the start of the content and jump the view there.
#[must_use]
pub(super) fn wheel_pixels(delta: ScrollDelta) -> (f32, f32) {
    let (x, y) = match delta {
        ScrollDelta::Lines { x, y } => (window::lines_to_pixels(x), window::lines_to_pixels(y)),
        ScrollDelta::Pixels { x, y } => (x, y),
    };
    let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
    (finite(x), finite(y))
}

/// Whether a key press carries no Ctrl, Alt or logo key. Widgets act only on such presses
/// (Shift is theirs to interpret), so application and system shortcuts pass through them.
#[must_use]
pub(super) fn is_plain(modifiers: Modifiers) -> bool {
    !(modifiers.control() || modifiers.alt() || modifiers.logo())
}

/// Whether a key is Space, which platforms report as the named key or as its character.
#[must_use]
pub(super) fn is_space(key: &Key) -> bool {
    matches!(key.as_ref(), Key::Named(Named::Space) | Key::Character(" "))
}

/// Decides whether a touch that began at `start` and is now at `now` has left `TOUCH_SLOP` and
/// become a drag. `None` is still a tap. `Some` holds the point the first scroll delta is
/// measured from: the press position, so the content catches up with the movement made inside
/// the slop instead of trailing the finger by it.
#[must_use]
pub(super) fn drag_origin(start: Point, now: Point) -> Option<Point> {
    if start.distance(now) > TOUCH_SLOP {
        Some(start)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use iced::Point;
    use iced::keyboard::{Key, Modifiers, key::Named};
    use iced::mouse::ScrollDelta;

    use super::{drag_origin, is_plain, is_space, wheel_pixels};
    use crate::app::layout::{TOUCH_SLOP, WHEEL_LINE_PIXELS};

    #[test]
    fn wheel_lines_and_pixels_convert_to_pixels() {
        let lines = wheel_pixels(ScrollDelta::Lines { x: 1.0, y: -2.0 });
        assert_eq!(lines, (WHEEL_LINE_PIXELS, -2.0 * WHEEL_LINE_PIXELS));
        let pixels = wheel_pixels(ScrollDelta::Pixels { x: 3.0, y: 4.5 });
        assert_eq!(pixels, (3.0, 4.5));
    }

    #[test]
    fn non_finite_wheel_components_count_as_zero() {
        let delta = wheel_pixels(ScrollDelta::Pixels {
            x: f32::NAN,
            y: f32::INFINITY,
        });
        assert_eq!(delta, (0.0, 0.0));
        let lines = wheel_pixels(ScrollDelta::Lines {
            x: f32::NEG_INFINITY,
            y: 1.0,
        });
        assert_eq!(lines, (0.0, WHEEL_LINE_PIXELS));
    }

    #[test]
    fn only_ctrl_alt_and_logo_make_a_press_not_plain() {
        assert!(is_plain(Modifiers::empty()));
        assert!(is_plain(Modifiers::SHIFT));
        assert!(!is_plain(Modifiers::CTRL));
        assert!(!is_plain(Modifiers::ALT));
        assert!(!is_plain(Modifiers::LOGO));
        assert!(!is_plain(Modifiers::SHIFT | Modifiers::CTRL));
    }

    #[test]
    fn space_is_the_named_key_or_its_character() {
        assert!(is_space(&Key::Named(Named::Space)));
        assert!(is_space(&Key::Character(" ".into())));
        assert!(!is_space(&Key::Named(Named::Enter)));
        assert!(!is_space(&Key::Character("a".into())));
    }

    #[test]
    fn a_touch_becomes_a_drag_only_past_the_slop_and_starts_from_the_press() {
        let start = Point::new(10.0, 20.0);
        assert_eq!(drag_origin(start, Point::new(13.0, 24.0)), None);
        assert_eq!(
            drag_origin(start, Point::new(10.0, 20.0 + TOUCH_SLOP)),
            None
        );
        assert_eq!(drag_origin(start, Point::new(16.0, 28.0)), Some(start));
        assert_eq!(drag_origin(start, Point::new(f32::NAN, 28.0)), None);
    }
}
