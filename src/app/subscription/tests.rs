//! Subscription mapping tests: keyboard commands, Escape, finger lifts and window size.

use iced::event::{self, Event};
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key, Location, Modifiers};
use iced::{Size, window};

use super::{command_for, escape, finger_ended, key_command, window_size};
use crate::app::message::{KeyCommand, Message};

fn press(key: Key, code: Code, modifiers: Modifiers, repeat: bool) -> keyboard::Event {
    keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        physical_key: Physical::Code(code),
        location: Location::Standard,
        modifiers,
        text: None,
        repeat,
    }
}

fn command(event: keyboard::Event) -> Option<KeyCommand> {
    match key_command(event) {
        Some(Message::Key(command)) => Some(command),
        Some(_) | None => None,
    }
}

#[test]
fn tab_moves_focus_both_ways() {
    let tab = || Key::Named(Named::Tab);
    assert_eq!(
        command(press(tab(), Code::Tab, Modifiers::default(), false)),
        Some(KeyCommand::FocusNext)
    );
    assert_eq!(
        command(press(tab(), Code::Tab, Modifiers::SHIFT, true)),
        Some(KeyCommand::FocusPrevious)
    );
    assert_eq!(
        command(press(tab(), Code::Tab, Modifiers::ALT, false)),
        None
    );
}

#[test]
fn f6_cycles_regions() {
    let f6 = || Key::Named(Named::F6);
    assert_eq!(
        command(press(f6(), Code::F6, Modifiers::default(), false)),
        Some(KeyCommand::NextRegion)
    );
    assert_eq!(
        command(press(f6(), Code::F6, Modifiers::SHIFT, false)),
        Some(KeyCommand::PreviousRegion)
    );
}

#[test]
fn search_shortcut_works_on_latin_and_cyrillic_layouts() {
    let chord = if cfg!(target_os = "macos") {
        Modifiers::LOGO
    } else {
        Modifiers::CTRL
    };
    let latin = Key::Character("f".into());
    let cyrillic = Key::Character("а".into());
    assert_eq!(
        command_for(&latin, Physical::Code(Code::KeyF), chord),
        Some(KeyCommand::FocusSearch)
    );
    assert_eq!(
        command_for(&cyrillic, Physical::Code(Code::KeyF), chord),
        Some(KeyCommand::FocusSearch)
    );
    assert_eq!(
        command_for(&latin, Physical::Code(Code::KeyF), Modifiers::default()),
        None
    );
    assert_eq!(
        command_for(&latin, Physical::Code(Code::KeyF), chord | Modifiers::SHIFT),
        None
    );
    assert_eq!(
        command_for(
            &Key::Character("g".into()),
            Physical::Code(Code::KeyG),
            chord
        ),
        None
    );
}

#[test]
fn escape_is_left_to_the_event_listener() {
    let event = press(
        Key::Named(Named::Escape),
        Code::Escape,
        Modifiers::default(),
        false,
    );
    assert_eq!(command(event.clone()), None);
    let captured = escape(
        Event::Keyboard(event),
        event::Status::Captured,
        window::Id::unique(),
    );
    assert!(matches!(captured, Some(Message::Key(KeyCommand::Escape))));
}

#[test]
fn escape_ignores_repeats_and_releases() {
    let repeated = press(
        Key::Named(Named::Escape),
        Code::Escape,
        Modifiers::default(),
        true,
    );
    let id = window::Id::unique();
    assert!(escape(Event::Keyboard(repeated), event::Status::Ignored, id).is_none());
    let released = keyboard::Event::KeyReleased {
        key: Key::Named(Named::Escape),
        modified_key: Key::Named(Named::Escape),
        physical_key: Physical::Code(Code::Escape),
        location: Location::Standard,
        modifiers: Modifiers::default(),
    };
    assert!(escape(Event::Keyboard(released), event::Status::Ignored, id).is_none());
}

#[test]
fn every_finger_lift_and_loss_is_reported_even_when_captured() {
    let id = window::Id::unique();
    let at = iced::Point::new(10.0, 20.0);
    let finger = iced::touch::Finger(7);
    for event in [
        iced::touch::Event::FingerLifted {
            id: finger,
            position: at,
        },
        iced::touch::Event::FingerLost {
            id: finger,
            position: at,
        },
    ] {
        for status in [event::Status::Captured, event::Status::Ignored] {
            assert!(matches!(
                finger_ended(Event::Touch(event), status, id),
                Some(Message::FingerEnded(ended)) if ended == finger
            ));
        }
    }
    for event in [
        iced::touch::Event::FingerPressed {
            id: finger,
            position: at,
        },
        iced::touch::Event::FingerMoved {
            id: finger,
            position: at,
        },
    ] {
        assert!(finger_ended(Event::Touch(event), event::Status::Captured, id).is_none());
    }
}

#[test]
fn window_size_follows_open_and_resize() {
    let id = window::Id::unique();
    let opened = Event::Window(window::Event::Opened {
        position: None,
        size: Size::new(360.0, 640.0),
    });
    assert!(matches!(
        window_size(opened, event::Status::Ignored, id),
        Some(Message::WindowResized(size)) if size == Size::new(360.0, 640.0)
    ));
    let resized = Event::Window(window::Event::Resized(Size::new(1200.0, 800.0)));
    assert!(matches!(
        window_size(resized, event::Status::Ignored, id),
        Some(Message::WindowResized(size)) if size == Size::new(1200.0, 800.0)
    ));
    assert!(
        window_size(
            Event::Window(window::Event::Focused),
            event::Status::Ignored,
            id
        )
        .is_none()
    );
}
