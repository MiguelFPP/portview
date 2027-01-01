//! Catálogo de temas y tokens visuales de `portview`.
//!
//! Porta `internal/tui/styles/styles.go` de `tui-port` v0.2.0: las 4 paletas
//! exactas, el catálogo en orden y los tokens equivalentes. A diferencia de Go,
//! `Tokens::apply` no muta estado global: cada vista recibe sus tokens.

use std::fmt;

use iced::Color;

/// Paleta de color seleccionable del monitor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub description: &'static str,
    pub canvas: Color,
    pub header: Color,
    pub selection: Color,
    pub divider: Color,
    pub modal: Color,
    pub foreground: Color,
    pub muted: Color,
    pub accent: Color,
    pub green: Color,
    pub red: Color,
}

/// Convierte un literal hexadecimal `0xRRGGBB` a `Color` sRGB de Iced.
const fn rgb(hex: u32) -> Color {
    Color::from_rgb8(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

/// Paletas de `styles.go`, en el mismo orden; la primera es la default.
static CATALOG: [Theme; 4] = [
    Theme {
        name: "tokyonight-night",
        description: "Tokyo Night",
        canvas: rgb(0x0f111a),
        header: rgb(0x161926),
        selection: rgb(0x1e2538),
        divider: rgb(0x1f2335),
        modal: rgb(0x1a1e2e),
        foreground: rgb(0xd8dee9),
        muted: rgb(0x565f89),
        accent: rgb(0x7aa2f7),
        green: rgb(0x9ece6a),
        red: rgb(0xf7768e),
    },
    Theme {
        name: "catppuccin-mocha",
        description: "Catppuccin Mocha",
        canvas: rgb(0x1e1e2e),
        header: rgb(0x181825),
        selection: rgb(0x313244),
        divider: rgb(0x45475a),
        modal: rgb(0x181825),
        foreground: rgb(0xcdd6f4),
        muted: rgb(0xa6adc8),
        accent: rgb(0x89b4fa),
        green: rgb(0xa6e3a1),
        red: rgb(0xf38ba8),
    },
    Theme {
        name: "dracula",
        description: "Dracula",
        canvas: rgb(0x282a36),
        header: rgb(0x21222c),
        selection: rgb(0x44475a),
        divider: rgb(0x44475a),
        modal: rgb(0x21222c),
        foreground: rgb(0xf8f8f2),
        muted: rgb(0x6272a4),
        accent: rgb(0xbd93f9),
        green: rgb(0x50fa7b),
        red: rgb(0xff5555),
    },
    Theme {
        name: "gruvbox-dark",
        description: "Gruvbox Dark",
        canvas: rgb(0x1d2021),
        header: rgb(0x282828),
        selection: rgb(0x3c3836),
        divider: rgb(0x504945),
        modal: rgb(0x282828),
        foreground: rgb(0xebdbb2),
        muted: rgb(0x928374),
        accent: rgb(0x83a598),
        green: rgb(0xb8bb26),
        red: rgb(0xfb4934),
    },
];

/// Catálogo de temas en orden de selección.
pub fn themes() -> &'static [Theme] {
    &CATALOG
}

/// Tema por defecto: Tokyo Night.
pub fn default_theme() -> Theme {
    CATALOG[0]
}

/// Resuelve un tema por su nombre exacto, ignorando espacios alrededor.
pub fn theme_by_name(name: &str) -> Option<Theme> {
    let want = name.trim();
    CATALOG.iter().copied().find(|theme| theme.name == want)
}

/// Nombres del catálogo en orden.
pub fn theme_names() -> Vec<&'static str> {
    CATALOG.iter().map(|theme| theme.name).collect()
}

/// Error de resolución de tema; su `Display` lista los nombres válidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeError {
    name: String,
}

impl ThemeError {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn valid_names(&self) -> Vec<&'static str> {
        theme_names()
    }
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "tema desconocido {:?}; disponibles: {}",
            self.name,
            theme_names().join(", ")
        )
    }
}

impl std::error::Error for ThemeError {}

/// Construye el error de tema desconocido con el mensaje de `main.go`.
pub fn unknown_theme_error(name: &str) -> ThemeError {
    ThemeError {
        name: name.to_string(),
    }
}

/// Contraste mínimo WCAG AA para texto normal.
pub const MIN_TEXT_CONTRAST: f32 = 4.5;
/// Contraste mínimo WCAG AA para componentes y objetos gráficos.
pub const MIN_NON_TEXT_CONTRAST: f32 = 3.0;

fn mix(color: Color, target: Color, t: f32) -> Color {
    Color {
        r: color.r + (target.r - color.r) * t,
        g: color.g + (target.g - color.g) * t,
        b: color.b + (target.b - color.b) * t,
        a: color.a,
    }
}

fn readable_toward(color: Color, target: Color, background: Color) -> Color {
    if color.relative_contrast(background) >= MIN_TEXT_CONTRAST {
        return color;
    }
    for step in 1..=255_u8 {
        let candidate = mix(color, target, f32::from(step) / 255.0);
        if candidate.relative_contrast(background) >= MIN_TEXT_CONTRAST {
            return candidate;
        }
    }
    target
}

impl Theme {
    /// Aclara `color` hacia el `foreground` del tema hasta alcanzar AA (4.5:1)
    /// sobre `background`.
    pub fn readable(&self, color: Color, background: Color) -> Color {
        readable_toward(color, self.foreground, background)
    }
}

/// Un token visual con los mismos componentes que un estilo de Lip Gloss.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Token {
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    /// Color del borde; `Some` implica marco redondeado.
    pub border: Option<Color>,
    pub bold: bool,
    pub rounded: bool,
}

const fn tint(fg: Color) -> Token {
    Token {
        fg: Some(fg),
        bg: None,
        border: None,
        bold: false,
        rounded: false,
    }
}

const fn tint_bold(fg: Color) -> Token {
    Token {
        bold: true,
        ..tint(fg)
    }
}

const fn fill(fg: Color, bg: Color) -> Token {
    Token {
        fg: Some(fg),
        bg: Some(bg),
        border: None,
        bold: false,
        rounded: false,
    }
}

const fn fill_bold(fg: Color, bg: Color) -> Token {
    Token {
        bold: true,
        ..fill(fg, bg)
    }
}

const fn frame(border: Color, fg: Option<Color>, bg: Option<Color>, bold: bool) -> Token {
    Token {
        fg,
        bg,
        border: Some(border),
        bold,
        rounded: true,
    }
}

/// Tokens derivados de un tema; mismos nombres semánticos que `styles.go`.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub theme: Theme,

    pub border: Token,
    pub border_focused: Token,
    pub help: Token,
    pub title: Token,
    pub tab: Token,
    pub tab_active: Token,
    pub tab_separator: Token,
    pub status: Token,
    pub help_title: Token,
    pub help_key: Token,
    pub placeholder: Token,
    pub spinner: Token,
    pub cursor: Token,
    pub meta: Token,
    pub fail: Token,
    pub good: Token,

    pub title_plain: Token,
    pub tab_plain: Token,
    pub tab_active_plain: Token,
    pub cursor_plain: Token,
    pub meta_plain: Token,
    pub header: Token,
    pub fail_plain: Token,
    pub good_plain: Token,

    pub canvas: Token,
    pub text: Token,
    pub panel_meta: Token,
    pub footer_meta: Token,
    pub title_bar: Token,
    pub title_text: Token,
    pub version_text: Token,
    pub tab_bar: Token,
    pub tab_control: Token,
    pub section_title: Token,
    pub selection: Token,
    pub selection_marker: Token,
    pub status_bar: Token,
    pub status_module: Token,
    pub status_text: Token,
    pub hint_key: Token,
    pub modal: Token,
    pub modal_title: Token,
    pub modal_hint: Token,
    pub toast: Token,
    pub toast_text: Token,
    pub toast_icon: Token,
    pub divider: Token,
    pub divider_focus: Token,
}

impl Tokens {
    /// Reconstruye todos los tokens a partir de una paleta, sin estado global.
    pub fn apply(theme: Theme) -> Self {
        let Theme {
            canvas,
            header,
            selection,
            divider,
            modal,
            foreground,
            muted,
            accent,
            green,
            red,
            ..
        } = theme;

        Self {
            theme,
            border: frame(divider, None, None, false),
            border_focused: frame(accent, None, None, false),
            help: frame(divider, Some(foreground), Some(modal), false),
            title: tint_bold(accent),
            tab: fill(muted, header),
            tab_active: fill_bold(accent, selection),
            tab_separator: fill(muted, header),
            status: fill(muted, header),
            help_title: fill_bold(accent, modal),
            help_key: fill(green, modal),
            placeholder: tint(muted),
            spinner: tint(accent),
            cursor: fill(foreground, selection),
            meta: tint(muted),
            fail: tint(red),
            good: tint(green),
            title_plain: tint_bold(accent),
            tab_plain: fill(muted, header),
            tab_active_plain: fill_bold(accent, selection),
            cursor_plain: fill(foreground, selection),
            meta_plain: tint(muted),
            header: tint(muted),
            fail_plain: tint(red),
            good_plain: tint(green),
            canvas: fill(foreground, canvas),
            text: tint(foreground),
            panel_meta: tint(muted),
            footer_meta: tint(muted),
            title_bar: fill(foreground, header),
            title_text: fill_bold(accent, header),
            version_text: fill(muted, header),
            tab_bar: fill(foreground, header),
            tab_control: fill(muted, header),
            section_title: tint_bold(accent),
            selection: fill(foreground, selection),
            selection_marker: fill(accent, selection),
            status_bar: fill(foreground, header),
            status_module: fill_bold(accent, header),
            status_text: fill(muted, header),
            hint_key: fill(green, header),
            modal: fill(foreground, modal),
            modal_title: fill_bold(accent, modal),
            modal_hint: fill(muted, modal),
            toast: frame(green, Some(foreground), Some(modal), false),
            toast_text: fill(foreground, modal),
            toast_icon: fill_bold(green, modal),
            divider: tint(divider),
            divider_focus: tint(accent),
        }
    }

    /// Variante legible de `color` sobre `background`, mezclando hacia el
    /// `foreground` del tema hasta garantizar WCAG AA.
    pub fn readable(&self, color: Color, background: Color) -> Color {
        readable_toward(color, self.theme.foreground, background)
    }
}

impl Default for Tokens {
    fn default() -> Self {
        Self::apply(default_theme())
    }
}

/// Tema de Iced equivalente a la paleta propia, sin alterar los tokens exactos.
pub fn iced_theme(theme: Theme) -> iced::Theme {
    let palette = iced::theme::Palette {
        background: theme.canvas,
        text: theme.foreground,
        primary: theme.accent,
        success: theme.green,
        // La paleta propia no define amarillo; el acento es el realce más cercano.
        warning: theme.accent,
        danger: theme.red,
    };
    iced::Theme::custom(theme.description, palette)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog() {
        let names = theme_names();
        assert_eq!(names.len(), themes().len());
        assert_eq!(themes().len(), 4);
        assert!(!names.is_empty());
        assert_eq!(
            names,
            [
                "tokyonight-night",
                "catppuccin-mocha",
                "dracula",
                "gruvbox-dark"
            ]
        );
        assert_eq!(names[0], default_theme().name);

        for theme in themes() {
            let resolved = theme_by_name(&format!(" {} ", theme.name));
            assert_eq!(resolved, Some(*theme), "ThemeByName({})", theme.name);
        }
    }

    #[test]
    fn theme_by_name_rejects_unknown() {
        assert!(theme_by_name("nope").is_none());
        assert!(theme_by_name("").is_none());
        assert!(theme_by_name("Dracula").is_none());
    }

    #[test]
    fn apply_builds_tokens() {
        let theme = themes()[1];
        let tokens = Tokens::apply(theme);

        assert_eq!(tokens.theme, theme);
        assert!(tokens.border.border.is_some(), "Border must be framed");
        assert!(tokens.border.rounded, "Border must be rounded");
        assert!(tokens.cursor_plain.fg.is_some());
        assert!(tokens.cursor_plain.bg.is_some());

        let default = Tokens::default();
        assert_eq!(default, Tokens::apply(default_theme()));
        assert_ne!(Tokens::apply(theme), default);
        assert_eq!(tokens.theme, theme);
    }

    #[test]
    fn apply_builds_the_redesign_tokens() {
        let theme = match theme_by_name("dracula") {
            Some(theme) => theme,
            None => panic!("ThemeByName dracula not found"),
        };
        let got = Tokens::apply(theme);
        let checks: [(&str, Token, Option<Color>, Option<Color>); 24] = [
            ("Canvas", got.canvas, None, Some(theme.canvas)),
            ("Text", got.text, Some(theme.foreground), None),
            ("PanelMeta", got.panel_meta, Some(theme.muted), None),
            ("FooterMeta", got.footer_meta, Some(theme.muted), None),
            ("TitleBar", got.title_bar, None, Some(theme.header)),
            (
                "TitleText",
                got.title_text,
                Some(theme.accent),
                Some(theme.header),
            ),
            (
                "VersionText",
                got.version_text,
                Some(theme.muted),
                Some(theme.header),
            ),
            ("TabBar", got.tab_bar, None, Some(theme.header)),
            (
                "TabControl",
                got.tab_control,
                Some(theme.muted),
                Some(theme.header),
            ),
            ("SectionTitle", got.section_title, Some(theme.accent), None),
            (
                "Selection",
                got.selection,
                Some(theme.foreground),
                Some(theme.selection),
            ),
            (
                "SelectionMarker",
                got.selection_marker,
                Some(theme.accent),
                Some(theme.selection),
            ),
            ("StatusBar", got.status_bar, None, Some(theme.header)),
            (
                "StatusModule",
                got.status_module,
                Some(theme.accent),
                Some(theme.header),
            ),
            (
                "StatusText",
                got.status_text,
                Some(theme.muted),
                Some(theme.header),
            ),
            (
                "HintKey",
                got.hint_key,
                Some(theme.green),
                Some(theme.header),
            ),
            ("Modal", got.modal, None, Some(theme.modal)),
            (
                "ModalTitle",
                got.modal_title,
                Some(theme.accent),
                Some(theme.modal),
            ),
            (
                "ModalHint",
                got.modal_hint,
                Some(theme.muted),
                Some(theme.modal),
            ),
            ("Toast", got.toast, None, Some(theme.modal)),
            (
                "ToastText",
                got.toast_text,
                Some(theme.foreground),
                Some(theme.modal),
            ),
            (
                "ToastIcon",
                got.toast_icon,
                Some(theme.green),
                Some(theme.modal),
            ),
            ("Divider", got.divider, Some(theme.divider), None),
            ("DividerFocus", got.divider_focus, Some(theme.accent), None),
        ];

        for (name, token, fg, bg) in checks {
            if let Some(fg) = fg {
                assert_eq!(token.fg, Some(fg), "{name} foreground");
            }
            if let Some(bg) = bg {
                assert_eq!(token.bg, Some(bg), "{name} background");
            }
        }

        assert_eq!(got.selection.fg, Some(theme.foreground));
        assert_eq!(got.selection.bg, Some(theme.selection));
        assert_eq!(got.toast.border, Some(theme.green));
        assert!(got.toast.rounded);
        assert_eq!(got.border_focused.border, Some(theme.accent));
        assert!(got.border_focused.rounded);
        assert_eq!(got.border.border, Some(theme.divider));
        assert!(got.border.rounded);
        assert_eq!(got.cursor_plain, got.cursor);
        assert_eq!(got.tab_plain, got.tab);
        assert_eq!(got.header.fg, Some(theme.muted));
    }

    #[test]
    fn contrast_meets_wcag_aa() {
        for theme in themes() {
            let tokens = Tokens::apply(*theme);
            let backgrounds = [
                ("canvas", theme.canvas),
                ("header", theme.header),
                ("selection", theme.selection),
                ("modal", theme.modal),
            ];

            for (name, bg) in backgrounds {
                let ratio = theme.foreground.relative_contrast(bg);
                assert!(
                    ratio >= MIN_TEXT_CONTRAST,
                    "{}: foreground on {name} = {ratio}",
                    theme.name
                );

                for (fg_name, color) in [
                    ("accent", theme.accent),
                    ("muted", theme.muted),
                    ("green", theme.green),
                    ("red", theme.red),
                ] {
                    let readable = theme.readable(color, bg);
                    let ratio = readable.relative_contrast(bg);
                    assert!(
                        ratio >= MIN_TEXT_CONTRAST,
                        "{}: readable {fg_name} on {name} = {ratio}",
                        theme.name
                    );
                    assert_eq!(tokens.readable(color, bg), readable);
                }
            }

            for (name, bg) in [("canvas", theme.canvas), ("header", theme.header)] {
                let ratio = theme.accent.relative_contrast(bg);
                assert!(
                    ratio >= MIN_NON_TEXT_CONTRAST,
                    "{}: focus accent on {name} = {ratio}",
                    theme.name
                );
            }
            let marker = theme.accent.relative_contrast(theme.selection);
            assert!(
                marker >= MIN_NON_TEXT_CONTRAST,
                "{}: selection marker = {marker}",
                theme.name
            );
            let toast = theme.green.relative_contrast(theme.modal);
            assert!(
                toast >= MIN_NON_TEXT_CONTRAST,
                "{}: toast border = {toast}",
                theme.name
            );
        }
    }

    #[test]
    fn unknown_theme_lists_valid_names() {
        let err = unknown_theme_error("nope");
        let message = err.to_string();
        assert!(message.contains("nope"));
        for name in theme_names() {
            assert!(message.contains(name), "error lacks {name}: {message}");
        }
        assert_eq!(err.name(), "nope");
        assert_eq!(err.valid_names(), theme_names());
        let _: &dyn std::error::Error = &err;
    }
}
