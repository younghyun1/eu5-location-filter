//! A shared link that reaches the application before its data: the first page load of a link
//! whose locale shows game text from a language pack.

use super::fixture::{LAND, korean_pack, loaded, loading};
use super::host::{korean_message, search_and_select};
use crate::AppError;
use crate::app::context::Platform;
use crate::app::handoff::Handoff;
use crate::app::message::{HostMessage, LoadMessage, Message};
use crate::app::update::update;
use crate::lang_pack::GameLanguage;

#[test]
fn a_localized_link_queued_before_the_data_waits_for_the_language_pack() -> Result<(), AppError> {
    let mut app = loading(Platform::Browser);
    // The search matches the Korean name only, so applied to English text it finds nothing and
    // the selection is lost.
    let link = search_and_select("스톡");
    let _task = update(
        &mut app,
        Message::Host(HostMessage::Update(korean_message(&link))),
    );
    assert_eq!(app.host.pending_view_state.as_deref(), Some(link.as_str()));

    // Installing the data requests the Korean pack before the queued link is tried, so the
    // link waits for the pack. The desktop loader this starts validates the embedded pack on a
    // thread whose answer is dropped with the task.
    let generation = app.load_generation;
    let _task = update(
        &mut app,
        Message::Load(LoadMessage::Finished {
            generation,
            result: Ok(Handoff::new(loaded()?)),
        }),
    );
    assert_eq!(app.packs.pending_language, Some(GameLanguage::Korean));
    assert_eq!(app.host.pending_view_state.as_deref(), Some(link.as_str()));
    assert!(app.filters.search.is_empty());
    assert_eq!(app.selection, None);
    assert_eq!(app.host.last_reported, None, "the address keeps the link");

    let _task = update(
        &mut app,
        Message::Load(LoadMessage::LanguagePackValidated {
            language: GameLanguage::Korean,
            result: Ok(Handoff::new(korean_pack()?)),
        }),
    );
    assert_eq!(app.host.pending_view_state, None);
    assert_eq!(app.filters.search, "스톡");
    assert_eq!(app.selection, Some(LAND));
    assert_eq!(app.host.last_reported.as_deref(), Some(link.as_str()));
    Ok(())
}
