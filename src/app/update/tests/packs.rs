//! Locale changes with language packs (what is relabelled, and when), fetched pack bytes, and
//! the notice a failed pack leaves.

use super::fixture::{LAND, app, korean_pack, korean_stored};
use std::sync::Arc;

use crate::AppError;
use crate::app::context::Platform;
use crate::app::handoff::Handoff;
use crate::app::i18n::{FontPack, Locale};
use crate::app::message::{GridMessage, LoadMessage, Message, SelectionSource, SettingsMessage};
use crate::app::state::{App, FontPackState, Notice, PackFailure};
use crate::app::update::packs::request_packs;
use crate::app::update::update;
use crate::app::view_model::{FacetId, FacetOptions, OptionList, build_detail};
use crate::lang_pack::{GameLanguage, Labels, encode_pack};

/// Sends one message and drops its task.
fn send(app: &mut App, message: Message) {
    let _task = update(app, message);
}

/// Language of the game text shown.
fn active(app: &App) -> Option<GameLanguage> {
    app.data().map(|data| data.engine.active_language())
}

/// Labels of a list in display order.
fn labels(list: &OptionList) -> Vec<String> {
    (0..list.len())
        .filter_map(|index| u32::try_from(index).ok())
        .map(|index| list.label(index).to_owned())
        .collect()
}

/// Puts the application in ko-KR with the Korean fixture pack installed, as after its pack
/// load. The locale is set directly, because a locale message would start a real pack load.
pub(super) fn enter_korean(app: &mut App) -> Result<(), AppError> {
    app.locale = Locale::KoKr;
    app.direction = Locale::KoKr.direction();
    app.packs.pending_language = Some(GameLanguage::Korean);
    send(
        app,
        Message::Load(LoadMessage::LanguagePackValidated {
            language: GameLanguage::Korean,
            result: Ok(Handoff::new(korean_pack()?)),
        }),
    );
    Ok(())
}

fn missing_data() -> AppError {
    AppError::InvalidData("no dataset is installed".to_owned())
}

#[test]
fn leaving_a_pack_language_relabels_everything_in_english() -> Result<(), AppError> {
    let mut app = app(Platform::Desktop)?;
    send(
        &mut app,
        Message::Grid(GridMessage::Select {
            id: LAND,
            source: SelectionSource::Pointer,
        }),
    );
    enter_korean(&mut app)?;
    assert_eq!(active(&app), Some(GameLanguage::Korean));
    let topography = app
        .data()
        .map(|data| labels(data.options.get(FacetId::Topography)));
    assert!(topography.is_some_and(|labels| labels.iter().any(|label| label.contains("평원"))));
    let name = app.detail.as_ref().map(|detail| detail.name.as_str());
    assert_eq!(name, Some("스톡홀름"));

    send(
        &mut app,
        Message::Settings(SettingsMessage::Locale(Locale::EnUs)),
    );
    assert_eq!(app.locale, Locale::EnUs);
    assert_eq!(active(&app), Some(GameLanguage::English));
    let Some(data) = app.data() else {
        return Err(missing_data());
    };
    let english = Labels::new(&data.dataset, None);
    let fresh = FacetOptions::build(english, Locale::EnUs, &data.facet_symbols);
    for facet in FacetId::ALL {
        let shown = data.options.get(facet);
        assert_eq!(labels(shown), labels(fresh.get(facet)), "{facet:?}");
    }
    // Each group lists every option of its rebuilt list again.
    for group in &app.facets {
        let options = data.options.get(group.facet);
        assert_eq!(group.visible.len(), options.len(), "{:?}", group.facet);
    }
    assert_eq!(app.detail, build_detail(english, Locale::EnUs, LAND));
    Ok(())
}

#[test]
fn a_locale_change_relabels_at_once_while_its_pack_is_loading() -> Result<(), AppError> {
    let mut app = app(Platform::Desktop)?;
    // The pack counts as already requested, so the locale message starts no loader thread.
    app.packs.pending_language = Some(GameLanguage::Korean);
    send(
        &mut app,
        Message::Settings(SettingsMessage::Locale(Locale::KoKr)),
    );
    assert_eq!(app.locale, Locale::KoKr);
    assert_eq!(active(&app), Some(GameLanguage::English));
    let Some(data) = app.data() else {
        return Err(missing_data());
    };
    let korean = FacetOptions::build(data.engine.labels(), Locale::KoKr, &data.facet_symbols);
    let english = FacetOptions::build(data.engine.labels(), Locale::EnUs, &data.facet_symbols);
    // The catalog labels are already Korean although the game text is still English.
    let kinds = labels(data.options.get(FacetId::Kind));
    assert_eq!(kinds, labels(korean.get(FacetId::Kind)));
    assert_ne!(kinds, labels(english.get(FacetId::Kind)));
    Ok(())
}

/// The Korean pack arriving validated, as a retry delivers it.
fn korean_arrives(app: &mut App) -> Result<(), AppError> {
    app.packs.pending_language = Some(GameLanguage::Korean);
    send(
        app,
        Message::Load(LoadMessage::LanguagePackValidated {
            language: GameLanguage::Korean,
            result: Ok(Handoff::new(korean_pack()?)),
        }),
    );
    Ok(())
}

#[test]
fn a_pack_that_loads_on_a_retry_takes_its_notice_away() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    // Set directly: a locale message would start a real pack load.
    app.locale = Locale::KoKr;
    send(
        &mut app,
        Message::Load(LoadMessage::LanguagePackFetched {
            language: GameLanguage::Korean,
            result: Err(Arc::new(AppError::Fetch("offline".to_owned()))),
        }),
    );
    assert_eq!(app.overlay.notice, Some(Notice::LanguagePack));
    assert_eq!(
        app.packs.language_failure(GameLanguage::Korean),
        Some(PackFailure::Retryable)
    );

    korean_arrives(&mut app)?;
    assert_eq!(active(&app), Some(GameLanguage::Korean));
    assert_eq!(app.packs.language_failure(GameLanguage::Korean), None);
    assert_eq!(app.overlay.notice, None);
    Ok(())
}

#[test]
fn a_loaded_pack_leaves_a_notice_about_something_else() -> Result<(), AppError> {
    // The bar has one slot: a font notice is not about the language pack that just loaded.
    let mut app = app(Platform::Browser)?;
    app.locale = Locale::KoKr;
    app.overlay.notice = Some(Notice::FontPack);
    korean_arrives(&mut app)?;
    assert_eq!(active(&app), Some(GameLanguage::Korean));
    assert_eq!(app.overlay.notice, Some(Notice::FontPack));

    // Nor is a language notice about the font that just loaded.
    app.overlay.notice = Some(Notice::LanguagePackMismatch);
    send(
        &mut app,
        Message::Load(LoadMessage::FontPackLoaded {
            pack: FontPack::PlexSansKr,
            result: Ok(()),
        }),
    );
    assert_eq!(app.overlay.notice, Some(Notice::LanguagePackMismatch));
    Ok(())
}

/// Delivers a font pack result.
fn font_result(app: &mut App, pack: FontPack, result: Result<(), AppError>) {
    send(
        app,
        Message::Load(LoadMessage::FontPackLoaded {
            pack,
            result: result.map_err(Arc::new),
        }),
    );
}

#[test]
fn a_stale_font_that_loads_keeps_the_notice_of_the_current_locales_failed_font()
-> Result<(), AppError> {
    // The site moved from ja-JP to ar while the Japanese face was still downloading, and the
    // Arabic face failed first.
    let mut app = app(Platform::Browser)?;
    app.locale = Locale::Ar;
    font_result(
        &mut app,
        FontPack::NotoSansArabic,
        Err(AppError::Fetch("offline".to_owned())),
    );
    assert_eq!(app.overlay.notice, Some(Notice::FontPack));
    font_result(&mut app, FontPack::PlexSansJp, Ok(()));
    assert_eq!(
        app.overlay.notice,
        Some(Notice::FontPack),
        "the Arabic text still lacks its face"
    );

    // The Arabic face loads on a later attempt, and the notice goes.
    font_result(&mut app, FontPack::NotoSansArabic, Ok(()));
    assert_eq!(app.overlay.notice, None);
    Ok(())
}

#[test]
fn a_stale_font_that_fails_raises_no_notice_and_is_requested_again_when_needed()
-> Result<(), AppError> {
    // The site moved from ja-JP to ar while the Japanese face was still downloading, and the
    // Japanese file turned out to be empty, which would fail the same way every time.
    let mut app = app(Platform::Browser)?;
    app.locale = Locale::Ar;
    let pack = FontPack::PlexSansJp;
    let empty = || Err(AppError::InvalidData("empty".to_owned()));
    app.packs.set_font(pack, FontPackState::Pending);
    font_result(&mut app, pack, empty());
    assert_eq!(app.overlay.notice, None, "no Arabic text needs that face");
    assert_eq!(app.packs.font(pack), FontPackState::Idle);

    // Back in ja-JP the face is needed again, so it is requested, and this failure counts.
    app.locale = Locale::JaJp;
    let _task = request_packs(&mut app);
    assert_eq!(app.packs.font(pack), FontPackState::Pending);
    font_result(&mut app, pack, empty());
    assert_eq!(app.overlay.notice, Some(Notice::FontPack));
    assert_eq!(
        app.packs.font(pack),
        FontPackState::Failed(PackFailure::Permanent)
    );
    Ok(())
}

/// Fetched bytes for the Korean pack arriving in an application that waits for it.
fn korean_bytes_arrive(app: &mut App, bytes: Vec<u8>) {
    app.locale = Locale::KoKr;
    app.packs.pending_language = Some(GameLanguage::Korean);
    send(
        app,
        Message::Load(LoadMessage::LanguagePackFetched {
            language: GameLanguage::Korean,
            result: Ok(Arc::new(bytes)),
        }),
    );
}

#[test]
fn fetched_pack_bytes_are_validated_and_installed() -> Result<(), AppError> {
    let mut app = app(Platform::Browser)?;
    korean_bytes_arrive(&mut app, encode_pack(&korean_stored())?);
    assert_eq!(active(&app), Some(GameLanguage::Korean));
    assert_eq!(app.packs.pending_language, None);
    assert_eq!(app.overlay.notice, None);
    Ok(())
}

#[test]
fn fetched_bytes_keep_their_failure_classes() -> Result<(), AppError> {
    // Bytes that are no pack would fail again, so they are a permanent failure.
    let mut broken = app(Platform::Browser)?;
    korean_bytes_arrive(&mut broken, b"not a pack".to_vec());
    assert_eq!(active(&broken), Some(GameLanguage::English));
    assert_eq!(broken.overlay.notice, Some(Notice::LanguagePack));
    assert_eq!(
        broken.packs.language_failure(GameLanguage::Korean),
        Some(PackFailure::Permanent)
    );

    // A pack of another data build is a mismatch, which has its own notice.
    let mut stale = app(Platform::Browser)?;
    let mut other = korean_stored();
    other.build_id = other.build_id.wrapping_add(1);
    korean_bytes_arrive(&mut stale, encode_pack(&other)?);
    assert_eq!(active(&stale), Some(GameLanguage::English));
    assert_eq!(stale.overlay.notice, Some(Notice::LanguagePackMismatch));
    assert_eq!(
        stale.packs.language_failure(GameLanguage::Korean),
        Some(PackFailure::Mismatch)
    );
    Ok(())
}
