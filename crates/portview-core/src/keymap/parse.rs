//! Parser canónico de teclas: entiende las cadenas que produce la UI.

use unicode_general_category::{GeneralCategory, get_general_category};

use super::KeymapError;

const KEY_SPACE: &str = "space";
const KEY_SHIFT_TAB: &str = "shift+tab";
const MOD_CTRL: &str = "ctrl+";
const MOD_ALT: &str = "alt+";

const KEY_ALIASES: [(&str, &str); 4] = [
    ("escape", "esc"),
    ("return", "enter"),
    ("pageup", "pgup"),
    ("pagedown", "pgdown"),
];

const NAMED_KEYS: [&str; 27] = [
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pgup",
    "pgdown",
    "enter",
    "esc",
    "tab",
    "space",
    "backspace",
    "delete",
    "insert",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "f10",
    "f11",
    "f12",
];

const SHIFT_ARROWS: [&str; 2] = ["shift+left", "shift+right"];

/// Normaliza `raw` a la forma canónica del catálogo y de la UI. Nunca falla:
/// lo no reconocido cae a minúsculas, así que `match_key` simplemente no acierta.
pub fn canonical_key(raw: &str) -> String {
    // Un espacio suelto es la tecla espacio; el resto de espaciado se recorta.
    if raw == " " {
        return KEY_SPACE.to_string();
    }

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let lower = trimmed.to_lowercase();
    if let Some((_, alias)) = KEY_ALIASES.iter().find(|(name, _)| *name == lower) {
        return (*alias).to_string();
    }

    if let Some((modifier, rune)) = split_modified_rune(trimmed) {
        return format!("{modifier}{}", simple_lowercase(rune));
    }

    // Las flechas con shift se normalizan antes del fallback genérico.
    if is_shift_arrow(trimmed) {
        return lower;
    }

    // Una runa conserva su caja: "E" y "e" son teclas distintas.
    if trimmed.chars().count() == 1 {
        return trimmed.to_string();
    }

    lower
}

/// Valida `raw` y devuelve su forma canónica. Acepta una runa imprimible, las
/// teclas con nombre, `ctrl+`/`alt+` más una runa imprimible, `shift+tab` y
/// `shift+left`/`shift+right`. Las reservadas se rechazan después, en `Apply`.
pub fn parse_key(raw: &str) -> Result<String, KeymapError> {
    let canonical = canonical_key(raw);
    if canonical.is_empty() {
        return Err(KeymapError::EmptyKey);
    }

    if is_named_key(&canonical) || is_shift_arrow(&canonical) || canonical == KEY_SHIFT_TAB {
        return Ok(canonical);
    }

    if split_modified_rune(&canonical).is_some() {
        return Ok(canonical);
    }

    let mut chars = canonical.chars();
    if let Some(rune) = chars.next()
        && chars.next().is_none()
        && is_printable(rune)
    {
        return Ok(canonical);
    }

    Err(KeymapError::InvalidKey(format!("{raw:?}")))
}

/// Equivalente a `unicode.IsPrint` de Go: letras, marcas, números, puntuación,
/// símbolos y el espacio ASCII; nunca controles, formato ni separadores.
pub fn is_printable(c: char) -> bool {
    use GeneralCategory::{
        ClosePunctuation, ConnectorPunctuation, CurrencySymbol, DashPunctuation, DecimalNumber,
        EnclosingMark, FinalPunctuation, InitialPunctuation, LetterNumber, LowercaseLetter,
        MathSymbol, ModifierLetter, ModifierSymbol, NonspacingMark, OpenPunctuation, OtherLetter,
        OtherNumber, OtherPunctuation, OtherSymbol, SpacingMark, TitlecaseLetter, UppercaseLetter,
    };

    c == ' '
        || matches!(
            get_general_category(c),
            UppercaseLetter
                | LowercaseLetter
                | TitlecaseLetter
                | ModifierLetter
                | OtherLetter
                | NonspacingMark
                | SpacingMark
                | EnclosingMark
                | DecimalNumber
                | LetterNumber
                | OtherNumber
                | ConnectorPunctuation
                | DashPunctuation
                | OpenPunctuation
                | ClosePunctuation
                | InitialPunctuation
                | FinalPunctuation
                | OtherPunctuation
                | MathSymbol
                | CurrencySymbol
                | ModifierSymbol
                | OtherSymbol
        )
}

/// Separa `ctrl+x` o `alt+x` solo cuando la cola es exactamente una runa imprimible.
fn split_modified_rune(raw: &str) -> Option<(&'static str, char)> {
    let lower = raw.to_lowercase();

    for modifier in [MOD_CTRL, MOD_ALT] {
        if !lower.starts_with(modifier) {
            continue;
        }

        let tail = raw.get(modifier.len()..)?;
        let mut chars = tail.chars();
        let rune = chars.next()?;
        if chars.next().is_some() || !is_printable(rune) {
            return None;
        }

        return Some((modifier, rune));
    }

    None
}

/// Mapeo simple de una runa (`unicode.ToLower` de Go): sin expansiones multiruna.
fn simple_lowercase(rune: char) -> char {
    rune.to_lowercase().next().unwrap_or(rune)
}

fn is_named_key(key: &str) -> bool {
    NAMED_KEYS.contains(&key)
}

/// Acepta solo `shift+left` y `shift+right`, nunca un `shift+x` genérico.
fn is_shift_arrow(key: &str) -> bool {
    SHIFT_ARROWS.contains(&key.to_lowercase().as_str())
}
