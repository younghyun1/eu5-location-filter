//! Width measurement for labels that alignment alone cannot place, with a small bounded memo
//! so a label that stays on screen is shaped for its width once instead of on every draw.

use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};

use iced::Size;
use iced::advanced::text::{Alignment, Paragraph as _, Renderer as TextRenderer, Wrapping};
use iced::alignment::Vertical;

use super::{Style, text};
use crate::app::theme::font_epoch;

/// Paragraph type of the application renderer, used only to measure right-to-left labels.
type Measure = <iced::Renderer as TextRenderer>::Paragraph;

/// Number of remembered widths. One frame measures the visible header titles and the cells of
/// the few columns that hold right-to-left text, most of them the same handful of words, so
/// this covers a frame with room to spare. A width that loses its slot is measured again.
const SLOTS: usize = 64;

/// One remembered width. The full hash and the text length identify the label; two different
/// labels would have to agree in both to share a width.
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    /// Whether the slot holds a width.
    filled: bool,
    /// Hash of the text, face, size, width limit and font registration count.
    key: u64,
    /// Length of the text in bytes.
    len: usize,
    /// Measured width.
    width: f32,
}

/// Fixed-size, direct-mapped memo of measured label widths, kept in a widget's tree state. It
/// never grows: a new width replaces whatever shared its slot. Entries are keyed by the font
/// registration count as well, so a script font that loads later is measured afresh.
#[derive(Debug)]
pub(crate) struct WidthMemo {
    /// `draw` only has shared access to the tree, hence the cells.
    slots: [Cell<Slot>; SLOTS],
}

impl Default for WidthMemo {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| Cell::new(Slot::default())),
        }
    }
}

impl WidthMemo {
    /// Width of a label laid out within `max_width`; an infinite `max_width` measures one
    /// line. Shapes the text only when the memo does not hold its width.
    pub(super) fn width(&self, content: &str, style: Style, max_width: f32) -> f32 {
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        style.font.hash(&mut hasher);
        style.size.to_bits().hash(&mut hasher);
        max_width.to_bits().hash(&mut hasher);
        font_epoch().hash(&mut hasher);
        let key = hasher.finish();
        // The remainder is below `SLOTS`, so it always names a slot.
        let slot = match self.slots.get((key % SLOTS as u64) as usize) {
            Some(slot) => slot,
            None => return measure(content, style, max_width),
        };
        let held = slot.get();
        if held.filled && held.key == key && held.len == content.len() && !bypassed() {
            return held.width;
        }
        let width = measure(content, style, max_width);
        slot.set(Slot {
            filled: true,
            key,
            len: content.len(),
            width,
        });
        width
    }
}

/// Shapes a label and returns its width. The renderer's text cache does not share this
/// paragraph, which is why the result is remembered.
fn measure(content: &str, style: Style, max_width: f32) -> f32 {
    #[cfg(test)]
    probe::count();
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

/// Whether the memo is switched off, which only the timing test does.
fn bypassed() -> bool {
    #[cfg(test)]
    {
        probe::bypassed()
    }
    #[cfg(not(test))]
    {
        false
    }
}

/// Test-only instruments: a count of shaping passes and a switch that turns the memo off, so
/// the timing test can compare both ways in one run.
#[cfg(test)]
pub(crate) mod probe {
    use std::cell::Cell;

    thread_local! {
        static MEASURED: Cell<usize> = const { Cell::new(0) };
        static BYPASS: Cell<bool> = const { Cell::new(false) };
    }

    /// Records one shaping pass.
    pub(super) fn count() {
        MEASURED.with(|measured| measured.set(measured.get() + 1));
    }

    /// Shaping passes on this thread so far.
    pub(crate) fn measured() -> usize {
        MEASURED.with(Cell::get)
    }

    /// Whether the memo is switched off on this thread.
    pub(super) fn bypassed() -> bool {
        BYPASS.with(Cell::get)
    }

    /// Switches the memo off or on for this thread.
    pub(crate) fn set_bypass(bypass: bool) {
        BYPASS.with(|flag| flag.set(bypass));
    }
}
