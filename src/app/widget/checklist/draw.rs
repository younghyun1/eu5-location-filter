//! Drawing of the checklist. Only rows inside the visible part of the bounds are drawn, so a
//! list of thousands of options costs the same as one of seven. Quads and checkboxes share
//! one clip layer over the visible bounds; labels get a second layer over the label strip,
//! because tiny-skia ignores per-text clip bounds. Labels, quads and the thumb go through the
//! primitives the result grid uses, so both widgets place and shape text the same way.

use iced::advanced::renderer::Renderer as _;
use iced::advanced::text::{self, Renderer as _, Text};
use iced::alignment::Vertical;
use iced::{Border, Color, Pixels, Rectangle};

use super::geometry::Geometry;
use super::list::Checklist;
use super::model::ChecklistModel;
use super::state::{ChecklistState, Gesture};
use crate::app::layout::{ACTIVE_OPTION_OUTLINE, BORDER_WIDTH, CHECKBOX_SIZE, RADIUS};
use crate::app::theme::{Icon, TEXT_BODY, ThumbState};
use crate::app::view_model::CellAlign;
use crate::app::widget::paint::{self, Side, Style};

/// Size of the check glyph relative to the box, the factor iced's stock checkbox uses.
const CHECK_GLYPH_SCALE: f32 = 0.7;

impl<Message, M: ChecklistModel> Checklist<'_, Message, M> {
    /// Draws the list into `bounds`, clipped to `viewport`.
    pub(super) fn draw_list(
        &self,
        state: &ChecklistState,
        renderer: &mut iced::Renderer,
        bounds: Rectangle,
        viewport: &Rectangle,
    ) {
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let palette = self.palette;
        let count = self.model.row_count();
        let geometry = Geometry::new(bounds, self.row_height, count, self.direction.is_rtl());
        let offset = geometry.clamp(state.offset);
        let range = geometry.visible(offset, clip);
        let hovered = state.hovered.filter(|row| *row < count);
        // Shown for keyboard focus only. Focus that arrives by Tab has no active row yet;
        // outline the row Space would toggle.
        let active = if state.focus.is_visible() {
            state
                .active
                .filter(|row| *row < count)
                .or_else(|| geometry.first_visible(offset))
        } else {
            None
        };

        paint::fill_rect(renderer, Some(bounds), palette.surface);
        renderer.with_layer(clip, |renderer| {
            for row in range.start..range.end {
                let rect = geometry.row_rect(row, offset);
                let row_hovered = hovered == Some(row);
                if row_hovered {
                    paint::fill_rect(renderer, Some(rect), palette.hover(palette.surface));
                }
                self.draw_checkbox(
                    renderer,
                    &geometry,
                    rect,
                    self.model.is_checked(row),
                    row_hovered,
                    clip,
                );
                if active == Some(row) {
                    let outline = Border {
                        color: palette.accent,
                        width: ACTIVE_OPTION_OUTLINE,
                        radius: RADIUS.into(),
                    };
                    paint::fill_bordered(renderer, rect, Color::TRANSPARENT, outline);
                }
            }
            if let Some(thumb) = geometry.thumb_rect(offset, self.touch) {
                let thumb_state = match (state.gesture, state.lane_hovered) {
                    (Gesture::Thumb { .. }, _) => ThumbState::Dragged,
                    (_, true) => ThumbState::Hovered,
                    (_, false) => ThumbState::Idle,
                };
                paint::fill_thumb(renderer, thumb, clip, palette.scrollbar_thumb(thumb_state));
            }
        });

        if let Some(lane) = geometry.label_lane().intersection(&clip) {
            renderer.with_layer(lane, |renderer| {
                if count == 0 {
                    let rect = geometry.row_rect(0, 0.0);
                    let label = (self.empty_text, palette.ink_faint);
                    self.draw_label(renderer, state, &geometry, rect, label, lane);
                }
                for row in range.start..range.end {
                    let rect = geometry.row_rect(row, offset);
                    let label = (self.model.label(row), palette.ink);
                    self.draw_label(renderer, state, &geometry, rect, label, lane);
                }
            });
        }

        // Quads issued after a layer closes go back to the parent layer, which renders first, so
        // the frame gets its own last layer to stay above hovered rows.
        let frame = Border {
            color: palette.line,
            width: BORDER_WIDTH,
            radius: RADIUS.into(),
        };
        renderer.with_layer(clip, |renderer| {
            paint::fill_bordered(renderer, bounds, Color::TRANSPARENT, frame);
        });
    }

    /// Draws one checkbox: an outlined square, or an accent square with the check glyph.
    fn draw_checkbox(
        &self,
        renderer: &mut iced::Renderer,
        geometry: &Geometry,
        row: Rectangle,
        checked: bool,
        hovered: bool,
        clip: Rectangle,
    ) {
        let palette = self.palette;
        let rect = geometry.checkbox_rect(row);
        if !checked {
            let border = Border {
                color: palette.line_strong,
                width: BORDER_WIDTH,
                radius: RADIUS.into(),
            };
            paint::fill_bordered(renderer, rect, palette.surface, border);
            return;
        }
        let ground = if hovered {
            palette.accent_strong
        } else {
            palette.accent
        };
        let border = Border {
            color: ground,
            width: BORDER_WIDTH,
            radius: RADIUS.into(),
        };
        paint::fill_bordered(renderer, rect, ground, border);
        let Some(glyph_clip) = rect.intersection(&clip) else {
            return;
        };
        renderer.fill_text(
            Text {
                content: Icon::Check.glyph(self.direction).to_string(),
                bounds: rect.size(),
                size: Pixels(CHECKBOX_SIZE * CHECK_GLYPH_SCALE),
                line_height: text::LineHeight::default(),
                font: Icon::Check.font(),
                align_x: text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: text::Shaping::Auto,
                wrapping: text::Wrapping::None,
            },
            rect.center(),
            palette.on_accent(),
            glyph_clip,
        );
    }

    /// Draws a label against the inline start of the label strip: the left edge left to right,
    /// the right edge (next to the checkbox) right to left.
    fn draw_label(
        &self,
        renderer: &mut iced::Renderer,
        state: &ChecklistState,
        geometry: &Geometry,
        row: Rectangle,
        (label, color): (&str, Color),
        clip: Rectangle,
    ) {
        if label.is_empty() {
            return;
        }
        let Some(row_clip) = row.intersection(&clip) else {
            return;
        };
        let lane = geometry.label_lane();
        let area = Rectangle {
            x: lane.x,
            width: lane.width,
            ..row
        };
        let style = Style {
            font: self.font,
            size: TEXT_BODY,
            color,
        };
        let side = Side::of(CellAlign::Start, geometry.rtl);
        paint::fill_line(renderer, &state.widths, label, side, area, style, row_clip);
    }
}
