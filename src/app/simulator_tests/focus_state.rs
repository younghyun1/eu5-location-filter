//! Keyboard focus across view rebuilds: a control that comes or goes must not hand its
//! neighbour's focus to another control, in either direction, a control that removes itself
//! must hand its own focus to the control that takes its place, and a surface must keep its
//! state when another surface opens.

use std::sync::Arc;

use iced::advanced::widget::operation::{focusable, scope};

use super::harness::{Harness, Kept, WIDE};
use crate::AppError;
use crate::app::i18n::{FontPack, Locale};
use crate::app::ids;
use crate::app::message::{FilterMessage, LoadMessage, Message, OverlayMessage, PaneMessage};
use crate::app::state::{Notice, Surface};
use crate::app::update::update;
use crate::app::view_model::{FacetId, OptionValue};
use crate::model::LocationKind;

/// Adds the sea kind to the filters, which makes one filter field active.
fn select_sea(harness: &mut Harness) {
    harness.send(Message::Filter(FilterMessage::Toggle {
        facet: FacetId::Kind,
        value: OptionValue::Kind(LocationKind::Sea),
        selected: true,
    }));
}

/// First option of `facet`.
fn first_option(harness: &Harness, facet: FacetId) -> Result<OptionValue, AppError> {
    let value = harness
        .app
        .data()
        .and_then(|data| data.options.get(facet).value(0));
    match value {
        Some(value) => Ok(value),
        None => Err(AppError::InvalidData(format!("{facet:?} has no option"))),
    }
}

#[test]
fn clear_all_keeps_its_focus_when_the_filter_badge_disappears() -> Result<(), AppError> {
    for locale in [Locale::EnUs, Locale::Ar] {
        let mut harness = Harness::with_locale(locale, WIDE)?;
        let mut kept = Kept::new()?;
        select_sea(&mut harness);
        let _ = kept.operate(&harness.app, focusable::focus::<()>(ids::RAIL_CLEAR_ALL));

        harness.send(Message::Filter(FilterMessage::ClearAll));
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::RAIL_CLEAR_ALL), "{locale:?}");

        // The badge coming back must not move focus either.
        select_sea(&mut harness);
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::RAIL_CLEAR_ALL), "{locale:?}");
    }
    Ok(())
}

#[test]
fn the_columns_button_keeps_its_focus_when_show_details_comes_and_goes() -> Result<(), AppError> {
    for locale in [Locale::EnUs, Locale::Ar] {
        let mut harness = Harness::with_locale(locale, WIDE)?;
        let mut kept = Kept::new()?;
        let _ = kept.operate(&harness.app, focusable::focus::<()>(ids::COLUMNS_BUTTON));

        // `send` drops the focus move that hiding or showing the pane returns for the button
        // that was pressed, so this checks only that the rebuilt tree keeps the Columns button
        // in place, as when Space on the grid shows the pane or a narrow window hides it.
        for hidden in [true, false] {
            harness.send(Message::Pane(PaneMessage::SetDetailHidden(hidden)));
            let focused = kept.operate(&harness.app, focusable::find_focused());
            assert_eq!(focused, Some(ids::COLUMNS_BUTTON), "{locale:?} {hidden}");
        }
    }
    Ok(())
}

#[test]
fn a_fold_button_keeps_its_focus_when_its_group_gains_and_loses_a_selection() -> Result<(), AppError>
{
    let facet = FacetId::Continent;
    for locale in [Locale::EnUs, Locale::Ar] {
        let mut harness = Harness::with_locale(locale, WIDE)?;
        let mut kept = Kept::new()?;
        let value = first_option(&harness, facet)?;
        let _ = kept.operate(&harness.app, focusable::focus::<()>(ids::facet_fold(facet)));

        harness.send(Message::Filter(FilterMessage::Toggle {
            facet,
            value,
            selected: true,
        }));
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::facet_fold(facet)), "{locale:?} selected");

        harness.send(Message::Filter(FilterMessage::ClearFacet(facet)));
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::facet_fold(facet)), "{locale:?} cleared");
    }
    Ok(())
}

#[test]
fn clearing_a_group_returns_focus_from_its_clear_button_to_its_fold_button() -> Result<(), AppError>
{
    let facet = FacetId::Continent;
    for locale in [Locale::EnUs, Locale::Ar] {
        let mut harness = Harness::with_locale(locale, WIDE)?;
        let mut kept = Kept::new()?;
        let value = first_option(&harness, facet)?;
        harness.send(Message::Filter(FilterMessage::Toggle {
            facet,
            value,
            selected: true,
        }));
        let _ = kept.operate(
            &harness.app,
            focusable::focus::<()>(ids::facet_clear(facet)),
        );
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::facet_clear(facet)), "{locale:?} before");

        // The clear button publishes this and then disappears with the selection.
        let task = update(
            &mut harness.app,
            Message::Filter(FilterMessage::ClearFacet(facet)),
        );
        kept.run(&harness.app, task);
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::facet_fold(facet)), "{locale:?} after");
    }
    Ok(())
}

#[test]
fn hiding_and_showing_the_detail_pane_hands_focus_between_its_two_buttons() -> Result<(), AppError>
{
    for locale in [Locale::EnUs, Locale::Ar] {
        let mut harness = Harness::with_locale(locale, WIDE)?;
        let mut kept = Kept::new()?;
        let _ = kept.operate(&harness.app, focusable::focus::<()>(ids::DETAIL_HIDE));
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::DETAIL_HIDE), "{locale:?} before");

        // The hide button publishes this and then disappears with the pane.
        let task = update(
            &mut harness.app,
            Message::Pane(PaneMessage::SetDetailHidden(true)),
        );
        kept.run(&harness.app, task);
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::SHOW_DETAILS_BUTTON), "{locale:?} hidden");

        // Show details publishes this and then disappears as the pane comes back.
        let task = update(
            &mut harness.app,
            Message::Pane(PaneMessage::SetDetailHidden(false)),
        );
        kept.run(&harness.app, task);
        let focused = kept.operate(&harness.app, focusable::find_focused());
        assert_eq!(focused, Some(ids::DETAIL_HIDE), "{locale:?} shown");
    }
    Ok(())
}

#[test]
fn an_open_dialog_keeps_its_focus_when_a_notice_arrives() -> Result<(), AppError> {
    // Korean text needs the Korean face, so its failure below raises the font notice.
    let mut harness = Harness::with_locale(Locale::KoKr, WIDE)?;
    let mut kept = Kept::new()?;
    harness.send(Message::Overlay(OverlayMessage::Open(Surface::About)));
    let inside = || scope(ids::OPEN_SURFACE, focusable::count());
    let _ = kept.operate(
        &harness.app,
        scope(ids::OPEN_SURFACE, focusable::focus_next::<()>()),
    );
    let before = kept.operate(&harness.app, inside());
    assert_eq!(
        before.and_then(|count| count.focused),
        Some(0),
        "the first control of the dialog is focused"
    );

    harness.send(Message::Load(LoadMessage::FontPackLoaded {
        pack: FontPack::PlexSansKr,
        result: Err(Arc::new(AppError::Fetch("status 503".to_owned()))),
    }));
    assert_eq!(harness.app.overlay.notice, Some(Notice::FontPack));
    let after = kept.operate(&harness.app, inside());
    assert_eq!(after, before);
    Ok(())
}
