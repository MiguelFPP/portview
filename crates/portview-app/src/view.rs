//! Geometría pura en celdas lógicas y shell estática de Iced.
//!
//! `Layout`/`Geometry` portan `internal/tui/app/layout.go` y `model.go` de
//! `tui-port` v0.2.0. `shell` compone la ventana con widgets nativos de Iced y
//! los `Tokens` del tema; en 0.1.7 no hay ventana real ni composition root, por
//! lo que la shell es una vista estática (sin datos del host ni mensajes).

use std::fmt;

use iced::font::Weight;
use iced::widget::{Column, button, container, mouse_area, opaque, row, space, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Fill, Font, Length, Shadow};
use portview_core::domain::Counts;
use portview_core::keymap::{Action, Registry, Scope};
use portview_core::textsafe::sanitize;

use crate::app::{App, Message as AppMessage, ModalFocus, MouseInput, PendingSignal, WheelInput};
use crate::components::WheelDirection;
use crate::theme::Tokens;

pub const TITLE_LABEL: &str = "portview — monitor de puertos";
pub const MODULE_LABEL: &str = "portview";

pub const MIN_WIDTH: usize = 40;
pub const MIN_HEIGHT: usize = 10;
pub const HEADER_ROWS: usize = 2;
pub const FOOTER_ROWS: usize = 1;
pub const MIN_TABLE: usize = 40;
pub const TABLE_PERCENT: usize = 62;
pub const MIN_INSPECTOR: usize = 24;
pub const SPLIT_STEP: usize = 2;
pub const BORDER_SIDE: usize = 1;
pub const OVERLAY_CHROME: usize = 6;

pub const TAB_COUNT: usize = 3;
pub const TAB_LABELS: [&str; TAB_COUNT] = [" 1 Listen ", " 2 Conectadas ", " 3 Todas "];
pub const TAB_SEPARATOR: &str = "│";
pub const DIVIDER_GLYPH: &str = "│";
pub const TAB_CONTROLS: &str = "? ayuda  , config  ";
pub const COLLAPSE_SHOWN: &str = "[>]";
pub const COLLAPSE_HIDDEN: &str = "[<]";

pub const COLUMN_HEADERS: [&str; 5] = ["PROTO", "ENDPOINT", "ESTADO", "PROCESO", "RSS"];
pub const SELECTION_MARKER: &str = "▏";
pub const DETAIL_TITLE: &str = "detalle · socket";
pub const DETAIL_PLACEHOLDER: &str = "selecciona un puerto";
pub const MODAL_TITLE: &str = "confirmar señal";
pub const MODAL_WARNING: &str = "esta acción no se puede deshacer";
pub const MODAL_CANCEL_LABEL: &str = "cancelar";
pub const TOAST_PREFIX: &str = "aviso: ";
pub const STATUS_SEPARATOR: &str = " · ";
pub const MIN_STATUS_SUMMARY: usize = 24;
pub const INSPECTOR_FOOTER: &str = "↑↓ mover · pgup/pgdn página";

/// Pestaña superior; filtra la misma tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Listen,
    Connected,
    All,
}

impl Tab {
    pub const ALL: [Tab; TAB_COUNT] = [Tab::Listen, Tab::Connected, Tab::All];

    pub fn index(self) -> usize {
        match self {
            Tab::Listen => 0,
            Tab::Connected => 1,
            Tab::All => 2,
        }
    }

    /// Etiqueta sin los espacios de relleno de `TAB_LABELS`.
    pub fn label(self) -> &'static str {
        match self {
            Tab::Listen => "1 Listen",
            Tab::Connected => "2 Conectadas",
            Tab::All => "3 Todas",
        }
    }

    /// Scope de la tabla que filtra esta pestaña.
    pub fn scope(self) -> portview_core::domain::Scope {
        match self {
            Tab::Listen => portview_core::domain::Scope::Listen,
            Tab::Connected => portview_core::domain::Scope::Connected,
            Tab::All => portview_core::domain::Scope::All,
        }
    }
}

impl fmt::Display for Tab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Panel que recibe el teclado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    #[default]
    Table,
    Inspector,
}

/// Rectángulo en celdas lógicas (x, y, ancho, alto).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Rect {
    pub const ZERO: Rect = Rect {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };

    pub const fn new(x: usize, y: usize, width: usize, height: usize) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub const fn contains(&self, x: usize, y: usize) -> bool {
        !self.is_empty()
            && x >= self.x
            && x < self.x + self.width
            && y >= self.y
            && y < self.y + self.height
    }
}

/// Entrada de geometría: tamaño de ventana y estado del split.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layout {
    pub width: usize,
    pub height: usize,
    pub split_width: usize,
    pub inspector_collapsed: bool,
}

impl Layout {
    pub const fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            split_width: 0,
            inspector_collapsed: false,
        }
    }

    pub const fn with_split(mut self, split_width: usize, inspector_collapsed: bool) -> Self {
        self.split_width = split_width;
        self.inspector_collapsed = inspector_collapsed;
        self
    }

    pub fn geometry(&self) -> Geometry {
        Geometry::compute(
            self.width,
            self.height,
            self.split_width,
            self.inspector_collapsed,
        )
    }
}

/// Geometría calculada de las bandas y paneles, en celdas lógicas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub width: usize,
    pub height: usize,
    pub body_height: usize,
    pub split: bool,
    pub collapsed: bool,
    pub table_width: usize,
    pub table_content_width: usize,
    pub table_rect: Rect,
    /// Bounds del detalle, incluida su forma oculta cuando no hay split.
    pub detail_rect: Rect,
    /// Bounds clicables del detalle; vacío si está oculto o minimizado.
    pub inspector_rect: Rect,
    pub splitter_rect: Rect,
    pub collapse_rect: Rect,
    pub tab_rects: [Rect; TAB_COUNT],
}

impl Geometry {
    pub fn compute(
        window_width: usize,
        window_height: usize,
        explicit_split: usize,
        collapsed: bool,
    ) -> Self {
        let (width, height) = canvas(window_width, window_height);
        let body = body_height(height);
        let split = can_split(width, explicit_split, collapsed);
        let table_width = if split {
            table_width_now(width, explicit_split, collapsed)
        } else {
            width
        };
        let table_content_width = if split {
            table_width.saturating_sub(2)
        } else {
            table_width
        };
        let table_rect = Rect::new(0, HEADER_ROWS, table_content_width, body);

        let detail_rect = if split {
            Rect::new(
                table_width + 1,
                HEADER_ROWS,
                width.saturating_sub(table_width + 1),
                body,
            )
        } else {
            // Un panel oculto o estrecho conserva la geometría de su forma visible.
            let hidden_width = split_width(width, explicit_split);
            Rect::new(
                hidden_width,
                HEADER_ROWS,
                width.saturating_sub(hidden_width),
                body,
            )
        };
        let inspector_rect = if split { detail_rect } else { Rect::ZERO };

        Self {
            width,
            height,
            body_height: body,
            split,
            collapsed,
            table_width,
            table_content_width,
            table_rect,
            detail_rect,
            inspector_rect,
            splitter_rect: splitter_bounds(split, table_width, body),
            collapse_rect: collapse_bounds(width, collapsed),
            tab_rects: mark_tabs(width),
        }
    }

    pub fn splitter_bounds(&self) -> Rect {
        self.splitter_rect
    }

    pub fn collapse_bounds(&self) -> Rect {
        self.collapse_rect
    }

    pub fn collapse_label(&self) -> &'static str {
        collapse_label(self.collapsed)
    }

    pub fn mark_tabs(&self) -> [Rect; TAB_COUNT] {
        self.tab_rects
    }

    pub fn tab_at(&self, x: usize, y: usize) -> Option<Tab> {
        Tab::ALL
            .into_iter()
            .find(|tab| self.tab_rects[tab.index()].contains(x, y))
    }

    pub fn panel_at(&self, x: usize, y: usize) -> Option<Focus> {
        if self.table_rect.contains(x, y) {
            return Some(Focus::Table);
        }
        if !self.collapsed && self.inspector_rect.contains(x, y) {
            return Some(Focus::Inspector);
        }
        None
    }

    pub fn on_splitter(&self, x: usize, y: usize) -> bool {
        self.split && self.splitter_rect.contains(x, y)
    }

    pub fn on_collapse(&self, x: usize, y: usize) -> bool {
        self.collapse_rect.contains(x, y)
    }
}

/// Lienzo mínimo de 40×10 celdas.
pub fn canvas(width: usize, height: usize) -> (usize, usize) {
    (width.max(MIN_WIDTH), height.max(MIN_HEIGHT))
}

/// Alto del cuerpo tras las bandas de título/pestañas y estado.
pub fn body_height(height: usize) -> usize {
    height.saturating_sub(HEADER_ROWS + FOOTER_ROWS)
}

fn clamp(value: usize, low: usize, high: usize) -> usize {
    if high < low {
        return low;
    }
    value.clamp(low, high)
}

/// Ancho de la tabla: explícito o 62 %, con mínimos de tabla y detalle.
pub fn split_width(total: usize, explicit: usize) -> usize {
    let reserve = if explicit == 0 {
        total * TABLE_PERCENT / 100
    } else {
        explicit
    };
    let max_table = total.saturating_sub(MIN_INSPECTOR + 1).max(MIN_TABLE);
    let table = clamp(reserve, MIN_TABLE, max_table);

    clamp(table, 0, total)
}

/// Ancho actual de la tabla; el detalle minimizado cede todo el ancho.
pub fn table_width_now(width: usize, explicit: usize, collapsed: bool) -> usize {
    if collapsed {
        width
    } else {
        split_width(width, explicit)
    }
}

/// Indica si el cuerpo se divide en tabla + divisor + detalle.
pub fn can_split(width: usize, explicit: usize, collapsed: bool) -> bool {
    if collapsed {
        return false;
    }
    let width = width.max(MIN_WIDTH);
    let table = table_width_now(width, explicit, collapsed);

    table > 0 && table < width && width.saturating_sub(table + 1) >= MIN_INSPECTOR
}

/// Aplica un paso de split (normalmente `±SPLIT_STEP`) con el mismo clamp que
/// el arrastre; `None` si no cambia o el detalle está minimizado.
pub fn step_split(width: usize, explicit: usize, collapsed: bool, delta: isize) -> Option<usize> {
    if collapsed {
        return None;
    }
    let width = width.max(MIN_WIDTH);
    let current = table_width_now(width, explicit, collapsed);
    let max_table = width.saturating_sub(MIN_INSPECTOR + 1).max(MIN_TABLE);
    let next = current
        .saturating_add_signed(delta)
        .clamp(MIN_TABLE, max_table);
    (next != current).then_some(next)
}

/// Divisor de una celda entre la tabla y el detalle.
pub fn splitter_bounds(split: bool, table_width: usize, body: usize) -> Rect {
    if !split {
        return Rect::ZERO;
    }
    Rect::new(
        table_width.saturating_sub(BORDER_SIDE),
        HEADER_ROWS,
        BORDER_SIDE,
        body,
    )
}

/// Etiqueta del botón de minimizar el detalle.
pub const fn collapse_label(collapsed: bool) -> &'static str {
    if collapsed {
        COLLAPSE_HIDDEN
    } else {
        COLLAPSE_SHOWN
    }
}

/// Ancho renderizado de las etiquetas de pestaña y sus separadores.
pub fn tab_labels_width() -> usize {
    TAB_LABELS
        .iter()
        .enumerate()
        .map(|(index, label)| {
            label.chars().count()
                + if index > 0 {
                    TAB_SEPARATOR.chars().count()
                } else {
                    0
                }
        })
        .sum()
}

/// Botón derecho `[>]`/`[<]` de la fila de pestañas, o vacío si no cabe.
pub fn collapse_bounds(width: usize, collapsed: bool) -> Rect {
    let size = collapse_label(collapsed).chars().count();
    let start = width.saturating_sub(size);
    if start >= tab_labels_width() + TAB_CONTROLS.chars().count() {
        Rect::new(start, HEADER_ROWS - 1, size, 1)
    } else {
        Rect::ZERO
    }
}

/// Rectángulos clicables de las pestañas visibles en la fila de pestañas.
pub fn mark_tabs(width: usize) -> [Rect; TAB_COUNT] {
    let mut rects = [Rect::ZERO; TAB_COUNT];
    let mut column = 0;
    let separator = TAB_SEPARATOR.chars().count();

    for (index, label) in TAB_LABELS.iter().enumerate() {
        let size = label.chars().count();
        if column + size > width {
            break;
        }
        rects[index] = Rect::new(column, HEADER_ROWS - 1, size, 1);
        column += size + separator;
    }

    rects
}

/// Recorta texto a `width` celdas (un carácter = una celda, sin ANSI).
pub fn clip_cells(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if text.chars().count() <= width {
        return text.to_string();
    }
    text.chars().take(width).collect()
}

/// Recorta y rellena con espacios hasta exactamente `width` celdas.
pub fn pad_line(line: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let clipped = clip_cells(line, width);
    let gap = width.saturating_sub(clipped.chars().count());
    if gap > 0 {
        format!("{clipped}{}", " ".repeat(gap))
    } else {
        clipped
    }
}

/// Divide una vista en exactamente `height` filas de `width` celdas.
pub fn fit_box(view: &str, width: usize, height: usize) -> Vec<String> {
    view.split('\n')
        .chain(std::iter::repeat(""))
        .take(height)
        .map(|line| pad_line(line, width))
        .collect()
}

/// Bytes en la unidad más grande que quepa, con un decimal desde KiB.
pub fn human_bytes(size: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * KIB;
    const GIB: u64 = 1024 * MIB;

    if size >= GIB {
        format!("{:.1} GiB", size as f64 / GIB as f64)
    } else if size >= MIB {
        format!("{:.1} MiB", size as f64 / MIB as f64)
    } else if size >= KIB {
        format!("{:.1} KiB", size as f64 / KIB as f64)
    } else {
        format!("{size} B")
    }
}

/// Versión visible de la title bar, saneada y sin espacios externos.
pub fn title_version(version: &str) -> String {
    sanitize(version.trim())
}

/// Etiquetas con relleno de las pestañas, tal como las mide la geometría.
pub fn tab_labels() -> [&'static str; TAB_COUNT] {
    TAB_LABELS
}

/// Estado de la tabla cuando no hay filas que mostrar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TableState {
    #[default]
    Loading,
    Empty,
    NoMatches,
    Unavailable,
    Unsupported,
    Error(String),
}

impl TableState {
    pub fn is_failure(&self) -> bool {
        matches!(
            self,
            TableState::Unavailable | TableState::Unsupported | TableState::Error(_)
        )
    }
}

/// Texto exacto del estado vacío; `refresh_key` es la tecla efectiva de refresco.
pub fn empty_state_text(state: &TableState, refresh_key: &str) -> String {
    match state {
        TableState::Loading => "cargando…".to_string(),
        TableState::Empty => "sin puertos en esta pestaña".to_string(),
        TableState::NoMatches => "sin coincidencias para el filtro".to_string(),
        TableState::Unavailable => format!(
            "monitor no disponible · revisa el acceso a los procesos del sistema · pulsa {refresh_key} para reintentar"
        ),
        TableState::Unsupported => {
            format!("sistema no soportado · pulsa {refresh_key} para reintentar")
        }
        TableState::Error(detail) => format!("error: {}", sanitize(detail)),
    }
}

/// Totales de la barra de estado en el orden y formato de Go.
pub fn status_parts(counts: &Counts) -> [String; 5] {
    [
        format!("puertos: {}", counts.ports),
        format!("{} listen", counts.listening),
        format!("{} conn", counts.connected),
        format!("{} procs", counts.processes),
        format!("rss {}", human_bytes(counts.rss)),
    ]
}

/// Resumen de totales separado por ` · `.
pub fn status_summary(counts: &Counts) -> String {
    status_parts(counts).join(STATUS_SEPARATOR)
}

/// Primera tecla efectiva de una acción, o su etiqueta si no hay teclas.
pub fn primary_key(keys: &Registry, action: Action) -> String {
    match keys.keys(action).first() {
        Some(key) => key.clone(),
        None => keys.label(action),
    }
}

/// Atajos de la barra de estado: foco, ayuda y salida.
pub fn status_hints(keys: &Registry) -> String {
    [
        format!("{} foco", primary_key(keys, Action::FocusNext)),
        format!("{} ayuda", primary_key(keys, Action::Help)),
        format!("{} salir", primary_key(keys, Action::Quit)),
    ]
    .join(STATUS_SEPARATOR)
}

/// Atajos del pie de la tabla.
pub fn table_footer_hints(keys: &Registry) -> String {
    [
        "↑↓ mover".to_string(),
        format!("{} orden", keys.label(Action::PortsSort)),
        format!("{} filtro", keys.label(Action::PortsFilter)),
        format!("{} kill", keys.label(Action::PortsKill)),
        format!("{} TERM", keys.label(Action::PortsTerm)),
        format!("{} refrescar", keys.label(Action::PortsRefresh)),
    ]
    .join(STATUS_SEPARATOR)
}

/// Líneas del overlay de ayuda, equivalentes a `app/keymap.go:helpLines`.
pub fn help_lines(keys: &Registry) -> Vec<String> {
    let mut lines = vec!["portview · atajos".to_string(), String::new()];

    for binding in keys.bindings(Scope::Root) {
        lines.push(format!("{}  {}", keys.label(binding.action), binding.desc));
    }

    lines.push("esc  cerrar la ayuda".to_string());
    lines.push(String::new());
    lines.push(format!(
        "puertos: {} cambia el orden, {} filtra, {} mata con SIGKILL y {} con SIGTERM",
        keys.label(Action::PortsSort),
        keys.label(Action::PortsFilter),
        keys.label(Action::PortsKill),
        keys.label(Action::PortsTerm),
    ));
    lines.push(format!(
        "detalle: {} cambia el foco y {}/{} lo desplazan",
        keys.label(Action::FocusNext),
        keys.label(Action::InspectorUp),
        keys.label(Action::InspectorDown),
    ));
    lines.push(format!(
        "layout: {} minimiza o muestra el detalle, {}/{} redimensionan la tabla",
        keys.label(Action::ToggleInspector),
        keys.label(Action::SplitShrink),
        keys.label(Action::SplitGrow),
    ));

    lines
}

/// Resumen de configuración que muestra el overlay read-only.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigSummary {
    pub path: Option<String>,
    pub theme: String,
    pub overrides: Vec<(String, Vec<String>)>,
    pub split_width: usize,
    pub split_collapsed: bool,
}

/// Etiqueta del ancho de tabla persistido y del detalle minimizado.
pub fn split_label(split_width: usize, collapsed: bool) -> String {
    let mut label = if split_width > 0 {
        split_width.to_string()
    } else {
        "auto".to_string()
    };
    if collapsed {
        label.push_str(" · detalle minimizado");
    }
    label
}

/// Líneas del overlay de configuración, equivalentes a `configLines`.
pub fn config_lines(summary: &ConfigSummary, keys: &Registry) -> Vec<String> {
    let file = match summary.path.as_deref() {
        Some(path) if !path.trim().is_empty() => sanitize(path),
        _ => "sin archivo (defaults)".to_string(),
    };

    let mut actions = summary.overrides.clone();
    actions.sort_by(|left, right| left.0.cmp(&right.0));

    let mut lines = vec![
        "configuración".to_string(),
        format!("archivo: {file}"),
        format!("tema: {}", sanitize(&summary.theme)),
        format!("overrides: {}", actions.len()),
        format!(
            "ancho de la tabla: {}",
            split_label(summary.split_width, summary.split_collapsed)
        ),
    ];

    if actions.is_empty() {
        lines.push("sin overrides".to_string());
    } else {
        for (action, overrides) in actions {
            let keys_text = sanitize(&overrides.join(" / "));
            lines.push(format!("  {}: {keys_text}", sanitize(&action)));
        }
    }

    lines.push(String::new());
    lines.push("edita el archivo y reinicia para aplicar".to_string());
    lines.push(format!("{} / esc: cerrar", keys.label(Action::Config)));

    lines
}

/// Mensaje de toast con prefijo `aviso: ` y saneado.
pub fn toast_message(raw: &str) -> String {
    format!("{TOAST_PREFIX}{}", sanitize(raw))
}

/// Overlay estático abierto sobre el shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overlay {
    #[default]
    None,
    Help,
    Config,
}

/// Estado del detalle estático de la shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailState {
    #[default]
    Unselected,
    Selected {
        siblings: usize,
    },
}

/// Entrada completa de la shell estática de 0.1.7.
#[derive(Debug, Clone)]
pub struct Shell {
    pub version: String,
    pub theme: crate::theme::Theme,
    pub keys: Registry,
    pub tab: Tab,
    pub focus: Focus,
    pub width: usize,
    pub height: usize,
    pub split_width: usize,
    pub inspector_collapsed: bool,
    pub counts: Counts,
    pub loading: bool,
    pub table: TableState,
    pub filter: Option<String>,
    pub detail: DetailState,
    pub toast: Option<String>,
    pub overlay: Overlay,
    pub config_path: Option<String>,
    pub overrides: Vec<(String, Vec<String>)>,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            theme: crate::theme::default_theme(),
            keys: Registry::default(),
            tab: Tab::Listen,
            focus: Focus::Table,
            width: 80,
            height: 24,
            split_width: 0,
            inspector_collapsed: false,
            counts: Counts::default(),
            loading: false,
            table: TableState::Loading,
            filter: None,
            detail: DetailState::Unselected,
            toast: None,
            overlay: Overlay::None,
            config_path: None,
            overrides: Vec::new(),
        }
    }
}

impl Shell {
    pub fn geometry(&self) -> Geometry {
        Geometry::compute(
            self.width,
            self.height,
            self.split_width,
            self.inspector_collapsed,
        )
    }

    pub fn empty_state(&self) -> String {
        let refresh = self.keys.label(Action::PortsRefresh);
        empty_state_text(&self.table, &refresh)
    }

    pub fn config_summary(&self) -> ConfigSummary {
        ConfigSummary {
            path: self.config_path.clone(),
            theme: self.theme.name.to_string(),
            overrides: self.overrides.clone(),
            split_width: self.split_width,
            split_collapsed: self.inspector_collapsed,
        }
    }
}

fn line(
    content: impl Into<String>,
    color: Color,
    size: f32,
    bold: bool,
    mono: bool,
) -> Element<'static, ()> {
    let mut font = if mono {
        Font::MONOSPACE
    } else {
        Font::default()
    };
    if bold {
        font = Font {
            weight: Weight::Bold,
            ..font
        };
    }
    text(content.into())
        .size(size)
        .font(font)
        .color(color)
        .into()
}

fn boxed(
    fg: Option<Color>,
    bg: Option<Color>,
    border: Option<Color>,
    radius: f32,
) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        text_color: fg,
        background: bg.map(Background::Color),
        border: match border {
            Some(color) => Border::default().color(color).width(1.0).rounded(radius),
            None => Border::default(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Shell estática de la aplicación: title bar, pestañas, cuerpo y estado.
pub fn shell(state: &Shell) -> Element<'static, ()> {
    let tokens = Tokens::apply(state.theme);
    let geometry = state.geometry();

    let root = container(
        Column::new()
            .width(Fill)
            .height(Fill)
            .push(title_bar(&tokens, &state.version))
            .push(tab_bar(&tokens, state, &geometry))
            .push(body(&tokens, state, &geometry))
            .push(status_bar(&tokens, state)),
    )
    .width(Fill)
    .height(Fill)
    .style(boxed(
        Some(state.theme.foreground),
        Some(state.theme.canvas),
        None,
        0.0,
    ));

    match state.overlay {
        Overlay::Help => help_overlay(root.into(), &state.keys, &tokens),
        Overlay::Config => {
            config_overlay(root.into(), &state.config_summary(), &state.keys, &tokens)
        }
        Overlay::None => match &state.toast {
            Some(raw) if !raw.is_empty() => toast_overlay(root.into(), raw, &tokens),
            _ => root.into(),
        },
    }
}

fn title_bar(tokens: &Tokens, version: &str) -> Element<'static, ()> {
    let t = tokens.theme;
    let title_color = tokens.readable(t.accent, t.header);
    let version_color = tokens.readable(t.muted, t.selection);
    let version = title_version(version);

    let mut bar = row![line(TITLE_LABEL, title_color, 18.0, true, false)]
        .width(Fill)
        .align_y(Alignment::Center);

    if !version.is_empty() {
        bar = bar.push(space().width(Fill));
        bar = bar.push(
            container(line(version, version_color, 12.0, false, true))
                .padding([4, 10])
                .style(boxed(
                    None,
                    Some(t.selection),
                    Some(tokens.readable(t.muted, t.selection)),
                    6.0,
                )),
        );
    }

    container(bar)
        .width(Fill)
        .height(44)
        .padding([0, 16])
        .align_y(Alignment::Center)
        .style(boxed(None, Some(t.header), None, 0.0))
        .into()
}

fn tab_bar(tokens: &Tokens, state: &Shell, geometry: &Geometry) -> Element<'static, ()> {
    let t = tokens.theme;
    let header = t.header;
    let inactive = tokens.readable(t.muted, header);
    let separator_color = tokens.readable(t.muted, header);

    let mut tabs = row![].spacing(2).align_y(Alignment::Center);

    for tab in Tab::ALL {
        if tab.index() > 0 {
            tabs = tabs.push(line(TAB_SEPARATOR, separator_color, 14.0, false, false));
        }

        let active = tab == state.tab;
        let (bg, fg, border) = if active {
            let bg = t.selection;
            let fg = tokens.readable(t.accent, bg);
            (bg, fg, Some(tokens.readable(t.accent, bg)))
        } else {
            (header, inactive, None)
        };

        let label = container(line(tab.label(), fg, 13.0, active, false))
            .padding([7, 14])
            .style(boxed(None, Some(bg), border, 8.0));
        tabs = tabs.push(label);
    }

    let controls = row![
        line("? ayuda", inactive, 12.0, false, false),
        line(", config", inactive, 12.0, false, false),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let collapse = if geometry.collapse_rect.is_empty() {
        None
    } else {
        Some(
            container(line(geometry.collapse_label(), inactive, 12.0, true, true))
                .padding([7, 9])
                .style(boxed(None, Some(header), None, 6.0)),
        )
    };

    let mut bar = row![tabs, space().width(Fill), controls]
        .width(Fill)
        .align_y(Alignment::Center);
    if let Some(collapse) = collapse {
        bar = bar.push(collapse);
    }

    container(bar)
        .width(Fill)
        .height(44)
        .padding([0, 16])
        .align_y(Alignment::Center)
        .style(boxed(None, Some(header), None, 0.0))
        .into()
}

fn body(tokens: &Tokens, state: &Shell, geometry: &Geometry) -> Element<'static, ()> {
    let table = table_panel(tokens, state);
    if !geometry.split {
        return container(table)
            .width(Fill)
            .height(Fill)
            .style(boxed(None, None, None, 0.0))
            .into();
    }

    let t = tokens.theme;
    let divider_color = tokens.readable(t.accent, t.canvas);
    let divider = container(line(DIVIDER_GLYPH, divider_color, 16.0, false, false))
        .width(8)
        .height(Fill)
        .center_x(8)
        .center_y(Fill);

    let table_weight = geometry.table_content_width.max(1) as u16;
    let detail_weight = geometry.inspector_rect.width.max(1) as u16;

    row![
        container(table)
            .width(Length::FillPortion(table_weight))
            .height(Fill),
        divider,
        container(detail_panel(tokens, state))
            .width(Length::FillPortion(detail_weight))
            .height(Fill),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn scope_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Listen => "escuchando",
        Tab::Connected => "conectadas",
        Tab::All => "todas",
    }
}

fn table_panel(tokens: &Tokens, state: &Shell) -> Element<'static, ()> {
    let t = tokens.theme;
    let canvas = t.canvas;
    let header = t.header;

    let meta = format!("{} · sin puertos · orden: puerto", scope_label(state.tab));
    let title_row = row![
        line(
            "puertos",
            tokens.readable(t.accent, canvas),
            14.0,
            true,
            false,
        ),
        space().width(Fill),
        line(meta, tokens.readable(t.muted, canvas), 12.0, false, true,),
    ]
    .width(Fill)
    .align_y(Alignment::Center);

    let panel_header = container(title_row).padding([10, 12]).width(Fill);

    let header_color = tokens.readable(t.muted, header);
    let header_row = row![
        container(line(COLUMN_HEADERS[0], header_color, 12.0, true, true))
            .width(Length::FillPortion(7)),
        container(line(COLUMN_HEADERS[1], header_color, 12.0, true, true))
            .width(Length::FillPortion(26)),
        container(line(COLUMN_HEADERS[2], header_color, 12.0, true, true))
            .width(Length::FillPortion(12)),
        container(line(COLUMN_HEADERS[3], header_color, 12.0, true, true))
            .width(Length::FillPortion(20)),
        container(line(COLUMN_HEADERS[4], header_color, 12.0, true, true))
            .width(Length::FillPortion(10)),
    ]
    .width(Fill)
    .spacing(8)
    .align_y(Alignment::Center);
    let column_header = container(header_row)
        .width(Fill)
        .padding([7, 12])
        .style(boxed(Some(header_color), Some(header), None, 6.0));

    let mut panel: Column<'static, ()> = Column::new()
        .width(Fill)
        .height(Fill)
        .push(panel_header)
        .push(column_header);

    if let Some(filter) = &state.filter {
        let clean = sanitize(filter);
        panel = panel.push(
            container(line(
                format!("filtro: {clean}"),
                tokens.readable(t.muted, canvas),
                13.0,
                false,
                true,
            ))
            .width(Fill)
            .padding([6, 12]),
        );
    }

    let state_text = state.empty_state();
    let state_color = if state.table.is_failure() {
        tokens.readable(t.red, canvas)
    } else {
        tokens.readable(t.muted, canvas)
    };
    let focus_border = if state.focus == Focus::Table {
        Some(tokens.readable(t.accent, canvas))
    } else {
        None
    };
    let state_area = container(line(state_text, state_color, 14.0, false, false))
        .center(Fill)
        .padding(24);

    panel = panel.push(state_area).push(
        container(line(
            table_footer_hints(&state.keys),
            tokens.readable(t.muted, canvas),
            12.0,
            false,
            true,
        ))
        .width(Fill)
        .padding([7, 12]),
    );

    container(panel)
        .width(Fill)
        .height(Fill)
        .style(boxed(
            Some(tokens.readable(t.foreground, canvas)),
            Some(canvas),
            focus_border,
            0.0,
        ))
        .into()
}

fn field_row(label: &'static str, value: &'static str, tokens: &Tokens) -> Element<'static, ()> {
    let t = tokens.theme;
    let bg = t.canvas;
    row![
        line(label, tokens.readable(t.muted, bg), 13.0, false, true),
        line(value, tokens.readable(t.foreground, bg), 13.0, false, true),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn detail_body(tokens: &Tokens, state: &Shell) -> Element<'static, ()> {
    let t = tokens.theme;
    let canvas = t.canvas;

    match state.detail {
        DetailState::Unselected => container(line(
            DETAIL_PLACEHOLDER,
            tokens.readable(t.muted, canvas),
            14.0,
            false,
            false,
        ))
        .center(Fill)
        .padding(24)
        .into(),
        DetailState::Selected { siblings } => {
            let accent = tokens.readable(t.accent, canvas);
            let mut content: Column<'static, ()> =
                Column::new().width(Fill).spacing(4).padding([8, 12]);

            content = content
                .push(line("socket", accent, 14.0, true, false))
                .push(field_row("proto:", "-", tokens))
                .push(field_row("local:", "-", tokens))
                .push(field_row("remoto:", "-", tokens))
                .push(field_row("estado:", "-", tokens))
                .push(field_row("uid:", "- · inode: -", tokens))
                .push(space().height(8))
                .push(line("proceso", accent, 14.0, true, false))
                .push(field_row("nombre:", "-", tokens))
                .push(field_row("usuario:", "- · ppid: -", tokens))
                .push(field_row("rss:", "- · hilos: -", tokens))
                .push(field_row("inicio:", "-", tokens))
                .push(field_row("cmdline:", "-", tokens))
                .push(space().height(8))
                .push(line(
                    format!("puertos del proceso ({siblings})"),
                    accent,
                    14.0,
                    true,
                    false,
                ));

            if siblings == 0 {
                content = content.push(line(
                    "sin puertos",
                    tokens.readable(t.muted, canvas),
                    13.0,
                    false,
                    true,
                ));
            } else {
                for _ in 0..siblings {
                    content = content.push(line(
                        format!("{SELECTION_MARKER} -"),
                        tokens.readable(t.accent, canvas),
                        13.0,
                        false,
                        true,
                    ));
                }
            }

            container(content).width(Fill).height(Fill).into()
        }
    }
}

fn detail_panel(tokens: &Tokens, state: &Shell) -> Element<'static, ()> {
    let t = tokens.theme;
    let canvas = t.canvas;

    let header_row = row![
        line(
            DETAIL_TITLE,
            tokens.readable(t.accent, canvas),
            14.0,
            true,
            false
        ),
        space().width(Fill),
        line(
            "socket",
            tokens.readable(t.muted, canvas),
            12.0,
            false,
            true
        ),
    ]
    .width(Fill)
    .align_y(Alignment::Center);
    let header = container(header_row).width(Fill).padding([10, 12]);

    let panel: Column<'static, ()> = Column::new()
        .width(Fill)
        .height(Fill)
        .push(header)
        .push(detail_body(tokens, state))
        .push(
            container(line(
                INSPECTOR_FOOTER,
                tokens.readable(t.muted, canvas),
                12.0,
                false,
                true,
            ))
            .width(Fill)
            .padding([7, 12]),
        );

    let focus_border = if state.focus == Focus::Inspector {
        Some(tokens.readable(t.accent, canvas))
    } else {
        None
    };

    container(panel)
        .width(Fill)
        .height(Fill)
        .style(boxed(
            Some(tokens.readable(t.foreground, canvas)),
            Some(canvas),
            focus_border,
            0.0,
        ))
        .into()
}

fn status_bar(tokens: &Tokens, state: &Shell) -> Element<'static, ()> {
    let t = tokens.theme;
    let header = t.header;
    let module_color = tokens.readable(t.accent, header);
    let text_color = tokens.readable(t.muted, header);
    let hint_color = tokens.readable(t.green, header);

    let mut left = row![].spacing(8).align_y(Alignment::Center);
    if state.loading {
        left = left.push(line(
            "⠋",
            tokens.readable(t.accent, header),
            13.0,
            false,
            false,
        ));
    }
    left = left
        .push(line(MODULE_LABEL, module_color, 12.0, true, false))
        .push(line(
            status_summary(&state.counts),
            text_color,
            12.0,
            false,
            true,
        ));

    let hints = row![line(
        status_hints(&state.keys),
        hint_color,
        12.0,
        false,
        false,
    ),]
    .align_y(Alignment::Center);

    container(
        row![left, space().width(Fill), hints]
            .width(Fill)
            .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(34)
    .padding([0, 16])
    .align_y(Alignment::Center)
    .style(boxed(None, Some(header), None, 0.0))
    .into()
}

fn modal_stack(
    base: Element<'static, ()>,
    content: Column<'static, ()>,
    tokens: &Tokens,
) -> Element<'static, ()> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let fg = tokens.readable(t.foreground, modal_bg);
    let accent = tokens.readable(t.accent, modal_bg);

    let dialog = container(content).padding(24).max_width(640).style(boxed(
        Some(fg),
        Some(modal_bg),
        Some(accent),
        12.0,
    ));
    let dialog = opaque(
        container(mouse_area(dialog).on_press(()))
            .center(Fill)
            .style(boxed(None, None, None, 0.0)),
    );

    stack![base, dialog].width(Fill).height(Fill).into()
}

/// Overlay centrado de ayuda; bloquea el ratón del fondo.
pub fn help_overlay(
    base: Element<'static, ()>,
    keys: &Registry,
    tokens: &Tokens,
) -> Element<'static, ()> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let title_color = tokens.readable(t.accent, modal_bg);
    let text_color = tokens.readable(t.foreground, modal_bg);

    let mut content: Column<'static, ()> = Column::new().spacing(4);
    for (index, entry) in help_lines(keys).into_iter().enumerate() {
        if index == 0 {
            content = content.push(line(entry, title_color, 18.0, true, false));
        } else if entry.is_empty() {
            content = content.push(space().height(8));
        } else {
            content = content.push(line(entry, text_color, 13.0, false, true));
        }
    }

    modal_stack(base, content, tokens)
}

/// Overlay centrado de configuración read-only; bloquea el ratón del fondo.
pub fn config_overlay(
    base: Element<'static, ()>,
    summary: &ConfigSummary,
    keys: &Registry,
    tokens: &Tokens,
) -> Element<'static, ()> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let title_color = tokens.readable(t.accent, modal_bg);
    let text_color = tokens.readable(t.foreground, modal_bg);
    let hint_color = tokens.readable(t.muted, modal_bg);

    let mut content: Column<'static, ()> = Column::new().spacing(4);
    for (index, entry) in config_lines(summary, keys).into_iter().enumerate() {
        if index == 0 {
            content = content.push(line(entry, title_color, 18.0, true, false));
        } else if entry.is_empty() {
            content = content.push(space().height(8));
        } else if entry.starts_with("  ") {
            content = content.push(line(entry, text_color, 13.0, false, true));
        } else if entry.starts_with("sin overrides")
            || entry.starts_with("edita ")
            || entry.ends_with("cerrar")
        {
            content = content.push(line(entry, hint_color, 13.0, false, false));
        } else {
            content = content.push(line(entry, text_color, 13.0, false, false));
        }
    }

    modal_stack(base, content, tokens)
}

/// Toast estático abajo a la derecha, sin alterar la geometría base.
pub fn toast_overlay(
    base: Element<'static, ()>,
    raw: &str,
    tokens: &Tokens,
) -> Element<'static, ()> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let fg = tokens.readable(t.foreground, modal_bg);
    let icon_color = tokens.readable(t.green, modal_bg);
    let border_color = tokens.readable(t.green, modal_bg);
    let message = toast_message(raw);

    let toast = container(
        row![
            line("✓", icon_color, 14.0, true, false),
            line(message, fg, 13.0, false, false),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .style(boxed(Some(fg), Some(modal_bg), Some(border_color), 10.0));

    let layer = container(toast)
        .align_right(Fill)
        .align_bottom(Fill)
        .padding(16);

    stack![base, layer].width(Fill).height(Fill).into()
}

fn ui_line(
    content: impl Into<String>,
    color: Color,
    size: f32,
    bold: bool,
    mono: bool,
) -> Element<'static, AppMessage> {
    let mut font = if mono {
        Font::MONOSPACE
    } else {
        Font::default()
    };
    if bold {
        font = Font {
            weight: Weight::Bold,
            ..font
        };
    }
    text(content.into())
        .size(size)
        .font(font)
        .color(color)
        .into()
}

fn wheel_direction(delta: iced::mouse::ScrollDelta) -> WheelDirection {
    use iced::mouse::ScrollDelta;
    let y = match delta {
        ScrollDelta::Lines { y, .. } | ScrollDelta::Pixels { y, .. } => y,
    };
    if y > 0.0 {
        WheelDirection::Down
    } else {
        WheelDirection::Up
    }
}

fn app_title_bar(tokens: &Tokens, version: &str) -> Element<'static, AppMessage> {
    let t = tokens.theme;
    let title_color = tokens.readable(t.accent, t.header);
    let version_color = tokens.readable(t.muted, t.selection);
    let version = title_version(version);

    let mut bar = row![ui_line(TITLE_LABEL, title_color, 18.0, true, false)]
        .width(Fill)
        .align_y(Alignment::Center);

    if !version.is_empty() {
        bar = bar.push(space().width(Fill));
        bar = bar.push(
            container(ui_line(version, version_color, 12.0, false, true))
                .padding([4, 10])
                .style(boxed(
                    None,
                    Some(t.selection),
                    Some(tokens.readable(t.muted, t.selection)),
                    6.0,
                )),
        );
    }

    container(bar)
        .width(Fill)
        .height(44)
        .padding([0, 16])
        .align_y(Alignment::Center)
        .style(boxed(None, Some(t.header), None, 0.0))
        .into()
}

fn app_tab_bar(app: &App, tokens: &Tokens, geometry: &Geometry) -> Element<'static, AppMessage> {
    let t = tokens.theme;
    let header = t.header;
    let inactive = tokens.readable(t.muted, header);
    let separator_color = tokens.readable(t.muted, header);

    let mut tabs = row![].spacing(2).align_y(Alignment::Center);
    for tab in Tab::ALL {
        if tab.index() > 0 {
            tabs = tabs.push(ui_line(TAB_SEPARATOR, separator_color, 14.0, false, false));
        }
        let active = tab == app.tab();
        let (bg, fg, border) = if active {
            let bg = t.selection;
            let fg = tokens.readable(t.accent, bg);
            (bg, fg, Some(tokens.readable(t.accent, bg)))
        } else {
            (header, inactive, None)
        };
        let label = container(ui_line(tab.label(), fg, 13.0, active, false))
            .padding([7, 14])
            .style(boxed(None, Some(bg), border, 8.0));
        let rect = geometry.tab_rects[tab.index()];
        let clickable =
            mouse_area(label).on_press(AppMessage::Mouse(MouseInput::press(rect.x, rect.y)));
        tabs = tabs.push(clickable);
    }

    let controls = row![
        mouse_area(ui_line("? ayuda", inactive, 12.0, false, false))
            .on_press(AppMessage::Key(crate::app::KeyInput::new("?"))),
        mouse_area(ui_line(", config", inactive, 12.0, false, false))
            .on_press(AppMessage::Key(crate::app::KeyInput::new(","))),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let mut bar = row![tabs, space().width(Fill), controls]
        .width(Fill)
        .align_y(Alignment::Center);

    if !geometry.collapse_rect.is_empty() {
        let rect = geometry.collapse_rect;
        let collapse = container(ui_line(
            geometry.collapse_label(),
            inactive,
            12.0,
            true,
            true,
        ))
        .padding([7, 9])
        .style(boxed(None, Some(header), None, 6.0));
        bar = bar.push(
            mouse_area(collapse).on_press(AppMessage::Mouse(MouseInput::press(rect.x, rect.y))),
        );
    }

    container(bar)
        .width(Fill)
        .height(44)
        .padding([0, 16])
        .align_y(Alignment::Center)
        .style(boxed(None, Some(header), None, 0.0))
        .into()
}

fn drag_layer(logical_width: usize) -> Element<'static, AppMessage> {
    iced::widget::responsive(move |size: iced::Size| {
        let width = size.width.max(1.0);
        let layer = mouse_area(container(space()).width(Fill).height(Fill))
            .on_press(AppMessage::Noop)
            .on_move(move |point: iced::Point| {
                let cell = ((point.x.max(0.0) / width) * logical_width as f32).floor() as usize;
                AppMessage::Mouse(MouseInput::motion(cell.min(logical_width), 0))
            })
            .on_release(AppMessage::Mouse(MouseInput::release()));
        container(layer).width(Fill).height(Fill).into()
    })
    .into()
}

fn app_body(app: &App, tokens: &Tokens, geometry: &Geometry) -> Element<'static, AppMessage> {
    let table =
        crate::components::porttable::view::view(app.table(), tokens, app.focus() == Focus::Table);
    if !geometry.split {
        return container(table).width(Fill).height(Fill).into();
    }

    let t = tokens.theme;
    let divider_color = if app.dragging() {
        tokens.readable(t.accent, t.canvas)
    } else {
        tokens.readable(t.divider, t.canvas)
    };
    let rect = geometry.splitter_rect;
    let divider = container(ui_line(DIVIDER_GLYPH, divider_color, 16.0, false, false))
        .width(8)
        .height(Fill)
        .center_x(8)
        .center_y(Fill)
        .id("splitter");
    let divider =
        mouse_area(divider).on_press(AppMessage::Mouse(MouseInput::press(rect.x, rect.y)));

    let detail_inner = crate::components::inspector::view::view_with_actions(
        app.detail(),
        tokens,
        app.focus() == Focus::Inspector,
        app.table().has_selection() && !app.table().writing(),
    );
    let inspector_rect = geometry.inspector_rect;
    let detail = container(mouse_area(detail_inner).on_scroll(move |delta| {
        AppMessage::Wheel(WheelInput {
            x: inspector_rect.x,
            y: inspector_rect.y,
            direction: wheel_direction(delta),
        })
    }))
    .width(Fill)
    .height(Fill);

    let table_weight = geometry.table_content_width.max(1) as u16;
    let detail_weight = geometry.inspector_rect.width.max(1) as u16;

    row![
        container(table)
            .width(Length::FillPortion(table_weight))
            .height(Fill),
        divider,
        detail.width(Length::FillPortion(detail_weight)),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn app_status_bar(app: &App, tokens: &Tokens) -> Element<'static, AppMessage> {
    let t = tokens.theme;
    let header = t.header;
    let module_color = tokens.readable(t.accent, header);
    let text_color = tokens.readable(t.muted, header);
    let hint_color = tokens.readable(t.green, header);

    let mut left = row![].spacing(8).align_y(Alignment::Center);
    if app.spinner_visible() {
        left = left.push(ui_line(
            app.spinner_frame().to_string(),
            tokens.readable(t.accent, header),
            13.0,
            false,
            false,
        ));
    }
    left = left
        .push(ui_line(MODULE_LABEL, module_color, 12.0, true, false))
        .push(ui_line(app.status_summary(), text_color, 12.0, false, true));

    let mut right = row![].align_y(Alignment::Center);
    if let Some(hints) = app.status_hints_text() {
        right = right.push(ui_line(hints, hint_color, 12.0, false, false));
    }

    container(
        row![left, space().width(Fill), right]
            .width(Fill)
            .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(34)
    .padding([0, 16])
    .align_y(Alignment::Center)
    .style(boxed(None, Some(header), None, 0.0))
    .into()
}

fn app_modal_stack(
    base: Element<'static, AppMessage>,
    content: Column<'static, AppMessage>,
    tokens: &Tokens,
) -> Element<'static, AppMessage> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let fg = tokens.readable(t.foreground, modal_bg);
    let accent = tokens.readable(t.accent, modal_bg);

    let dialog = container(content).padding(24).max_width(640).style(boxed(
        Some(fg),
        Some(modal_bg),
        Some(accent),
        12.0,
    ));
    let layer = opaque(
        mouse_area(
            container(dialog)
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill)
                .style(boxed(None, None, None, 0.0)),
        )
        .on_press(AppMessage::Noop)
        .on_scroll(|_| AppMessage::Noop),
    );
    stack![base, layer].width(Fill).height(Fill).into()
}

fn modal_button_style(
    tokens: Tokens,
    focused: bool,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style + 'static {
    move |_, status| {
        let t = tokens.theme;
        let modal_bg = t.modal;
        let accent = tokens.readable(t.accent, modal_bg);
        let foreground = tokens.readable(t.foreground, modal_bg);
        let on_selection = tokens.readable(t.foreground, t.selection);
        let muted = tokens.readable(t.muted, modal_bg);
        let (bg, fg, border, width) = match status {
            button::Status::Disabled => (modal_bg, muted, muted, 1.0),
            button::Status::Hovered | button::Status::Pressed => {
                (t.selection, on_selection, accent, 2.0)
            }
            button::Status::Active if focused => (t.selection, on_selection, accent, 2.0),
            button::Status::Active => (modal_bg, foreground, muted, 1.0),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border::default().color(border).width(width).rounded(8.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

fn modal_button(
    label: String,
    message: AppMessage,
    focused: bool,
    tokens: &Tokens,
) -> Element<'static, AppMessage> {
    let foreground = if focused {
        tokens.readable(tokens.theme.foreground, tokens.theme.selection)
    } else {
        tokens.readable(tokens.theme.foreground, tokens.theme.modal)
    };
    button(ui_line(label, foreground, 13.0, true, false))
        .padding([8, 14])
        .style(modal_button_style(tokens.clone(), focused))
        .on_press(message)
        .into()
}

fn modal_field(
    label: &'static str,
    value: String,
    label_color: Color,
    value_color: Color,
) -> Element<'static, AppMessage> {
    row![
        ui_line(label, label_color, 13.0, false, false),
        ui_line(value, value_color, 13.0, false, true),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

/// Modal de confirmación de `SIGKILL`/`SIGTERM` con revalidación al confirmar.
pub fn signal_modal(
    base: Element<'static, AppMessage>,
    pending: &PendingSignal,
    focus: ModalFocus,
    tokens: &Tokens,
) -> Element<'static, AppMessage> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let title_color = tokens.readable(t.accent, modal_bg);
    let label_color = tokens.readable(t.muted, modal_bg);
    let text_color = tokens.readable(t.foreground, modal_bg);
    let warning_color = tokens.readable(t.red, modal_bg);
    let prompt = &pending.prompt;
    let signal_text = crate::components::porttable::signal_label(prompt.signal);
    let process_text = format!("{} (pid {})", sanitize(&prompt.name), prompt.pid);
    let socket_text = sanitize(&prompt.socket_text);

    let mut content: Column<'static, AppMessage> = Column::new().spacing(10);
    content = content
        .push(ui_line(MODAL_TITLE, title_color, 18.0, true, false))
        .push(modal_field(
            "señal",
            signal_text.to_string(),
            label_color,
            text_color,
        ))
        .push(modal_field(
            "proceso",
            process_text,
            label_color,
            text_color,
        ))
        .push(modal_field("socket", socket_text, label_color, text_color))
        .push(ui_line(MODAL_WARNING, warning_color, 13.0, true, false));
    let cancel = modal_button(
        MODAL_CANCEL_LABEL.to_string(),
        AppMessage::ModalCancel,
        focus == ModalFocus::Cancel,
        tokens,
    );
    let confirm = modal_button(
        format!("confirmar {signal_text}"),
        AppMessage::ModalConfirm,
        focus == ModalFocus::Confirm,
        tokens,
    );
    content = content.push(row![cancel, confirm].spacing(12).align_y(Alignment::Center));
    app_modal_stack(base, content, tokens)
}

fn app_help_overlay(
    base: Element<'static, AppMessage>,
    keys: &Registry,
    tokens: &Tokens,
) -> Element<'static, AppMessage> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let title_color = tokens.readable(t.accent, modal_bg);
    let text_color = tokens.readable(t.foreground, modal_bg);

    let mut content: Column<'static, AppMessage> = Column::new().spacing(4);
    for (index, entry) in help_lines(keys).into_iter().enumerate() {
        if index == 0 {
            content = content.push(ui_line(entry, title_color, 18.0, true, false));
        } else if entry.is_empty() {
            content = content.push(space().height(8));
        } else {
            content = content.push(ui_line(entry, text_color, 13.0, false, true));
        }
    }
    app_modal_stack(base, content, tokens)
}

fn app_config_overlay(
    base: Element<'static, AppMessage>,
    app: &App,
    tokens: &Tokens,
) -> Element<'static, AppMessage> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let title_color = tokens.readable(t.accent, modal_bg);
    let text_color = tokens.readable(t.foreground, modal_bg);
    let hint_color = tokens.readable(t.muted, modal_bg);

    let mut content: Column<'static, AppMessage> = Column::new().spacing(4);
    for (index, entry) in config_lines(&app.config_summary(), app.keys())
        .into_iter()
        .enumerate()
    {
        if index == 0 {
            content = content.push(ui_line(entry, title_color, 18.0, true, false));
        } else if entry.is_empty() {
            content = content.push(space().height(8));
        } else if entry.starts_with("  ") {
            content = content.push(ui_line(entry, text_color, 13.0, false, true));
        } else if entry.starts_with("sin overrides")
            || entry.starts_with("edita ")
            || entry.ends_with("cerrar")
        {
            content = content.push(ui_line(entry, hint_color, 13.0, false, false));
        } else {
            content = content.push(ui_line(entry, text_color, 13.0, false, false));
        }
    }
    app_modal_stack(base, content, tokens)
}

fn app_toast_overlay(
    base: Element<'static, AppMessage>,
    message: &str,
    tokens: &Tokens,
) -> Element<'static, AppMessage> {
    let t = tokens.theme;
    let modal_bg = t.modal;
    let fg = tokens.readable(t.foreground, modal_bg);
    let green = tokens.readable(t.green, modal_bg);

    let toast = container(
        row![
            ui_line("✓", green, 14.0, true, false),
            ui_line(message.to_string(), fg, 13.0, false, false),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .style(boxed(Some(fg), Some(modal_bg), Some(green), 10.0));

    let layer = container(toast)
        .align_right(Fill)
        .align_bottom(Fill)
        .padding(16);
    stack![base, layer].width(Fill).height(Fill).into()
}

/// Vista dinámica del shell completo.
pub fn app_view(app: &App) -> Element<'static, AppMessage> {
    let theme = app.theme();
    let tokens = Tokens::apply(theme);
    let geometry = app.geometry();

    let content = Column::new()
        .width(Fill)
        .height(Fill)
        .push(app_title_bar(&tokens, app.version()))
        .push(app_tab_bar(app, &tokens, &geometry))
        .push(app_body(app, &tokens, &geometry))
        .push(app_status_bar(app, &tokens));

    let root = container(content).width(Fill).height(Fill).style(boxed(
        Some(theme.foreground),
        Some(theme.canvas),
        None,
        0.0,
    ));
    let mut element: Element<'static, AppMessage> = root.into();

    if app.dragging() {
        let drag = drag_layer(app.width().max(MIN_WIDTH));
        element = stack![element, drag].width(Fill).height(Fill).into();
    }

    if app.help_visible() {
        element = app_help_overlay(element, app.keys(), &tokens);
    } else if app.config_visible() {
        element = app_config_overlay(element, app, &tokens);
    } else if !app.toast().is_empty() {
        element = app_toast_overlay(element, app.toast(), &tokens);
    }
    if let Some(pending) = app.pending_signal() {
        element = signal_modal(element, pending, app.modal_focus(), &tokens);
    }

    element
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::Settings;
    use iced::Size;
    use iced_test::simulator::Simulator;

    fn rect(x: usize, y: usize, width: usize, height: usize) -> Rect {
        Rect::new(x, y, width, height)
    }

    #[test]
    fn shell_shows_title_version_tabs_and_headers() {
        let state = Shell {
            version: "9.9.9".to_string(),
            ..Shell::default()
        };
        let mut ui =
            Simulator::with_size(Settings::default(), Size::new(1280.0, 800.0), shell(&state));

        assert!(ui.find(TITLE_LABEL).is_ok());
        assert!(ui.find("9.9.9").is_ok());
        for tab in Tab::ALL {
            assert!(ui.find(tab.label()).is_ok(), "missing tab {}", tab);
        }
        for header in COLUMN_HEADERS {
            assert!(ui.find(header).is_ok(), "missing header {header}");
        }
        assert!(ui.find(MODULE_LABEL).is_ok());
        assert!(
            ui.find("puertos: 0 · 0 listen · 0 conn · 0 procs · rss 0 B")
                .is_ok()
        );
    }

    #[test]
    fn empty_states_show_expected_texts() {
        assert_eq!(empty_state_text(&TableState::Loading, "r"), "cargando…");
        assert_eq!(
            empty_state_text(&TableState::Empty, "r"),
            "sin puertos en esta pestaña"
        );
        assert_eq!(
            empty_state_text(&TableState::NoMatches, "r"),
            "sin coincidencias para el filtro"
        );
        assert_eq!(
            empty_state_text(&TableState::Unavailable, "r"),
            "monitor no disponible · revisa el acceso a los procesos del sistema · pulsa r para reintentar"
        );
        assert_eq!(
            empty_state_text(&TableState::Unsupported, "r"),
            "sistema no soportado · pulsa r para reintentar"
        );
        assert_eq!(
            empty_state_text(&TableState::Error("fallo".to_string()), "r"),
            "error: fallo"
        );

        let state = Shell {
            table: TableState::Unavailable,
            ..Shell::default()
        };
        assert!(state.empty_state().contains("monitor no disponible"));
        assert!(state.empty_state().contains("r"));
    }

    #[test]
    fn detail_has_sections_and_placeholder() {
        let empty = Shell::default();
        let mut ui =
            Simulator::with_size(Settings::default(), Size::new(1280.0, 800.0), shell(&empty));
        assert!(ui.find(DETAIL_PLACEHOLDER).is_ok());
        assert!(ui.find(DETAIL_TITLE).is_ok());

        let selected = Shell {
            detail: DetailState::Selected { siblings: 2 },
            ..Shell::default()
        };
        let mut ui = Simulator::with_size(
            Settings::default(),
            Size::new(1280.0, 800.0),
            shell(&selected),
        );
        assert!(ui.find(DETAIL_TITLE).is_ok());
        assert!(ui.find("socket").is_ok());
        assert!(ui.find("proceso").is_ok());
        assert!(ui.find("puertos del proceso (2)").is_ok());
        assert!(ui.find("▏ -").is_ok());
    }

    #[test]
    fn layout_computes_panel_geometry_and_split_clamp() {
        assert_eq!(canvas(10, 3), (MIN_WIDTH, MIN_HEIGHT));
        assert_eq!(canvas(100, 30), (100, 30));
        assert_eq!(body_height(24), 21);
        assert_eq!(body_height(2), 0);

        assert_eq!(split_width(80, 0), 49);
        assert_eq!(split_width(100, 0), 62);
        assert_eq!(split_width(80, 10), MIN_TABLE);
        assert_eq!(split_width(100, 10), MIN_TABLE);
        assert_eq!(split_width(80, 100), 55);
        assert_eq!(split_width(100, 100), 75);
        assert_eq!(split_width(40, 0), 40);

        let geometry = Geometry::compute(80, 24, 0, false);
        assert!(geometry.split);
        assert_eq!(geometry.width, 80);
        assert_eq!(geometry.height, 24);
        assert_eq!(geometry.body_height, 21);
        assert_eq!(geometry.table_width, 49);
        assert_eq!(geometry.table_content_width, 47);
        assert_eq!(geometry.table_rect, rect(0, 2, 47, 21));
        assert_eq!(geometry.inspector_rect, rect(50, 2, 30, 21));
        assert_eq!(geometry.detail_rect, rect(50, 2, 30, 21));
        assert_eq!(geometry.splitter_rect, rect(48, 2, 1, 21));
        assert_eq!(geometry.collapse_label(), "[>]");
        assert_eq!(geometry.collapse_rect, rect(77, 1, 3, 1));

        assert_eq!(SPLIT_STEP, 2);
        assert_eq!(step_split(100, 0, false, SPLIT_STEP as isize), Some(64));
        assert_eq!(step_split(100, 0, false, -(SPLIT_STEP as isize)), Some(60));
        assert_eq!(step_split(100, 75, false, SPLIT_STEP as isize), None);
        assert_eq!(step_split(100, 40, false, -(SPLIT_STEP as isize)), None);
        assert_eq!(step_split(100, 0, true, SPLIT_STEP as isize), None);
        assert_eq!(tab_labels_width(), 35);

        let cramped = Geometry::compute(64, 24, 0, false);
        assert!(!cramped.split);
        assert_eq!(cramped.table_width, 64);
        assert_eq!(cramped.table_rect, rect(0, 2, 64, 21));
        assert_eq!(cramped.inspector_rect, Rect::ZERO);
        assert_eq!(cramped.splitter_rect, Rect::ZERO);

        let clamped = Geometry::compute(80, 24, 1000, false);
        assert!(clamped.split);
        assert_eq!(clamped.table_width, 55);
        assert_eq!(clamped.inspector_rect.width, MIN_INSPECTOR);

        let tiny = Geometry::compute(10, 3, 0, false);
        assert_eq!((tiny.width, tiny.height), (40, 10));
        assert_eq!(tiny.body_height, 7);
        assert!(!tiny.split);
    }

    #[test]
    fn collapsed_detail_keeps_hidden_geometry() {
        let geometry = Geometry::compute(80, 24, 0, true);
        assert!(!geometry.split);
        assert!(geometry.collapsed);
        assert_eq!(geometry.table_width, 80);
        assert_eq!(geometry.table_content_width, 80);
        assert_eq!(geometry.table_rect, rect(0, 2, 80, 21));
        assert_eq!(geometry.inspector_rect, Rect::ZERO);
        assert_eq!(geometry.splitter_rect, Rect::ZERO);
        assert_eq!(geometry.detail_rect, rect(49, 2, 31, 21));
        assert_eq!(geometry.collapse_label(), "[<]");
        assert_eq!(geometry.collapse_rect, rect(77, 1, 3, 1));

        let explicit = Geometry::compute(80, 24, 50, true);
        assert_eq!(explicit.detail_rect, rect(50, 2, 30, 21));

        let narrow = Geometry::compute(64, 24, 0, false);
        assert!(!narrow.split);
        assert_eq!(narrow.detail_rect, rect(40, 2, 24, 21));
        assert_eq!(narrow.inspector_rect, Rect::ZERO);
    }

    #[test]
    fn hit_testing_maps_tabs_collapse_splitter_and_panels() {
        let geometry = Geometry::compute(80, 24, 0, false);

        assert_eq!(geometry.tab_at(0, 1), Some(Tab::Listen));
        assert_eq!(geometry.tab_at(3, 1), Some(Tab::Listen));
        assert_eq!(geometry.tab_at(15, 1), Some(Tab::Connected));
        assert_eq!(geometry.tab_at(30, 1), Some(Tab::All));
        assert_eq!(geometry.tab_at(36, 1), None);
        assert_eq!(geometry.tab_at(3, 2), None);
        assert_eq!(geometry.mark_tabs(), geometry.tab_rects);
        assert_eq!(
            geometry.tab_rects,
            [rect(0, 1, 10, 1), rect(11, 1, 14, 1), rect(26, 1, 9, 1)]
        );

        assert!(geometry.on_collapse(78, 1));
        assert!(geometry.on_collapse(77, 1));
        assert!(!geometry.on_collapse(76, 1));
        assert!(!geometry.on_collapse(78, 0));

        assert!(geometry.on_splitter(48, 10));
        assert!(geometry.on_splitter(48, 22));
        assert!(!geometry.on_splitter(47, 10));
        assert!(!geometry.on_splitter(48, 1));
        assert!(!geometry.on_splitter(48, 23));

        assert_eq!(geometry.panel_at(0, 5), Some(Focus::Table));
        assert_eq!(geometry.panel_at(46, 5), Some(Focus::Table));
        assert_eq!(geometry.panel_at(47, 5), None);
        assert_eq!(geometry.panel_at(48, 5), None);
        assert_eq!(geometry.panel_at(49, 5), None);
        assert_eq!(geometry.panel_at(50, 5), Some(Focus::Inspector));
        assert_eq!(geometry.panel_at(79, 21), Some(Focus::Inspector));
        assert_eq!(geometry.panel_at(79, 22), Some(Focus::Inspector));
        assert_eq!(geometry.panel_at(79, 23), None);

        let collapsed = Geometry::compute(80, 24, 0, true);
        assert_eq!(collapsed.panel_at(60, 5), Some(Focus::Table));
        assert_eq!(collapsed.panel_at(60, 5), Some(Focus::Table));
        assert!(!collapsed.on_splitter(48, 10));
        assert!(collapsed.on_collapse(78, 1));

        let narrow = Geometry::compute(64, 24, 0, false);
        assert_eq!(narrow.panel_at(60, 5), Some(Focus::Table));
        assert!(!narrow.on_splitter(40, 10));

        let no_collapse = Geometry::compute(50, 24, 0, false);
        assert!(no_collapse.collapse_rect.is_empty());
        assert!(!no_collapse.on_collapse(47, 1));

        assert_eq!(fit_box("a\nb", 3, 3), vec!["a  ", "b  ", "   "]);
        assert_eq!(pad_line("hola", 2), "ho");
        assert_eq!(pad_line("hola", 6), "hola  ");
        assert_eq!(clip_cells("hola", 0), "");
    }

    #[test]
    fn headless_shell_finds_title_and_headers() {
        let state = Shell::default();
        let mut ui =
            Simulator::with_size(Settings::default(), Size::new(1280.0, 800.0), shell(&state));

        assert!(ui.find(TITLE_LABEL).is_ok());
        for header in COLUMN_HEADERS {
            assert!(ui.find(header).is_ok(), "missing header {header}");
        }
    }
}
