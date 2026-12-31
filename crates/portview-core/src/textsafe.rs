//! Sanea texto no confiable antes de que llegue a la terminal o a la GUI.

use unicode_general_category::{GeneralCategory, get_general_category};

/// Reemplaza controles Cc, formato Cf y separadores U+2028/U+2029 por espacio;
/// los tabuladores pasan a cuatro espacios. Es idempotente.
pub fn sanitize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\t' {
            out.push_str("    ");
        } else if c.is_control()
            || get_general_category(c) == GeneralCategory::Format
            || c == '\u{2028}'
            || c == '\u{2029}'
        {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::sanitize;
    use unicode_general_category::{GeneralCategory, get_general_category};

    fn assert_safe(input: &str, got: &str) {
        for c in got.chars() {
            assert!(
                !(c.is_control()
                    || get_general_category(c) == GeneralCategory::Format
                    || c == '\u{2028}'
                    || c == '\u{2029}'),
                "Sanitize({input:?}) left {c:?} in {got:?}"
            );
        }
    }

    #[test]
    fn neutralizes_terminal_sequences() {
        let tests = [
            ("plain", "nginx", "nginx"),
            ("spanish", "camión", "camión"),
            ("csi", "\x1b[2Jnginx", " [2Jnginx"),
            (
                "osc52",
                "\x1b]52;c;SGVsbG8=\x07evil",
                " ]52;c;SGVsbG8= evil",
            ),
            ("c1-csi", "\u{009b}2Jevil", " 2Jevil"),
            ("bel", "a\x07b", "a b"),
            ("newline", "a\nb", "a b"),
            ("tab", "a\tb", "a    b"),
            ("bidi", "a\u{202e}b", "a b"),
            ("line-separator", "a\u{2028}b", "a b"),
            ("zero-width", "a\u{200b}b", "a b"),
        ];

        for (name, input, want) in tests {
            assert_eq!(sanitize(input), want, "{name}");
            assert_eq!(sanitize(want), want, "{name}: idempotence");
        }
    }

    #[test]
    fn leaves_no_control_or_format_runes() {
        let input =
            "\x00\x1b\x07\u{009b}\u{009d}\u{202a}\u{202e}\u{200b}\u{2028}\u{2029}\n\r\t fin";
        let got = sanitize(input);

        assert_safe(input, &got);
        assert!(
            got.contains("fin"),
            "Sanitize({input:?}) = {got:?}, want the printable text preserved"
        );
    }

    #[test]
    fn fuzz_seeds_are_sanitized_and_idempotent() {
        let seeds = [
            "nginx",
            "\x1b]52;c;SGVsbG8=\x07",
            "a\tb",
            "a\nb",
            "\u{202e}abc",
            "\u{009b}2J",
        ];
        for seed in seeds {
            let got = sanitize(seed);
            assert_safe(seed, &got);
            assert_eq!(sanitize(&got), got, "Sanitize({seed:?}) is not idempotent");
        }
    }

    #[test]
    fn empty_is_empty() {
        assert_eq!(sanitize(""), "");
    }
}
