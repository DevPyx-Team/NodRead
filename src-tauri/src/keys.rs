//! Key combinations, written as in Tauri accelerators: modifiers then a key,
//! joined by `+` (for example `Alt+Super+P`, `Shift+Space`, `ArrowRight`).
//! The same text format is used for NodRead's own shortcuts and for the keys
//! sent to reading apps.

use enigo::Key;

/// A parsed combination: modifiers (held) and the main key (tapped).
#[derive(Debug, Clone, PartialEq)]
pub struct KeyCombo {
    pub modifiers: Vec<Key>,
    pub key: Key,
}

/// Parses `Alt+Super+P`-style text. Returns `None` for unknown keys.
pub fn parse(text: &str) -> Option<KeyCombo> {
    let mut modifiers = Vec::new();
    let mut key = None;
    for part in text.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match modifier(part) {
            Some(m) => modifiers.push(m),
            None => {
                if key.is_some() {
                    return None;
                }
                key = Some(main_key(part)?);
            }
        }
    }
    Some(KeyCombo {
        modifiers,
        key: key?,
    })
}

fn modifier(name: &str) -> Option<Key> {
    Some(match name.to_ascii_lowercase().as_str() {
        "alt" | "option" => Key::Alt,
        "control" | "ctrl" => Key::Control,
        "shift" => Key::Shift,
        "super" | "meta" | "cmd" | "command" => Key::Meta,
        _ => return None,
    })
}

fn main_key(name: &str) -> Option<Key> {
    let lower = name.to_ascii_lowercase();
    Some(match lower.as_str() {
        "arrowright" | "right" => Key::RightArrow,
        "arrowleft" | "left" => Key::LeftArrow,
        "arrowup" | "up" => Key::UpArrow,
        "arrowdown" | "down" => Key::DownArrow,
        "pagedown" => Key::PageDown,
        "pageup" => Key::PageUp,
        "home" => Key::Home,
        "end" => Key::End,
        "space" => Key::Space,
        "enter" | "return" => Key::Return,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "comma" => Key::Unicode(','),
        "period" => Key::Unicode('.'),
        "slash" => Key::Unicode('/'),
        "minus" => Key::Unicode('-'),
        "equal" => Key::Unicode('='),
        "semicolon" => Key::Unicode(';'),
        "quote" => Key::Unicode('\''),
        "bracketleft" => Key::Unicode('['),
        "bracketright" => Key::Unicode(']'),
        "backslash" => Key::Unicode('\\'),
        "backquote" => Key::Unicode('`'),
        _ => {
            if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
                return function_key(n);
            }
            let mut chars = name.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            Key::Unicode(c.to_ascii_lowercase())
        }
    })
}

fn function_key(n: u8) -> Option<Key> {
    Some(match n {
        1 => Key::F1,
        2 => Key::F2,
        3 => Key::F3,
        4 => Key::F4,
        5 => Key::F5,
        6 => Key::F6,
        7 => Key::F7,
        8 => Key::F8,
        9 => Key::F9,
        10 => Key::F10,
        11 => Key::F11,
        12 => Key::F12,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modifiers_and_key() {
        let combo = parse("Alt+Super+P").unwrap();
        assert_eq!(combo.modifiers, vec![Key::Alt, Key::Meta]);
        assert_eq!(combo.key, Key::Unicode('p'));
    }

    #[test]
    fn parses_named_keys() {
        assert_eq!(parse("ArrowRight").unwrap().key, Key::RightArrow);
        assert_eq!(parse("Shift+Space").unwrap().key, Key::Space);
        assert_eq!(parse("Super+Comma").unwrap().key, Key::Unicode(','));
        assert_eq!(parse("F5").unwrap().key, Key::F5);
        assert_eq!(parse("PageDown").unwrap().key, Key::PageDown);
    }

    #[test]
    fn rejects_invalid_text() {
        assert!(parse("").is_none());
        assert!(parse("Alt+Shift").is_none());
        assert!(parse("A+B").is_none());
        assert!(parse("NotAKey").is_none());
        assert!(parse("F42").is_none());
    }
}
