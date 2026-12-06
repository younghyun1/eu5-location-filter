//! Width measurement for labels that alignment alone cannot place.

use iced::Size;
use iced::advanced::text::{Alignment, Paragraph as _, Renderer as TextRenderer, Wrapping};
use iced::alignment::Vertical;

use super::{Style, text};

/// Paragraph type of the application renderer, used only to measure right-to-left labels.
type Measure = <iced::Renderer as TextRenderer>::Paragraph;

/// Width of a label laid out within `max_width`; an infinite `max_width` measures one line.
/// This shapes the text, which the renderer's text cache does not share, so callers measure
/// only labels that may hold a right-to-left run.
pub(super) fn measured_width(content: &str, style: Style, max_width: f32) -> f32 {
    let mut probe = text(
        content,
        Size::new(max_width, f32::INFINITY),
        style,
        Alignment::Default,
        Vertical::Top,
    );
    if max_width.is_finite() {
        probe.wrapping = Wrapping::Word;
    }
    Measure::with_text(probe).min_bounds().width
}
