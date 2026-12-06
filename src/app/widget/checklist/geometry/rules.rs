//! Key navigation of the checklist.

/// A keyboard move of the active option.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app::widget::checklist) enum Nav {
    /// ArrowUp.
    Previous,
    /// ArrowDown.
    Next,
    /// PageUp.
    PageUp,
    /// PageDown.
    PageDown,
    /// Home.
    First,
    /// End.
    Last,
}

/// New active row after a move from `current`, clamped to the rows; `None` without rows.
/// The caller passes the row it draws as active, so a move after a Tab focus starts from the
/// outlined row.
#[must_use]
pub(in crate::app::widget::checklist) fn navigate(
    current: usize,
    nav: Nav,
    count: usize,
    page: usize,
) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let target = match nav {
        Nav::First => 0,
        Nav::Last => last,
        Nav::Previous => current.saturating_sub(1),
        Nav::Next => current.saturating_add(1),
        Nav::PageUp => current.saturating_sub(page),
        Nav::PageDown => current.saturating_add(page),
    };
    Some(target.min(last))
}
