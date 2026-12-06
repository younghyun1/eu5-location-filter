//! Results toolbar: legend, Columns button, and Show details while the detail pane is hidden.

use iced::alignment::Vertical;
use iced::widget::{Column, container, rule, space};
use iced::{Element, Length, Padding};

use crate::app::context::ViewContext;
use crate::app::i18n::Text;
use crate::app::ids;
use crate::app::layout::{
    BORDER_WIDTH, BUTTON_WIDTH, GRID_TOOLBAR_HEIGHT, NARROW_PADDING_INLINE, NARROW_TOOLBAR_HEIGHT,
    TOOLBAR_GAP, TOOLBAR_PADDING_INLINE, inline_row,
};
use crate::app::message::{Message, OverlayMessage, PaneMessage};
use crate::app::panes::controls::{legend, text_button};
use crate::app::state::Surface;
use crate::app::theme::{self, ButtonKind};

/// Toolbar above the grid; the narrow layout drops the legend. `detail_hidden` adds Show
/// details in the wide layout, and `column_menu_open` draws the Columns button as the open
/// menu's opener.
#[must_use]
pub(crate) fn view<'a>(
    ctx: ViewContext,
    detail_hidden: bool,
    column_menu_open: bool,
) -> Element<'a, Message> {
    let palette = ctx.palette;
    let narrow = ctx.is_narrow();
    let (height, inset) = if narrow {
        (NARROW_TOOLBAR_HEIGHT, NARROW_PADDING_INLINE)
    } else {
        (GRID_TOOLBAR_HEIGHT, TOOLBAR_PADDING_INLINE)
    };

    // The legend takes the space the buttons leave and clips when there is not enough, so the
    // buttons never move.
    let leading: Element<'a, Message> = if narrow {
        space::horizontal().into()
    } else {
        container(legend(ctx))
            .width(Length::Fill)
            .align_x(ctx.direction.start())
            .center_y(Length::Fill)
            .clip(true)
            .into()
    };
    let row = inline_row(
        ctx.direction,
        vec![
            leading,
            buttons(ctx, detail_hidden && !narrow, column_menu_open),
        ],
    )
    .spacing(TOOLBAR_GAP)
    .align_y(Vertical::Center)
    .padding(Padding::from([0.0, inset]))
    .width(Length::Fill)
    .height(Length::Fill);
    let bar = container(row)
        .width(Length::Fill)
        .height(height - BORDER_WIDTH)
        .style(move |_theme| theme::toolbar(palette));
    let line = rule::horizontal(BORDER_WIDTH).style(move |_theme| theme::rule(palette, false));
    Column::new()
        .push(bar)
        .push(line)
        .width(Length::Fill)
        .into()
}

/// The Columns button followed by the Show details slot. The slot is always there, empty
/// while the detail pane is docked, so the Columns button keeps its place among its siblings
/// in both directions and with it its keyboard focus when Show details comes or goes. The gap
/// before Show details is padding on the slot's content, so an empty slot takes no room.
fn buttons<'a>(
    ctx: ViewContext,
    show_details: bool,
    column_menu_open: bool,
) -> Element<'a, Message> {
    let columns_kind = if column_menu_open {
        ButtonKind::Primary
    } else {
        ButtonKind::Secondary
    };
    let columns = text_button(
        ctx,
        ctx.t(Text::GridColumns),
        columns_kind,
        BUTTON_WIDTH,
        Some(Message::Overlay(OverlayMessage::Toggle(
            Surface::ColumnMenu,
        ))),
    )
    .id(ids::COLUMNS_BUTTON);
    let details: Element<'a, Message> = if show_details {
        let button = text_button(
            ctx,
            ctx.t(Text::GridShowDetails),
            ButtonKind::Secondary,
            BUTTON_WIDTH,
            Some(Message::Pane(PaneMessage::SetDetailHidden(false))),
        )
        .id(ids::SHOW_DETAILS_BUTTON);
        container(button)
            .padding(ctx.direction.pad_start(TOOLBAR_GAP))
            .into()
    } else {
        space().into()
    };
    inline_row(ctx.direction, vec![columns.into(), details])
        .align_y(Vertical::Center)
        .into()
}

#[cfg(test)]
mod tests {
    use iced::Element;

    use super::view;
    use crate::app::context::{Platform, ViewContext};
    use crate::app::i18n::Locale;
    use crate::app::layout::{Direction, LayoutMode};
    use crate::app::message::Message;
    use crate::app::theme::PALETTE_DARK;

    #[test]
    fn toolbar_builds_for_every_state() {
        for direction in [Direction::Ltr, Direction::Rtl] {
            for mode in [LayoutMode::Wide, LayoutMode::Narrow] {
                for (hidden, open) in [(false, false), (true, false), (true, true)] {
                    let ctx = ViewContext {
                        palette: PALETTE_DARK,
                        locale: Locale::EnUs,
                        direction,
                        mode,
                        platform: Platform::Desktop,
                    };
                    let _: Element<'_, Message> = view(ctx, hidden, open);
                }
            }
        }
    }
}
