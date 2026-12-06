//! Scrollbar thumb drags: grabbing a thumb or the track around it, and the scroll offset a
//! dragged thumb position stands for.

use iced::Point;

use super::metrics::Metrics;
use super::state::{Gesture, GridState};
use crate::app::layout::SCROLLBAR_MIN_THUMB;
use crate::app::widget::window;

/// Starts a vertical thumb drag; a press on the track first centres the thumb on the pointer.
pub(super) fn grab_vertical(state: &mut GridState, metrics: &Metrics, point: Point) {
    let Some(thumb) = metrics.vertical_thumb(metrics.offset_y) else {
        return;
    };
    let along = point.y - metrics.frame.vertical_lane.y;
    let grab = if along >= thumb.start && along <= thumb.start + thumb.length {
        along - thumb.start
    } else {
        state.offset_y = vertical_offset(metrics, along - thumb.length / 2.0);
        thumb.length / 2.0
    };
    state.gesture = Gesture::VerticalThumb { grab };
}

/// Starts a horizontal thumb drag, measured from the inline start of the lane.
pub(super) fn grab_horizontal(state: &mut GridState, metrics: &Metrics, point: Point) {
    let Some(thumb) = metrics.horizontal_thumb(metrics.offset_x) else {
        return;
    };
    let along = metrics.frame.lane_inline(point.x);
    let grab = if along >= thumb.start && along <= thumb.start + thumb.length {
        along - thumb.start
    } else {
        state.offset_x = horizontal_offset(metrics, along - thumb.length / 2.0);
        thumb.length / 2.0
    };
    state.gesture = Gesture::HorizontalThumb { grab };
}

/// Vertical offset for a thumb start along the body height.
pub(super) fn vertical_offset(metrics: &Metrics, start: f32) -> f32 {
    let track = metrics.frame.body.height;
    let offset = window::offset_for_thumb(
        start,
        metrics.content_height(),
        track,
        track,
        SCROLLBAR_MIN_THUMB,
    );
    metrics.clamp_y(offset)
}

/// Horizontal offset for a thumb start along the body width.
pub(super) fn horizontal_offset(metrics: &Metrics, start: f32) -> f32 {
    let track = metrics.frame.body.width;
    let content = metrics.strip.content_width();
    metrics.clamp_x(window::offset_for_thumb(
        start,
        content,
        track,
        track,
        SCROLLBAR_MIN_THUMB,
    ))
}
