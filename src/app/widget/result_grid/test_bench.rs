//! Fixture of the grid interaction tests: the data a grid borrows, what it published, and
//! event delivery the way the widget's `update` does it.

use iced::advanced::Shell;
use iced::mouse::{self, Cursor};
use iced::touch::{self, Finger};
use iced::{Point, Rectangle};

use super::grid::ResultGrid;
use super::metrics::Metrics;
use super::state::GridState;
use super::{pointer, touch as grid_touch};
use crate::app::view_model::{ColumnId, Columns, SortState, test_context, test_dataset};
use crate::model::{Dataset, LocationId};

pub(super) const BOUNDS: Rectangle = Rectangle {
    x: 0.0,
    y: 0.0,
    width: 800.0,
    height: 600.0,
};
/// Inline end edge of the first default column, in the header.
pub(super) const FIRST_EDGE: Point = Point::new(118.0, 10.0);
/// A point in the body, on the first row.
pub(super) const BODY: Point = Point::new(300.0, 50.0);

/// What the grid published.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Published {
    Select(LocationId),
    Sort(ColumnId),
    Resize(ColumnId, f32),
    Detail(LocationId),
}

/// The data a grid borrows: a dataset for cell text, result IDs and default columns.
pub(super) struct Bench {
    dataset: Dataset,
    ids: Vec<LocationId>,
    columns: Columns,
}

impl Bench {
    pub(super) fn new(rows: u32) -> Self {
        Self {
            dataset: test_dataset(),
            ids: (0..rows).map(LocationId).collect(),
            columns: Columns::default(),
        }
    }

    pub(super) fn grid(&self, selected: Option<LocationId>) -> ResultGrid<'_, Published> {
        ResultGrid::new(
            &self.ids,
            test_context(&self.dataset),
            &self.columns,
            SortState::default(),
            selected,
        )
        .on_select(|id, _source| Published::Select(id))
        .on_sort(Published::Sort)
        .on_resize(Published::Resize)
        .on_show_detail(Published::Detail)
    }
}

/// Delivers one mouse event the way the widget's `update` does.
pub(super) fn mouse_event(
    grid: &ResultGrid<'_, Published>,
    state: &mut GridState,
    event: mouse::Event,
    at: Point,
) -> Vec<Published> {
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let metrics = Metrics::new(grid, BOUNDS, state);
    pointer::handle(
        grid,
        state,
        &metrics,
        &event,
        Cursor::Available(at),
        &mut shell,
    );
    messages
}

/// Delivers the redraw event that precedes every frame, with the pointer at `at`.
pub(super) fn redraw_event(grid: &ResultGrid<'_, Published>, state: &mut GridState, at: Point) {
    let mut messages: Vec<Published> = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let metrics = Metrics::new(grid, BOUNDS, state);
    pointer::redraw(state, &metrics, Cursor::Available(at), &mut shell);
}

/// Delivers one touch event the way the widget's `update` does, with the cursor at the touch as
/// the window places it.
pub(super) fn touch_event(
    grid: &ResultGrid<'_, Published>,
    state: &mut GridState,
    event: touch::Event,
) -> Vec<Published> {
    let position = match event {
        touch::Event::FingerPressed { position, .. }
        | touch::Event::FingerMoved { position, .. }
        | touch::Event::FingerLifted { position, .. }
        | touch::Event::FingerLost { position, .. } => position,
    };
    touch_event_under(grid, state, event, Cursor::Available(position))
}

/// Delivers one touch event with the window's cursor in the state `cursor` describes, such as
/// levitated by a layer above the grid.
pub(super) fn touch_event_under(
    grid: &ResultGrid<'_, Published>,
    state: &mut GridState,
    event: touch::Event,
    cursor: Cursor,
) -> Vec<Published> {
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let metrics = Metrics::new(grid, BOUNDS, state);
    grid_touch::handle(grid, state, &metrics, &event, cursor, &mut shell);
    messages
}

pub(super) fn pressed(finger: u64, position: Point) -> touch::Event {
    touch::Event::FingerPressed {
        id: Finger(finger),
        position,
    }
}

pub(super) fn moved(finger: u64, position: Point) -> touch::Event {
    touch::Event::FingerMoved {
        id: Finger(finger),
        position,
    }
}

pub(super) fn lifted(finger: u64, position: Point) -> touch::Event {
    touch::Event::FingerLifted {
        id: Finger(finger),
        position,
    }
}
