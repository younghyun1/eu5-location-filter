//! Virtualized checkbox list on the shared windowing core, used for facet options (thousands of
//! provinces, areas and cultures) and the column menu. Focusable: arrows, page keys, Home and
//! End move the active option and Space toggles it.

mod draw;
#[cfg(test)]
mod focus_tests;
mod geometry;
mod input;
#[cfg(test)]
mod input_tests;
mod list;
mod model;
mod state;
#[cfg(test)]
mod tests;
mod widget_impl;

pub(crate) use list::Checklist;
pub(crate) use model::ChecklistModel;
pub(super) use state::ChecklistState;
