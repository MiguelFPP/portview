//! Adaptador de eventos de teclado de Iced al keymap canónico.

use iced::keyboard::{self, Key, Modifiers, key::Named};

use portview_core::keymap::parse_key;

/// Tecla canónica que viaja por `Message::Key`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyInput {
    pub key: String,
}

impl KeyInput {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into() }
    }

    pub fn as_str(&self) -> &str {
        &self.key
    }
}

/// Traduce un evento de teclado de Iced a una clave canónica.
pub fn key_input(event: &keyboard::Event) -> Option<KeyInput> {
    let keyboard::Event::KeyPressed {
        key,
        modifiers,
        text,
        ..
    } = event
    else {
        return None;
    };

    match key {
        Key::Named(named) => named_key(*named, *modifiers).map(KeyInput::new),
        Key::Character(raw) => {
            character_key(raw.as_str(), text.as_deref(), *modifiers).map(KeyInput::new)
        }
        Key::Unidentified => character_key("", text.as_deref(), *modifiers).map(KeyInput::new),
    }
}

fn named_key(named: Named, modifiers: Modifiers) -> Option<String> {
    let key = match named {
        Named::Enter => "enter",
        Named::Escape => "esc",
        Named::Tab if modifiers.shift() => "shift+tab",
        Named::Tab => "tab",
        Named::Space => "space",
        Named::Backspace => "backspace",
        Named::Delete => "delete",
        Named::Insert => "insert",
        Named::ArrowUp => "up",
        Named::ArrowDown => "down",
        Named::ArrowLeft if modifiers.shift() => "shift+left",
        Named::ArrowRight if modifiers.shift() => "shift+right",
        Named::ArrowLeft => "left",
        Named::ArrowRight => "right",
        Named::Home => "home",
        Named::End => "end",
        Named::PageUp => "pgup",
        Named::PageDown => "pgdown",
        Named::F1 => "f1",
        Named::F2 => "f2",
        Named::F3 => "f3",
        Named::F4 => "f4",
        Named::F5 => "f5",
        Named::F6 => "f6",
        Named::F7 => "f7",
        Named::F8 => "f8",
        Named::F9 => "f9",
        Named::F10 => "f10",
        Named::F11 => "f11",
        Named::F12 => "f12",
        _ => return None,
    };
    Some(key.to_string())
}

fn character_key(raw: &str, text: Option<&str>, modifiers: Modifiers) -> Option<String> {
    let ch = single_printable(text).or_else(|| single_printable(Some(raw)))?;
    if modifiers.control() {
        parse_key(&format!("ctrl+{ch}")).ok()
    } else if modifiers.alt() {
        parse_key(&format!("alt+{ch}")).ok()
    } else {
        parse_key(&ch.to_string()).ok()
    }
}

fn single_printable(value: Option<&str>) -> Option<char> {
    let value = value?;
    let mut chars = value.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    parse_key(&ch.to_string()).ok()?;
    Some(ch)
}

#[cfg(test)]
mod tests {
    use iced::keyboard::{
        self, Key, Modifiers,
        key::{Named, NativeCode, Physical},
    };
    use iced_test::core::SmolStr;
    use portview_core::keymap::{Action, Registry, Scope};

    use super::{KeyInput, key_input};

    fn pressed(key: Key, text: Option<&str>, modifiers: Modifiers) -> keyboard::Event {
        keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Unidentified(NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers,
            text: text.map(SmolStr::new),
            repeat: false,
        }
    }

    fn mapped(event: keyboard::Event) -> Option<KeyInput> {
        key_input(&event)
    }

    fn named(named: Named) -> keyboard::Event {
        pressed(Key::Named(named), None, Modifiers::NONE)
    }

    fn character(value: &str, text: Option<&str>, modifiers: Modifiers) -> keyboard::Event {
        pressed(Key::Character(value.into()), text, modifiers)
    }

    #[test]
    fn iced_events_map_to_canonical_keys() {
        let named_cases = [
            (Named::Enter, "enter"),
            (Named::Escape, "esc"),
            (Named::Tab, "tab"),
            (Named::Space, "space"),
            (Named::Backspace, "backspace"),
            (Named::Delete, "delete"),
            (Named::Insert, "insert"),
            (Named::ArrowUp, "up"),
            (Named::ArrowDown, "down"),
            (Named::ArrowLeft, "left"),
            (Named::ArrowRight, "right"),
            (Named::Home, "home"),
            (Named::End, "end"),
            (Named::PageUp, "pgup"),
            (Named::PageDown, "pgdown"),
            (Named::F1, "f1"),
            (Named::F2, "f2"),
            (Named::F3, "f3"),
            (Named::F4, "f4"),
            (Named::F5, "f5"),
            (Named::F6, "f6"),
            (Named::F7, "f7"),
            (Named::F8, "f8"),
            (Named::F9, "f9"),
            (Named::F10, "f10"),
            (Named::F11, "f11"),
            (Named::F12, "f12"),
        ];
        for (input, want) in named_cases {
            assert_eq!(mapped(named(input)), Some(KeyInput::new(want)), "{input:?}");
        }

        assert_eq!(
            mapped(pressed(Key::Named(Named::Tab), None, Modifiers::SHIFT)),
            Some(KeyInput::new("shift+tab"))
        );
        assert_eq!(
            mapped(pressed(
                Key::Named(Named::ArrowLeft),
                None,
                Modifiers::SHIFT
            )),
            Some(KeyInput::new("shift+left"))
        );
        assert_eq!(
            mapped(pressed(
                Key::Named(Named::ArrowRight),
                None,
                Modifiers::SHIFT
            )),
            Some(KeyInput::new("shift+right"))
        );
        assert_eq!(
            mapped(pressed(
                Key::Named(Named::Space),
                Some(" "),
                Modifiers::NONE
            )),
            Some(KeyInput::new("space"))
        );

        assert_eq!(
            mapped(character("a", Some("a"), Modifiers::NONE)),
            Some(KeyInput::new("a"))
        );
        assert_eq!(
            mapped(character("Q", Some("Q"), Modifiers::NONE)),
            Some(KeyInput::new("Q"))
        );
        assert_eq!(
            mapped(character("?", Some("?"), Modifiers::SHIFT)),
            Some(KeyInput::new("?"))
        );
        assert_eq!(
            mapped(character("s", Some("s"), Modifiers::CTRL)),
            Some(KeyInput::new("ctrl+s"))
        );
        assert_eq!(
            mapped(character("c", None, Modifiers::CTRL)),
            Some(KeyInput::new("ctrl+c"))
        );
        assert_eq!(
            mapped(character("x", Some("x"), Modifiers::ALT)),
            Some(KeyInput::new("alt+x"))
        );
        assert_eq!(
            mapped(character("ñ", Some("ñ"), Modifiers::NONE)),
            Some(KeyInput::new("ñ"))
        );

        assert_eq!(
            mapped(keyboard::Event::KeyReleased {
                key: Key::Named(Named::Enter),
                modified_key: Key::Named(Named::Enter),
                physical_key: Physical::Unidentified(NativeCode::Unidentified),
                location: keyboard::Location::Standard,
                modifiers: Modifiers::NONE,
            }),
            None
        );
        assert_eq!(
            mapped(keyboard::Event::ModifiersChanged(Modifiers::CTRL)),
            None
        );
        assert_eq!(mapped(named(Named::F13)), None);

        let keys = Registry::default();
        let ctrl_c = mapped(character("c", None, Modifiers::CTRL)).expect("ctrl+c");
        assert_eq!(
            keys.match_key(Scope::Root, ctrl_c.as_str()),
            Some(Action::Quit)
        );
        let help = mapped(character("?", Some("?"), Modifiers::SHIFT)).expect("?");
        assert_eq!(
            keys.match_key(Scope::Root, help.as_str()),
            Some(Action::Help)
        );
        let filter = mapped(character("/", Some("/"), Modifiers::NONE)).expect("/");
        assert_eq!(
            keys.match_key(Scope::Ports, filter.as_str()),
            Some(Action::PortsFilter)
        );
        let grow = mapped(pressed(
            Key::Named(Named::ArrowRight),
            None,
            Modifiers::SHIFT,
        ))
        .expect("shift+right");
        assert_eq!(
            keys.match_key(Scope::Root, grow.as_str()),
            Some(Action::SplitGrow)
        );
    }
}
