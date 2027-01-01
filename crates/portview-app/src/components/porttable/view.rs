//! Vista de la tabla: líneas puras para paridad y panel Iced dinámico.

use iced::font::Weight;
use iced::widget::text::Wrapping;
use iced::widget::{
    Column, container, mouse_area, responsive, row, space, stack, text, text_input,
};
use iced::{Alignment, Background, Border, Color, Element, Fill, Font, Length, Shadow};
use portview_core::textsafe::sanitize;

use super::model::{
    COLUMN_SEPARATOR, FILTER_PROMPT, GUTTER_WIDTH, HEADER_ROWS, Model, SELECTION_MARKER,
    count_label, pad_right, rune_len, scope_label, truncate,
};

use crate::components::WheelDirection;
use crate::theme::Tokens;
use crate::view::{Rect, clip_cells};

fn cell(content: &str, width: usize) -> String {
    pad_right(&truncate(content, width), width)
}

/// Título de la tabla: `puertos` y meta a la derecha.
pub fn title_line(model: &Model) -> String {
    if model.width == 0 {
        return String::new();
    }
    let title = "puertos";
    let left = truncate(title, model.width);
    let room = model.width.saturating_sub(rune_len(&left) + 1);
    if room == 0 {
        return pad_right(&left, model.width);
    }
    let meta = truncate(&model.meta_text(), room);
    let pad = model.width.saturating_sub(rune_len(&meta));
    format!("{}{}", pad_right(&left, pad), meta)
}

/// Cabecera de columnas con el gutter delante.
pub fn header_line(model: &Model) -> String {
    cell(&format!("  {}", model.header()), model.width)
}

/// Línea del filtro si está activo o editándose.
pub fn filter_line(model: &Model) -> Option<String> {
    if model.filter_rows() == 0 {
        return None;
    }
    if model.editing() {
        Some(cell(
            &format!("{FILTER_PROMPT}{}", sanitize(model.input_text())),
            model.width,
        ))
    } else {
        Some(cell(
            &format!("filtro: {}", sanitize(model.filter())),
            model.width,
        ))
    }
}

/// Línea de estado vacío o error, sin padding.
pub fn state_text(model: &Model) -> Option<String> {
    model.state_text()
}

/// Línea de una fila con gutter de selección, rellena al ancho.
pub fn row_line(model: &Model, index: usize) -> String {
    if model.width == 0 {
        return String::new();
    }
    let content = model.width.saturating_sub(GUTTER_WIDTH);
    let raw = model
        .rows()
        .get(index)
        .map(|item| item.text.as_str())
        .unwrap_or("");
    let text = pad_right(&truncate(raw, content), content);
    if index == model.cursor() {
        format!("{SELECTION_MARKER} {text}")
    } else {
        format!("  {text}")
    }
}

/// Pie de la tabla relleno al ancho.
pub fn footer_line(model: &Model) -> String {
    cell(&model.footer_text(), model.width)
}

/// Vista en texto plano (sin ANSI) equivalente a la vista TUI.
pub fn plain_lines(model: &Model) -> Vec<String> {
    if model.height() == 0 {
        return Vec::new();
    }
    let mut lines: Vec<String> = Vec::new();
    lines.push(title_line(model));
    lines.push(header_line(model));
    if let Some(filter) = filter_line(model) {
        lines.push(filter);
    }
    if model.rows().is_empty() {
        let state = state_text(model).unwrap_or_default();
        lines.push(cell(&state, model.width()));
    } else {
        let end = (model.offset() + model.body_height()).min(model.rows().len());
        for index in model.offset()..end {
            lines.push(row_line(model, index));
        }
        while lines.len() < model.height().saturating_sub(1) {
            lines.push(cell("", model.width()));
        }
    }
    lines.push(footer_line(model));
    if lines.len() > model.height() {
        lines.truncate(model.height());
    } else {
        while lines.len() < model.height() {
            lines.push(cell("", model.width()));
        }
    }
    lines
}

fn text_el(
    content: String,
    color: Color,
    size: f32,
    bold: bool,
    mono: bool,
) -> Element<'static, crate::app::Message> {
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
    text(content)
        .size(size)
        .font(font)
        .color(color)
        .wrapping(Wrapping::None)
        .into()
}

fn panel_style(
    fg: Option<Color>,
    bg: Option<Color>,
    border: Option<Color>,
) -> impl Fn(&iced::Theme) -> container::Style + 'static {
    move |_| container::Style {
        text_color: fg,
        background: bg.map(Background::Color),
        border: match border {
            Some(color) => Border::default().color(color).width(1.0),
            None => Border::default(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

fn row_style(
    selected: bool,
    tokens: &Tokens,
) -> impl Fn(&iced::Theme) -> container::Style + 'static {
    let fg = tokens.theme.foreground;
    let bg = if selected {
        Some(Background::Color(tokens.theme.selection))
    } else {
        None
    };
    move |_| container::Style {
        text_color: Some(fg),
        background: bg,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    }
}

fn scroll_direction(delta: iced::mouse::ScrollDelta) -> WheelDirection {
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

/// Barra de scroll vertical de la tabla; solo aparece si hay filas fuera de vista.
fn scrollbar(model: &Model, tokens: &Tokens) -> Option<Element<'static, crate::app::Message>> {
    let total = model.rows().len();
    let visible = model.body_height().min(total);
    let max_offset = total.saturating_sub(visible);
    if max_offset == 0 || visible == 0 {
        return None;
    }
    let offset = model.offset().min(max_offset);
    let track_color = tokens.theme.divider;
    let thumb_color = tokens.readable(tokens.theme.accent, tokens.theme.canvas);
    let width = 6.0_f32;

    Some(
        responsive(move |size: iced::Size| {
            let height = size.height.max(1.0);
            let thumb_height = (height * visible as f32 / total as f32).clamp(16.0, height);
            let travel = (height - thumb_height).max(0.0);
            let top = travel * offset as f32 / max_offset as f32;

            let track = container(space())
                .width(Length::Fixed(width))
                .height(Length::Fixed(height))
                .style(move |_| container::Style {
                    background: Some(Background::Color(track_color)),
                    border: Border::default().rounded(3.0),
                    ..Default::default()
                });
            let thumb = container(space())
                .width(Length::Fixed(width))
                .height(Length::Fixed(thumb_height))
                .style(move |_| container::Style {
                    background: Some(Background::Color(thumb_color)),
                    border: Border::default().rounded(3.0),
                    ..Default::default()
                });
            let thumb_layer = Column::new()
                .width(Length::Fixed(width))
                .height(Length::Fixed(height))
                .push(space().height(Length::Fixed(top)))
                .push(thumb);

            stack![track, thumb_layer]
                .width(Length::Fixed(width))
                .height(Length::Fixed(height))
                .into()
        })
        .width(Length::Fixed(width))
        .height(Fill)
        .into(),
    )
}

/// Panel dinámico de la tabla.
pub fn view(
    model: &Model,
    tokens: &Tokens,
    focused: bool,
) -> Element<'static, crate::app::Message> {
    let t = tokens.theme;
    let canvas = t.canvas;
    let accent = tokens.readable(t.accent, canvas);
    let muted = tokens.readable(t.muted, canvas);
    let fg = tokens.readable(t.foreground, canvas);
    let header_bg = t.header;
    let header_color = tokens.readable(t.muted, header_bg);

    let title_row = row![
        text_el("puertos".to_string(), accent, 14.0, true, false),
        space().width(Fill),
        text_el(
            model.meta_text(),
            tokens.readable(t.muted, canvas),
            12.0,
            false,
            true,
        ),
    ]
    .width(Fill)
    .align_y(Alignment::Center);

    let header_row = row![text_el(
        format!("  {}", model.header()),
        header_color,
        12.0,
        true,
        true,
    )]
    .width(Fill)
    .padding([7, 12])
    .align_y(Alignment::Center);

    let mut panel: Column<'static, crate::app::Message> = Column::new()
        .width(Fill)
        .height(Fill)
        .push(container(title_row).padding([10, 12]).width(Fill))
        .push(container(header_row).style(panel_style(Some(header_color), Some(header_bg), None)));

    if model.editing() {
        let value = sanitize(model.input_text());
        let input = text_input(super::model::FILTER_PLACEHOLDER, value.as_str())
            .on_input(|text| crate::app::Message::Table(super::update::Message::FilterText(text)))
            .on_submit(crate::app::Message::Table(super::update::Message::Key(
                "enter".to_string(),
            )))
            .size(13.0)
            .padding(4);
        let filter_row = row![
            text_el(FILTER_PROMPT.to_string(), muted, 13.0, false, true),
            input,
        ]
        .width(Fill)
        .align_y(Alignment::Center);
        panel = panel.push(container(filter_row).width(Fill).padding([6, 12]));
    } else if let Some(filter) = filter_line(model) {
        panel = panel.push(
            container(text_el(
                filter.trim_end().to_string(),
                muted,
                13.0,
                false,
                true,
            ))
            .width(Fill)
            .padding([6, 12]),
        );
    }

    if model.rows().is_empty() {
        let state = model.state_text().unwrap_or_default();
        let color = if model.load_err().is_some() {
            tokens.readable(t.red, canvas)
        } else {
            muted
        };
        panel = panel.push(
            container(text_el(state, color, 14.0, false, false))
                .width(Fill)
                .height(Fill)
                .center(Fill)
                .padding(24),
        );
    } else {
        let mut rows = Column::new()
            .width(Fill)
            .height(Fill)
            .spacing(2)
            .padding([6, 12]);
        let end = (model.offset() + model.body_height()).min(model.rows().len());
        for index in model.offset()..end {
            let line = row_line(model, index);
            let selected = index == model.cursor();
            let color = if selected {
                tokens.readable(t.foreground, t.selection)
            } else {
                fg
            };
            let rect = model.row_rect(index).unwrap_or(Rect::ZERO);
            let item = container(text_el(line, color, 13.0, false, true))
                .width(Fill)
                .padding([3, 4])
                .style(row_style(selected, tokens));
            let clickable = mouse_area(item).on_press(crate::app::Message::Mouse(
                crate::app::MouseInput::press(rect.x, rect.y),
            ));
            rows = rows.push(clickable);
        }
        if let Some(bar) = scrollbar(model, tokens) {
            let bar = container(bar).padding(iced::Padding {
                top: 6.0,
                right: 6.0,
                bottom: 6.0,
                left: 0.0,
            });
            panel = panel.push(row![rows, bar].width(Fill).height(Fill));
        } else {
            panel = panel.push(rows);
        }
    }

    panel = panel.push(
        container(text_el(
            footer_line(model).trim_end().to_string(),
            muted,
            12.0,
            false,
            true,
        ))
        .width(Fill)
        .padding([7, 12]),
    );

    let wheel_point = (model.bounds().x, model.bounds().y);
    let border = if focused {
        Some(tokens.readable(t.accent, canvas))
    } else {
        None
    };
    let panel = container(panel).width(Fill).height(Fill).style(panel_style(
        Some(fg),
        Some(canvas),
        border,
    ));
    let area = mouse_area(panel).on_scroll(move |delta| {
        crate::app::Message::Wheel(crate::app::WheelInput {
            x: wheel_point.0,
            y: wheel_point.1,
            direction: scroll_direction(delta),
        })
    });
    container(area).width(Fill).height(Fill).into()
}

/// Texto auxiliar para tests de meta (sin padding).
pub fn meta_label(scope: portview_core::domain::Scope, count: usize, order: &str) -> String {
    [
        scope_label(scope).to_string(),
        count_label(count),
        format!("orden: {order}"),
    ]
    .join(COLUMN_SEPARATOR)
}

/// Recorta un texto al ancho visible de una celda.
pub fn clip(content: &str, width: usize) -> String {
    clip_cells(content, width)
}

/// Longitud en celdas lógicas.
pub fn len(content: &str) -> usize {
    rune_len(content)
}

/// Alto de cabecera de la tabla.
pub const fn header_rows() -> usize {
    HEADER_ROWS
}

/// Color de selección (sin vídeo inverso) usado por la vista.
pub fn selection_color(tokens: &Tokens) -> Color {
    tokens.theme.selection
}
