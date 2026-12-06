//! Transient surfaces, notices and keyboard focus bookkeeping.

use iced::Animation;
use iced::animation::Easing;
use iced::widget::Id;

use crate::app::layout::Drawer;
use crate::app::theme::drawer_duration;

/// Menus and dialogs; at most one is open at a time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Surface {
    /// Column visibility popover under the results toolbar.
    ColumnMenu,
    /// Desktop Language menu.
    LanguageMenu,
    /// Desktop Appearance menu.
    AppearanceMenu,
    /// About dialog over a scrim.
    About,
}

/// Non-modal message under the header; the interface keeps working underneath.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Notice {
    /// A language pack failed to load; English names are shown.
    LanguagePack,
    /// A language pack belongs to another data build and was not used.
    LanguagePackMismatch,
    /// A font pack failed to load; some text may not display.
    FontPack,
}

/// Open surfaces and their animation.
#[derive(Clone, Debug)]
pub(crate) struct OverlayState {
    /// Open menu or dialog.
    pub(crate) surface: Option<Surface>,
    /// Whether the About dialog shows the full licence texts.
    pub(crate) licenses_expanded: bool,
    /// Notice bar content.
    pub(crate) notice: Option<Notice>,
    /// Drawer slide and scrim fade; `true` is open. Durations are zero with reduced motion.
    pub(crate) drawer_motion: Animation<bool>,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self {
            surface: None,
            licenses_expanded: false,
            notice: None,
            drawer_motion: drawer_animation(false, false),
        }
    }
}

/// Where the narrow-layout drawer is in its life, read from `PaneState::drawer` and the drawer
/// animation by `App::drawer_phase`.
///
/// Opening moves `Closed` (or a drawer caught sliding out) to `Open`. Closing moves `Open` to
/// `Closing`, which becomes `Closed` when the slide ends, or at once with reduced motion. A
/// switch to the wide layout moves either straight to `Closed`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DrawerPhase {
    /// No drawer is drawn.
    Closed,
    /// The drawer is open or sliding in: it holds keyboard focus and Escape closes it.
    Open(Drawer),
    /// The drawer is sliding out. It and its scrim are still drawn over the header, but it no
    /// longer holds focus.
    Closing(Drawer),
}

impl DrawerPhase {
    /// The drawer when it is open, which is when it holds keyboard focus.
    #[must_use]
    pub(crate) const fn open(self) -> Option<Drawer> {
        match self {
            Self::Open(drawer) => Some(drawer),
            Self::Closed | Self::Closing(_) => None,
        }
    }
}

/// Drawer animation resting at `open`, with the slide duration for the motion setting. The
/// duration is fixed when the animation is built, so a motion change rebuilds it.
#[must_use]
pub(crate) fn drawer_animation(open: bool, reduced_motion: bool) -> Animation<bool> {
    Animation::new(open)
        .duration(drawer_duration(reduced_motion))
        .easing(Easing::EaseOutCubic)
}

/// Keyboard regions F6 cycles through, in order.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum FocusRegion {
    /// Search and header buttons.
    #[default]
    Header,
    /// Filter rail.
    Rail,
    /// Results toolbar and grid.
    Grid,
    /// Detail pane.
    Detail,
}

/// Focus bookkeeping the runtime does not keep.
#[derive(Clone, Debug, Default)]
pub(crate) struct FocusState {
    /// Region of the last focus move made by the application.
    pub(crate) region: FocusRegion,
    /// Opener of the open surface or drawer, focused again when it closes.
    pub(crate) return_to: Option<Id>,
}
