//! Subscriptions: window size, application keyboard commands, Escape from captured events,
//! finger lifts from captured events, animation frames only while something animates, the first
//! painted frame in the browser, and the browser host inbox.
//!
//! iced identifies a subscription by its mapping function's type, so every mapping here is a
//! fn item or a non-capturing closure.

use iced::event::{self, Event};
use iced::keyboard::{self, Key, Modifiers, key};
use iced::time::Instant;
use iced::{Subscription, touch, window};

use super::context::Platform;
use super::message::{KeyCommand, LoadMessage, Message};
use super::state::{App, Phase};

/// Every subscription the current state needs.
pub(crate) fn subscription(app: &App) -> Subscription<Message> {
    let mut subscriptions = Vec::with_capacity(7);
    subscriptions.push(event::listen_with(window_size));
    subscriptions.push(keyboard::listen().filter_map(key_command));
    subscriptions.push(event::listen_with(escape));
    subscriptions.push(event::listen_with(finger_ended));
    if is_animating(app) {
        subscriptions.push(window::frames().map(Message::Frame));
    }
    if app.platform == Platform::Browser && matches!(app.phase, Phase::AwaitingPaint) {
        subscriptions.push(window::frames().map(painted));
    }
    #[cfg(all(feature = "web", target_family = "wasm"))]
    subscriptions.push(super::host::subscription());
    Subscription::batch(subscriptions)
}

/// Whether a palette fade or drawer slide still needs frames. The time of the latest frame is
/// used: an animation started after it reads as just begun, so frames start and then advance
/// `now` until it settles.
fn is_animating(app: &App) -> bool {
    let now = app.appearance.now;
    app.appearance.fade.is_animating(now) || app.overlay.drawer_motion.is_animating(now)
}

/// The first frame drawn in the browser; decoding the embedded bundles may start.
fn painted(_at: Instant) -> Message {
    Message::Load(LoadMessage::Painted)
}

/// Logical window size. `Opened` carries the size the window starts with, which matters in
/// the browser, where the canvas can be narrow before any resize happens; `Resized` follows.
fn window_size(event: Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        Event::Window(window::Event::Opened { size, .. } | window::Event::Resized(size)) => {
            Some(Message::WindowResized(size))
        }
        _ => None,
    }
}

/// Tab, Shift+Tab, Ctrl+F or Cmd+F (matched through `Key::to_latin` so non-Latin layouts work),
/// F6 and Shift+F6 from events no widget captured. Escape is read by `escape` instead, so it
/// is never reported twice.
fn key_command(event: keyboard::Event) -> Option<Message> {
    match event {
        keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        } => command_for(&key, physical_key, modifiers).map(Message::Key),
        keyboard::Event::KeyReleased { .. } | keyboard::Event::ModifiersChanged(_) => None,
    }
}

/// The command for one key press, if it is an application shortcut.
fn command_for(key: &Key, physical_key: key::Physical, modifiers: Modifiers) -> Option<KeyCommand> {
    match key.as_ref() {
        Key::Named(key::Named::Tab) if !modifiers.control() && !modifiers.alt() => {
            Some(if modifiers.shift() {
                KeyCommand::FocusPrevious
            } else {
                KeyCommand::FocusNext
            })
        }
        Key::Named(key::Named::F6) if !modifiers.control() && !modifiers.alt() => {
            Some(if modifiers.shift() {
                KeyCommand::PreviousRegion
            } else {
                KeyCommand::NextRegion
            })
        }
        Key::Character(_) if is_search_chord(modifiers) => match key.to_latin(physical_key) {
            Some(latin) if latin.eq_ignore_ascii_case(&'f') => Some(KeyCommand::FocusSearch),
            Some(_) | None => None,
        },
        Key::Named(_) | Key::Character(_) | Key::Unidentified => None,
    }
}

/// Ctrl, or Cmd on macOS, without Alt or Shift. iced picks the command modifier by compile
/// target, and the browser build never targets macOS, so there Cmd (reported as the logo key)
/// is accepted as well.
fn is_search_chord(modifiers: Modifiers) -> bool {
    let command = modifiers.command() || (cfg!(target_family = "wasm") && modifiers.logo());
    command && !modifiers.alt() && !modifiers.shift()
}

/// Escape from every event, captured or not, because a focused text input captures it to drop
/// its own focus and the same press must still close the topmost surface. Key repeat is
/// ignored so holding Escape closes one surface.
fn escape(event: Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key::Named::Escape),
            repeat: false,
            ..
        }) => Some(Message::Key(KeyCommand::Escape)),
        _ => None,
    }
}

/// Every finger lift and loss, captured or not. A layer above a grid, checklist or splitter can
/// capture the lift of a finger that started a gesture there (iced's button takes any lift while
/// it is pressed), and the widget would then keep that gesture; the update ends it through an
/// operation. A lift the widget did see has already ended its gesture, so the operation finds
/// nothing to end.
fn finger_ended(event: Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        Event::Touch(
            touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. },
        ) => Some(Message::FingerEnded(id)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
