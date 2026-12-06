//! The dataset lifecycle: waiting, loading, failed, or ready with the loaded data.

use std::sync::Arc;

use super::DataState;
use crate::AppError;
use crate::app::i18n::Text;

/// Where the application is in getting its dataset ready. The loaded data lives inside
/// `Ready`, so it exists exactly while the interface is interactive.
///
/// `AwaitingPaint` becomes `Loading` when the first load starts: at boot on the desktop, after
/// the first painted frame in the browser. `Loading` ends in `Ready` or `Failed`. `Failed`
/// returns to `Loading` on a desktop retry or rebuild. `Ready` is never left.
pub(crate) enum Phase {
    /// No load has started; the browser waits here for its first painted frame.
    AwaitingPaint,
    /// A load is running; the loading card shows this progress.
    Loading(LoadProgress),
    /// The last load failed; the error card shows the failure.
    Failed(LoadFailure),
    /// Dataset installed and interactive. Boxed because it is far larger than the other
    /// variants.
    Ready(Box<DataState>),
}

impl Phase {
    /// Whether a dataset is installed, which is when no veil covers the interface.
    #[must_use]
    pub(crate) const fn is_ready(&self) -> bool {
        matches!(self, Self::Ready(_))
    }
}

/// Progress of a running load.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LoadProgress {
    /// Catalog text of the current stage (`load.*` or `import.*`).
    pub(crate) stage: Text,
    /// Completed fraction in `0.0..=1.0`; the bar never animates on its own.
    pub(crate) fraction: f32,
}

/// A failed load.
#[derive(Clone, Debug)]
pub(crate) struct LoadFailure {
    /// The error; its variant picks the message family and its `Display` text is the detail.
    pub(crate) error: Arc<AppError>,
}
