//! Gesture ownership tests against the grid's tree state: only the pointer that started a
//! gesture continues or ends it.

use iced::Point;
use iced::advanced::widget::Operation;
use iced::mouse::{self, Button};
use iced::touch::Finger;

use super::state::{Gesture, GridState, Pointer};
use super::test_bench::{
    BODY, BOUNDS, Bench, FIRST_EDGE, Published, lifted, mouse_event, moved, pressed, touch_event,
};
use crate::app::view_model::ColumnId;
use crate::app::widget::ReleaseFinger;
use crate::model::LocationId;

#[test]
fn a_second_finger_neither_moves_nor_ends_a_touch_resize() {
    let bench = Bench::new(100);
    let grid = bench.grid(None);
    let mut state = GridState::default();
    assert!(touch_event(&grid, &mut state, pressed(1, FIRST_EDGE)).is_empty());
    let resize = state.gesture;
    assert!(matches!(
        resize,
        Gesture::Resize {
            column: ColumnId::Color,
            by: Pointer::Finger(Finger(1)),
            ..
        }
    ));

    assert!(touch_event(&grid, &mut state, pressed(2, BODY)).is_empty());
    let dragged = Point::new(BODY.x + 60.0, BODY.y);
    assert!(
        touch_event(&grid, &mut state, moved(2, dragged)).is_empty(),
        "the other finger's move publishes no width"
    );
    assert!(touch_event(&grid, &mut state, lifted(2, dragged)).is_empty());
    assert_eq!(
        state.gesture, resize,
        "the other finger's lift ends nothing"
    );

    let wider = Point::new(FIRST_EDGE.x + 20.0, FIRST_EDGE.y);
    assert_eq!(
        touch_event(&grid, &mut state, moved(1, wider)),
        [Published::Resize(ColumnId::Color, 128.0)]
    );
    assert!(touch_event(&grid, &mut state, lifted(1, wider)).is_empty());
    assert_eq!(state.gesture, Gesture::Idle);
}

#[test]
fn a_second_finger_does_not_replace_a_touch_scroll() {
    let bench = Bench::new(100);
    let grid = bench.grid(None);
    let mut state = GridState::default();
    let _ = touch_event(&grid, &mut state, pressed(1, BODY));
    let _ = touch_event(&grid, &mut state, pressed(2, Point::new(500.0, 400.0)));
    assert!(matches!(
        state.gesture,
        Gesture::Touch {
            finger: Finger(1),
            axis: None,
            ..
        }
    ));
    // The second finger's lift is not a tap of the row it touched.
    assert!(touch_event(&grid, &mut state, lifted(2, Point::new(500.0, 400.0))).is_empty());
    assert_eq!(
        touch_event(&grid, &mut state, lifted(1, BODY)),
        [Published::Select(LocationId(0))]
    );
}

#[test]
fn a_lift_the_grid_never_saw_is_ended_by_the_release_operation() {
    let bench = Bench::new(100);
    let grid = bench.grid(None);
    let mut state = GridState::default();
    let _ = touch_event(&grid, &mut state, pressed(1, BODY));
    // Finger 1's lift went to a pressed button above the grid. Until something ends its
    // gesture, every other pointer is refused.
    let row_2 = Point::new(BODY.x, BODY.y + 64.0);
    let press = mouse::Event::ButtonPressed(Button::Left);
    let release = mouse::Event::ButtonReleased(Button::Left);
    assert!(mouse_event(&grid, &mut state, press, row_2).is_empty());
    let _ = mouse_event(&grid, &mut state, release, row_2);
    let _ = touch_event(&grid, &mut state, pressed(2, row_2));
    assert!(touch_event(&grid, &mut state, lifted(2, row_2)).is_empty());

    // Another finger's report ends nothing; finger 1's ends its gesture, and presses work again.
    ReleaseFinger(Finger(2)).custom(None, BOUNDS, &mut state);
    assert!(state.gesture.is_held_by_finger(Finger(1)));
    ReleaseFinger(Finger(1)).custom(None, BOUNDS, &mut state);
    assert_eq!(state.gesture, Gesture::Idle);
    assert_eq!(
        mouse_event(&grid, &mut state, press, row_2),
        [Published::Select(LocationId(2))]
    );
}

#[test]
fn other_mouse_buttons_neither_replace_nor_end_a_left_resize() {
    let bench = Bench::new(100);
    let grid = bench.grid(None);
    let mut state = GridState::default();
    let press = mouse::Event::ButtonPressed(Button::Left);
    assert!(mouse_event(&grid, &mut state, press, FIRST_EDGE).is_empty());
    let resize = state.gesture;
    assert!(matches!(
        resize,
        Gesture::Resize {
            by: Pointer::Mouse,
            ..
        }
    ));

    let middle = mouse::Event::ButtonPressed(Button::Middle);
    let _ = mouse_event(&grid, &mut state, middle, BODY);
    assert_eq!(state.gesture, resize, "a middle press starts no pan");
    for other in [Button::Right, Button::Middle] {
        let release = mouse::Event::ButtonReleased(other);
        let _ = mouse_event(&grid, &mut state, release, BODY);
        assert_eq!(state.gesture, resize, "{other:?} release");
    }

    let position = Point::new(FIRST_EDGE.x - 10.0, FIRST_EDGE.y);
    let drag = mouse::Event::CursorMoved { position };
    assert_eq!(
        mouse_event(&grid, &mut state, drag, position),
        [Published::Resize(ColumnId::Color, 98.0)]
    );
    let release = mouse::Event::ButtonReleased(Button::Left);
    let _ = mouse_event(&grid, &mut state, release, position);
    assert_eq!(state.gesture, Gesture::Idle);
}

#[test]
fn only_the_left_release_ends_a_thumb_drag_and_only_the_middle_one_a_pan() {
    let bench = Bench::new(1000);
    let grid = bench.grid(None);
    let mut state = GridState::default();
    let lane = Point::new(795.0, 100.0);
    let _ = mouse_event(
        &grid,
        &mut state,
        mouse::Event::ButtonPressed(Button::Left),
        lane,
    );
    assert!(matches!(state.gesture, Gesture::VerticalThumb { .. }));
    let _ = mouse_event(
        &grid,
        &mut state,
        mouse::Event::ButtonReleased(Button::Right),
        lane,
    );
    assert!(matches!(state.gesture, Gesture::VerticalThumb { .. }));
    let _ = mouse_event(
        &grid,
        &mut state,
        mouse::Event::ButtonReleased(Button::Left),
        lane,
    );
    assert_eq!(state.gesture, Gesture::Idle);

    let _ = mouse_event(
        &grid,
        &mut state,
        mouse::Event::ButtonPressed(Button::Middle),
        BODY,
    );
    assert!(matches!(state.gesture, Gesture::Pan { .. }));
    let _ = mouse_event(
        &grid,
        &mut state,
        mouse::Event::ButtonReleased(Button::Left),
        BODY,
    );
    assert!(matches!(state.gesture, Gesture::Pan { .. }));
    let _ = mouse_event(
        &grid,
        &mut state,
        mouse::Event::ButtonReleased(Button::Middle),
        BODY,
    );
    assert_eq!(state.gesture, Gesture::Idle);
}

#[test]
fn a_mouse_move_leaves_a_finger_gesture_alone() {
    let bench = Bench::new(100);
    let grid = bench.grid(None);
    let mut state = GridState::default();
    let _ = touch_event(&grid, &mut state, pressed(1, FIRST_EDGE));
    let position = Point::new(400.0, 10.0);
    let drag = mouse::Event::CursorMoved { position };
    assert!(mouse_event(&grid, &mut state, drag, position).is_empty());
    assert!(matches!(state.gesture, Gesture::Resize { .. }));
}
