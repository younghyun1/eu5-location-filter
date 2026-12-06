//! Legend of the coloured raw-material cells, shown in the wide results toolbar and at the end
//! of the column menu in the narrow layout.

use iced::alignment::Vertical;
use iced::widget::text::Wrapping;
use iced::widget::{container, space, text};
use iced::{Background, Border, Color, Element};

use super::text::mono_font;
use crate::app::context::ViewContext;
use crate::app::i18n::Text;
use crate::app::layout::{HEADER_GAP, LEGEND_MARK_SIZE, RADIUS, RANGE_GAP, inline_row};
use crate::app::message::Message;
use crate::app::theme::TEXT_CAPTION;

/// Legend: a plain colour square and a caption for food-producing goods and for gold or silver.
#[must_use]
pub(crate) fn legend<'a>(ctx: ViewContext) -> Element<'a, Message> {
    let palette = ctx.palette;
    let entries = [
        (palette.food(), Text::GridLegendFood),
        (palette.precious(), Text::GridLegendPrecious),
    ];
    let mut items: Vec<Element<'a, Message>> = Vec::with_capacity(entries.len());
    for (color, label) in entries {
        items.push(entry(ctx, color, ctx.t(label)));
    }
    inline_row(ctx.direction, items)
        .spacing(HEADER_GAP)
        .align_y(Vertical::Center)
        .into()
}

/// One legend entry in inline order: mark, then caption.
fn entry<'a>(ctx: ViewContext, color: Color, label: &'a str) -> Element<'a, Message> {
    let mark = container(space())
        .width(LEGEND_MARK_SIZE)
        .height(LEGEND_MARK_SIZE)
        .style(move |_theme| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                radius: RADIUS.into(),
                ..Border::default()
            },
            ..container::Style::default()
        });
    let caption = text(label)
        .size(TEXT_CAPTION)
        .font(mono_font(ctx, true))
        .color(ctx.palette.ink_muted)
        .wrapping(Wrapping::None);
    inline_row(ctx.direction, vec![mark.into(), caption.into()])
        .spacing(RANGE_GAP)
        .align_y(Vertical::Center)
        .into()
}
