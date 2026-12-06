//! `Widget` implementation of the splitter: a fixed-width, full-height hit strip that draws its
//! centred line; `input` turns pointer, touch and arrow-key events into requested widths.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, renderer};
use iced::{Element, Event, Length, Rectangle, Size, mouse};

use super::handle::Splitter;
use super::state::{Drag, SplitterState};
use crate::app::layout::{SPLITTER_ACTIVE_LINE_WIDTH, SPLITTER_HIT_WIDTH, SPLITTER_LINE_WIDTH};

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for Splitter<'_, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(SPLITTER_HIT_WIDTH), Length::Fill)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SplitterState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SplitterState::default())
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fixed(SPLITTER_HIT_WIDTH), Length::Fill)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<SplitterState>();
        let (width, color) = if state.is_active() {
            (SPLITTER_ACTIVE_LINE_WIDTH, self.palette.accent)
        } else {
            (SPLITTER_LINE_WIDTH, self.palette.line)
        };
        let bounds = layout.bounds();
        let line = Rectangle {
            x: bounds.center_x() - width / 2.0,
            width,
            ..bounds
        };
        renderer.fill_quad(
            renderer::Quad {
                bounds: line,
                ..renderer::Quad::default()
            },
            color,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        let state = tree.state.downcast_mut::<SplitterState>();
        operation.focusable(self.id.as_ref(), layout.bounds(), state);
        // Lets `ReleaseFinger` end a touch drag whose lift a layer above captured.
        operation.custom(self.id.as_ref(), layout.bounds(), state);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<SplitterState>();
        self.handle_event(state, event, layout.bounds(), cursor, shell);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<SplitterState>();
        if !matches!(state.drag, Drag::Idle) || cursor.is_over(layout.bounds()) {
            mouse::Interaction::ResizingColumn
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, Message: 'a> From<Splitter<'a, Message>> for Element<'a, Message> {
    fn from(splitter: Splitter<'a, Message>) -> Self {
        Element::new(splitter)
    }
}
