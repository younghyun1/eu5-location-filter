//! Custom widgets: the virtualized result grid and checklist on a shared windowing core, with
//! shared drawing primitives, input rules and focus state; the pane splitter; and the focus ring
//! that makes stock controls keyboard operable.

mod anchor;
pub(crate) mod checklist;
mod focus;
mod focus_ring;
mod input;
mod paint;
mod release;
pub(crate) mod result_grid;
mod splitter;
pub(crate) mod window;
#[cfg(test)]
mod window_span_tests;
#[cfg(test)]
mod window_tests;

pub(crate) use anchor::anchor;
pub(crate) use checklist::{Checklist, ChecklistModel};
pub(crate) use focus_ring::{FocusRing, focus_ring};
#[cfg(test)]
pub(crate) use paint::probe as measure_probe;
pub(crate) use release::ReleaseFinger;
pub(crate) use result_grid::ResultGrid;
pub(crate) use splitter::Splitter;
