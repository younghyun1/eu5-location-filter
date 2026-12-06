//! Ends touch gestures whose lift the widget that owns them never saw.
//!
//! A widget sees a finger's lift only when no layer above it captured the event first, and
//! iced's button captures any lift while it is pressed, whichever finger lifted. With one finger
//! scrolling the grid and another on the notice bar's Dismiss button, the first finger's lift
//! goes to the button. The grid, the checklists and the splitters let only the finger that
//! started a gesture end it, so they would keep that gesture and refuse every later press until
//! the same finger identifier came back, which in a browser never happens. The application
//! therefore listens to every lift and loss, captured or not, and runs [`ReleaseFinger`] over
//! the interface, which ends any gesture that finger still holds.

use std::any::Any;

use iced::Rectangle;
use iced::advanced::widget::Operation;
use iced::touch::Finger;
use iced::widget::Id;

use super::checklist::ChecklistState;
use super::result_grid::GridState;
use super::splitter::SplitterState;

/// Operation that ends the gesture of one finger in every grid, checklist and splitter. A
/// gesture of another finger or of the mouse is left alone, so a second pointer still cannot
/// end or redirect a gesture it does not own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ReleaseFinger(pub(crate) Finger);

impl Operation for ReleaseFinger {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(grid) = state.downcast_mut::<GridState>() {
            grid.release_finger(self.0);
        } else if let Some(list) = state.downcast_mut::<ChecklistState>() {
            list.release_finger(self.0);
        } else if let Some(splitter) = state.downcast_mut::<SplitterState>() {
            splitter.release_finger(self.0);
        }
    }
}
