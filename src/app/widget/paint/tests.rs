//! Label placement tests: logical sides, right-to-left detection, anchors that need no
//! measurement, and the memo of the widths that do.

use iced::Color;
use iced::advanced::text::Alignment;

use super::{Side, Style, WidthMemo, anchor, may_be_rtl, probe};
use crate::app::theme::MONO;
use crate::app::view_model::CellAlign;

#[test]
fn sides_follow_logical_alignment_and_direction() {
    assert_eq!(Side::of(CellAlign::Start, false), Side::Left);
    assert_eq!(Side::of(CellAlign::End, false), Side::Right);
    assert_eq!(Side::of(CellAlign::Start, true), Side::Right);
    assert_eq!(Side::of(CellAlign::End, true), Side::Left);
}

#[test]
fn right_to_left_detection_only_flags_rtl_scripts() {
    let cases = [
        ("", false),
        ("Paris", false),
        ("Zürich", false),
        ("Москва", false),
        ("서울", false),
        ("\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}", true),
        ("\u{05E9}\u{05DC}\u{05D5}\u{05DD}", true),
        ("12 \u{0644}\u{0627}", true),
        (
            "Isfahan \u{0627}\u{0635}\u{0641}\u{0647}\u{0627}\u{0646}",
            true,
        ),
        // Presentation forms, and the supplementary blocks beyond the basic plane.
        ("\u{FB50}", true),
        ("\u{FE8D}", true),
        ("\u{10800}", true),
        ("\u{1E900}", true),
    ];
    for (content, expected) in cases {
        assert_eq!(may_be_rtl(content), expected, "{content:?}");
    }
}

#[test]
fn left_to_right_labels_anchor_without_measuring() {
    let style = Style {
        font: MONO,
        size: 12.0,
        color: Color::BLACK,
    };
    let memo = WidthMemo::default();
    let before = probe::measured();
    let (x, align) = anchor(&memo, "1,234", Side::Right, 10.0, 110.0, style);
    assert!((x - 110.0).abs() < 1e-3);
    assert_eq!(align, Alignment::Right);
    let (x, align) = anchor(&memo, "abc", Side::Center, 10.0, 110.0, style);
    assert!((x - 60.0).abs() < 1e-3);
    assert_eq!(align, Alignment::Center);
    let (x, align) = anchor(&memo, "\u{0644}\u{0627}", Side::Left, 10.0, 110.0, style);
    assert!((x - 10.0).abs() < 1e-3);
    assert_eq!(align, Alignment::Default);
    assert_eq!(probe::measured(), before, "none of these needs a width");
}

#[test]
fn a_right_to_left_label_is_measured_once_per_memo() {
    let style = Style {
        font: MONO,
        size: 12.0,
        color: Color::BLACK,
    };
    let label = "\u{0627}\u{0644}\u{0646}\u{0648}\u{0639}";
    let memo = WidthMemo::default();
    let before = probe::measured();
    let first = anchor(&memo, label, Side::Right, 10.0, 110.0, style);
    let second = anchor(&memo, label, Side::Right, 10.0, 110.0, style);
    assert_eq!(probe::measured(), before + 1);
    assert_eq!(first, second);
    assert_eq!(first.1, Alignment::Default);
    assert!(
        first.0 < 110.0,
        "the label ends at the right edge: {}",
        first.0
    );

    // Centring the same label reuses the width; another size or label does not.
    let _ = anchor(&memo, label, Side::Center, 10.0, 110.0, style);
    assert_eq!(probe::measured(), before + 1);
    let larger = Style {
        size: 16.0,
        ..style
    };
    let _ = anchor(&memo, label, Side::Right, 10.0, 110.0, larger);
    let _ = anchor(&memo, "\u{0628}\u{0631}", Side::Right, 10.0, 110.0, style);
    assert_eq!(probe::measured(), before + 3);

    // A new memo knows nothing, and a switched-off memo measures every time.
    let fresh = WidthMemo::default();
    let _ = anchor(&fresh, label, Side::Right, 10.0, 110.0, style);
    assert_eq!(probe::measured(), before + 4);
    probe::set_bypass(true);
    let bypassed = anchor(&memo, label, Side::Right, 10.0, 110.0, style);
    probe::set_bypass(false);
    assert_eq!(probe::measured(), before + 5);
    assert_eq!(bypassed, first);
}
