//! Drawing primitives shared by the result grid and the checklists: rectangles, scrollbar
//! thumbs and labels, so both widgets shape, place and clip text by one set of rules.
//!
//! Labels are drawn with infinite bounds so a narrow cell or row never wraps, and clipped by the
//! caller's layer. `fill_text` positions text by the anchor its alignment selects, and iced only
//! relayouts a single right-to-left line for `Alignment::Default` (anchored at its left edge),
//! so a right-aligned or centred label that may hold a right-to-left run is measured and drawn
//! with `Default` from the computed left edge. Measuring shapes the text a second time, so each
//! widget keeps a `WidthMemo` in its tree state and a label is measured once while it stays on
//! screen. Everything else needs no measurement.

mod measure;
#[cfg(test)]
mod tests;

use iced::advanced::renderer::{Quad, Renderer as _};
use iced::advanced::text::{Alignment, Renderer as _, Shaping, Text, Wrapping};
use iced::alignment::Vertical;
use iced::{Border, Color, Font, Pixels, Point, Rectangle, Size};

use crate::app::theme::LINE_HEIGHT;
use crate::app::view_model::CellAlign;
pub(crate) use measure::WidthMemo;
#[cfg(test)]
pub(crate) use measure::probe;

/// Screen side a label hugs inside its span.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Side {
    /// Left edge.
    Left,
    /// Centre.
    Center,
    /// Right edge.
    Right,
}

impl Side {
    /// Screen side of a logical cell alignment.
    pub(super) const fn of(align: CellAlign, rtl: bool) -> Self {
        match (align, rtl) {
            (CellAlign::Start, false) | (CellAlign::End, true) => Self::Left,
            (CellAlign::Start, true) | (CellAlign::End, false) => Self::Right,
        }
    }
}

/// Font, size and colour of one label.
#[derive(Clone, Copy, Debug)]
pub(super) struct Style {
    /// Face.
    pub(super) font: Font,
    /// Size in logical pixels.
    pub(super) size: f32,
    /// Colour.
    pub(super) color: Color,
}

/// Fills a rectangle when there is one.
pub(super) fn fill_rect(renderer: &mut iced::Renderer, bounds: Option<Rectangle>, color: Color) {
    if let Some(bounds) = bounds {
        fill_bordered(renderer, bounds, color, Border::default());
    }
}

/// Fills a rectangle with a border, drawn inside its bounds, and corner radius.
pub(super) fn fill_bordered(
    renderer: &mut iced::Renderer,
    bounds: Rectangle,
    color: Color,
    border: Border,
) {
    renderer.fill_quad(
        Quad {
            bounds,
            border,
            ..Quad::default()
        },
        color,
    );
}

/// Fills one scrollbar thumb with fully rounded ends when any of it is inside `clip`; the
/// caller's layer does the clipping.
pub(super) fn fill_thumb(
    renderer: &mut iced::Renderer,
    bounds: Rectangle,
    clip: Rectangle,
    color: Color,
) {
    if bounds.intersection(&clip).is_none() {
        return;
    }
    let radius = bounds.width.min(bounds.height) / 2.0;
    let border = Border {
        radius: radius.into(),
        ..Border::default()
    };
    fill_bordered(renderer, bounds, color, border);
}

/// Whether text may hold a right-to-left run: Hebrew, Arabic, Syriac, Thaana, NKo and their
/// presentation forms, and the historic right-to-left blocks. ASCII text returns at once.
pub(super) fn may_be_rtl(content: &str) -> bool {
    !content.is_ascii()
        && content.chars().any(|character| {
            matches!(
                character,
                '\u{0590}'..='\u{08FF}'
                    | '\u{FB1D}'..='\u{FDFF}'
                    | '\u{FE70}'..='\u{FEFF}'
                    | '\u{10800}'..='\u{10FFF}'
                    | '\u{1E800}'..='\u{1EFFF}'
            )
        })
}

/// Text value with the shared shaping, wrapping and line height. The face goes through
/// `font_for_text` and the line height through `cached_line_height`, so every label a widget
/// draws or measures picks its font and its text-cache key the same way.
fn text<C: AsRef<str>>(
    content: C,
    bounds: Size,
    style: Style,
    align_x: Alignment,
    align_y: Vertical,
) -> Text<C, Font> {
    let font = crate::app::theme::font_for_text(style.font, content.as_ref());
    Text {
        content,
        bounds,
        size: Pixels(style.size),
        line_height: crate::app::theme::cached_line_height(LINE_HEIGHT),
        font,
        align_x,
        align_y,
        shaping: Shaping::Auto,
        wrapping: Wrapping::None,
    }
}

/// Anchor x and alignment that put a label against `side` of `left..right`. `memo` holds the
/// widths of the labels that need measuring.
pub(super) fn anchor(
    memo: &WidthMemo,
    content: &str,
    side: Side,
    left: f32,
    right: f32,
    style: Style,
) -> (f32, Alignment) {
    match side {
        Side::Left => (left, Alignment::Default),
        Side::Right if !may_be_rtl(content) => (right, Alignment::Right),
        Side::Center if !may_be_rtl(content) => ((left + right) / 2.0, Alignment::Center),
        Side::Right => (
            right - memo.width(content, style, f32::INFINITY),
            Alignment::Default,
        ),
        Side::Center => {
            let width = memo.width(content, style, f32::INFINITY);
            ((left + right - width) / 2.0, Alignment::Default)
        }
    }
}

/// Draws one line of text against `side` of `area`, vertically centred in it, clipped to `clip`
/// (which only clips on wgpu; callers also wrap it in a layer).
pub(super) fn fill_line(
    renderer: &mut iced::Renderer,
    memo: &WidthMemo,
    content: &str,
    side: Side,
    area: Rectangle,
    style: Style,
    clip: Rectangle,
) {
    let (x, align_x) = anchor(memo, content, side, area.x, area.x + area.width, style);
    renderer.fill_text(
        text(
            content.to_owned(),
            Size::new(f32::INFINITY, area.height),
            style,
            align_x,
            Vertical::Center,
        ),
        Point::new(x, area.center_y()),
        style.color,
        clip,
    );
}

/// Where and how wide a block of wrapping text is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Block {
    /// Horizontal centre.
    pub(super) center_x: f32,
    /// Top edge.
    pub(super) top: f32,
    /// Width the text wraps within.
    pub(super) width: f32,
}

/// Draws wrapping text centred horizontally in `block`.
pub(super) fn fill_block(
    renderer: &mut iced::Renderer,
    memo: &WidthMemo,
    content: &str,
    block: Block,
    style: Style,
    clip: Rectangle,
) {
    let Block {
        center_x,
        top,
        width,
    } = block;
    let (x, align_x) = if may_be_rtl(content) {
        (
            center_x - memo.width(content, style, width) / 2.0,
            Alignment::Default,
        )
    } else {
        (center_x, Alignment::Center)
    };
    let mut wrapped = text(
        content.to_owned(),
        Size::new(width, clip.height),
        style,
        align_x,
        Vertical::Top,
    );
    wrapped.wrapping = Wrapping::Word;
    renderer.fill_text(wrapped, Point::new(x, top), style.color, clip);
}
