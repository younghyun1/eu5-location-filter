//! The result grid: one widget owning the column header, the virtualized body and both
//! scrollbars. It borrows result IDs, dataset text, columns, sort and selection, keeps scroll,
//! hover, the pointer gesture and focus in its own tree state, and draws only visible rows and
//! columns.

mod draw_body;
mod draw_chrome;
mod draw_header;
mod geometry;
#[cfg(test)]
mod gesture_tests;
mod grid;
mod keys;
mod metrics;
mod pointer;
mod publish;
mod report;
mod state;
#[cfg(test)]
mod state_tests;
#[cfg(test)]
mod test_bench;
#[cfg(test)]
mod tests;
mod thumbs;
mod touch;
mod widget_impl;

pub(crate) use grid::ResultGrid;
pub(super) use state::GridState;
