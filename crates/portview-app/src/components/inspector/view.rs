//! Vista del inspector: líneas puras y panel Iced.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iced::font::Weight;
use iced::widget::{Column, button, container, row, space, text};
use iced::{Alignment, Background, Border, Element, Fill, Font, Shadow};
use portview_core::domain::Signal;

use super::model::{
    COLUMN_SEPARATOR, FOOTER_ROWS, HEADER_ROWS, MIN_BODY, Model, PLACEHOLDER_TEXT, TITLE_TEXT,
};
use crate::theme::Tokens;
use crate::view::{clip_cells, pad_line};

pub const CMDLINE_LABEL: &str = "  cmdline: ";

/// Bytes en la unidad más grande que quepa.
pub fn human_bytes(size: u64) -> String {
    crate::view::human_bytes(size)
}

/// Etiqueta de uptime `Nd Nh`, `Nh Nm` o `Nm`.
pub fn uptime_label(started: SystemTime, now: SystemTime) -> String {
    let elapsed = now.duration_since(started).unwrap_or(Duration::ZERO);
    let secs = elapsed.as_secs();
    let days = secs / 86_400;
    let hours = (secs / 3600) % 24;
    let minutes = (secs / 60) % 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

/// `-` si no hay inicio o es cero; si no, fecha local y uptime.
pub fn started_label(started: Option<SystemTime>, now: SystemTime) -> String {
    let Some(started) = started else {
        return "-".to_string();
    };
    let Ok(offset) = started.duration_since(UNIX_EPOCH) else {
        return "-".to_string();
    };
    if offset.is_zero() {
        return "-".to_string();
    }
    format!(
        "{} ({})",
        format_timestamp(offset.as_secs()),
        uptime_label(started, now)
    )
}

fn format_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month as u32, day as u32)
}

fn meta_label(model: &Model) -> String {
    if model.ok() && model.attributed() {
        format!("pid {}", model.process().pid)
    } else {
        "socket".to_string()
    }
}

fn body_height(model: &Model) -> usize {
    model
        .height()
        .saturating_sub(HEADER_ROWS + FOOTER_ROWS)
        .max(MIN_BODY)
}

fn clip_footer(content: &str, width: usize) -> String {
    if content.chars().count() <= width {
        return content.to_string();
    }
    let mut cut = clip_cells(content, width.saturating_sub(1));
    if let Some(index) = cut.rfind(' ')
        && index > 0
    {
        cut.truncate(index);
    }
    format!("{}…", cut.trim_end())
}

fn footer_line(model: &Model) -> String {
    let left = "↑↓ mover · pgup/pgdn página";
    let right = if model.ok() {
        format!("{:.0}%", model.scroll_percent() * 100.0)
    } else {
        String::new()
    };
    let width = model.width();
    if right.is_empty() {
        return pad_line(&clip_footer(left, width), width);
    }
    let left_len = left.chars().count();
    let right_len = right.chars().count();
    if left_len + 1 + right_len <= width {
        let gap = width - left_len - right_len;
        return format!("{left}{}{right}", " ".repeat(gap));
    }
    pad_line(&clip_footer(left, width), width)
}

/// Líneas puras (sin ANSI) del inspector, exactamente alto × ancho.
pub fn plain_lines(model: &Model) -> Vec<String> {
    let width = model.width();
    let height = model.height();
    if height == 0 {
        return Vec::new();
    }
    let title = clip_cells(TITLE_TEXT, width);
    let meta = meta_label(model);
    let title_len = title.chars().count();
    let meta_len = meta.chars().count();
    let gap = width.saturating_sub(title_len + meta_len);
    let title_line = if width == 0 || gap < 1 {
        pad_line(&title, width)
    } else {
        format!("{title}{}{meta}", " ".repeat(gap))
    };

    let body_rows = body_height(model);
    let mut body: Vec<String> = if !model.ok() {
        let mut lines = vec![String::new(); body_rows];
        let text = clip_cells(PLACEHOLDER_TEXT, width);
        if body_rows > 0 && !text.is_empty() {
            let left = width.saturating_sub(text.chars().count()) / 2;
            lines[body_rows / 2] = format!("{}{text}", " ".repeat(left));
        }
        lines
    } else {
        let mut lines = Vec::with_capacity(body_rows);
        for index in model.offset()..model.offset() + body_rows {
            lines.push(model.lines().get(index).cloned().unwrap_or_default());
        }
        lines
    };

    let mut lines = Vec::with_capacity(height);
    lines.push(title_line);
    lines.append(&mut body);
    lines.push(footer_line(model));
    if lines.len() > height {
        lines.truncate(height);
    }
    while lines.len() < height {
        lines.push(String::new());
    }
    lines
        .into_iter()
        .map(|line| pad_line(&clip_cells(&line, width), width))
        .collect()
}

fn text_el(
    content: String,
    color: iced::Color,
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
    text(content).size(size).font(font).color(color).into()
}

fn panel_style(
    fg: Option<iced::Color>,
    bg: Option<iced::Color>,
    border: Option<iced::Color>,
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

fn detail_button_style(
    tokens: Tokens,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style + 'static {
    move |_, status| {
        let t = tokens.theme;
        let canvas = t.canvas;
        let accent = tokens.readable(t.accent, canvas);
        let foreground = tokens.readable(t.foreground, canvas);
        let (bg, fg, border) = match status {
            button::Status::Disabled => (
                t.header,
                tokens.readable(t.muted, t.header),
                tokens.readable(t.muted, t.header),
            ),
            button::Status::Hovered | button::Status::Pressed => (
                t.selection,
                tokens.readable(t.foreground, t.selection),
                accent,
            ),
            button::Status::Active => (canvas, foreground, accent),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border::default().color(border).width(1.0).rounded(6.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

fn signal_button(
    tokens: &Tokens,
    signal: Signal,
    label: &'static str,
    enabled: bool,
) -> Element<'static, crate::app::Message> {
    let background = if enabled {
        tokens.theme.canvas
    } else {
        tokens.theme.header
    };
    let fg = tokens.readable(tokens.theme.foreground, background);
    let label = if enabled {
        text_el(label.to_string(), fg, 13.0, true, false)
    } else {
        text_el(
            label.to_string(),
            tokens.readable(tokens.theme.muted, background),
            13.0,
            true,
            false,
        )
    };
    let button = button(label)
        .padding([8, 12])
        .style(detail_button_style(tokens.clone()));
    let button = if enabled {
        button.on_press(crate::app::Message::SignalRequest(signal))
    } else {
        button
    };
    button.into()
}

/// Panel dinámico del detalle.
pub fn view(
    model: &Model,
    tokens: &Tokens,
    focused: bool,
) -> Element<'static, crate::app::Message> {
    view_with_actions(model, tokens, focused, model.ok())
}

/// Panel dinámico del detalle con botones de señal habilitados según la tabla.
pub fn view_with_actions(
    model: &Model,
    tokens: &Tokens,
    focused: bool,
    signals_enabled: bool,
) -> Element<'static, crate::app::Message> {
    let t = tokens.theme;
    let canvas = t.canvas;
    let accent = tokens.readable(t.accent, canvas);
    let muted = tokens.readable(t.muted, canvas);
    let fg = tokens.readable(t.foreground, canvas);

    let title_row = row![
        text_el(TITLE_TEXT.to_string(), accent, 14.0, true, false),
        space().width(Fill),
        text_el(meta_label(model), muted, 12.0, false, true),
    ]
    .width(Fill)
    .align_y(Alignment::Center);

    let body: Element<'static, crate::app::Message> = if !model.ok() {
        container(text_el(
            PLACEHOLDER_TEXT.to_string(),
            muted,
            14.0,
            false,
            false,
        ))
        .width(Fill)
        .height(Fill)
        .center(Fill)
        .padding(24)
        .into()
    } else {
        let mut column = Column::new()
            .width(Fill)
            .height(Fill)
            .spacing(2)
            .padding([8, 12]);
        let rows = body_height(model);
        for index in model.offset()..model.offset() + rows {
            if let Some(line) = model.lines().get(index) {
                column = column.push(text_el(line.clone(), fg, 13.0, false, true));
            }
        }
        container(column).width(Fill).height(Fill).into()
    };

    let right = if model.ok() {
        format!("{:.0}%", model.scroll_percent() * 100.0)
    } else {
        String::new()
    };
    let mut hints = row![
        text_el(
            "↑↓ mover · pgup/pgdn página".to_string(),
            muted,
            12.0,
            false,
            true
        ),
        space().width(Fill),
    ]
    .width(Fill)
    .align_y(Alignment::Center);
    if !right.is_empty() {
        hints = hints.push(text_el(right, muted, 12.0, false, true));
    }
    let actions = row![
        text_el("señal:".to_string(), muted, 12.0, false, false),
        signal_button(tokens, Signal::Kill, "SIGKILL", signals_enabled),
        signal_button(tokens, Signal::Term, "SIGTERM", signals_enabled),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let footer = Column::new()
        .width(Fill)
        .spacing(6)
        .push(actions)
        .push(hints);

    let panel = Column::new()
        .width(Fill)
        .height(Fill)
        .push(container(title_row).padding([10, 12]).width(Fill))
        .push(body)
        .push(container(footer).padding([7, 12]).width(Fill));

    let border = if focused {
        Some(tokens.readable(t.accent, canvas))
    } else {
        None
    };
    container(panel)
        .width(Fill)
        .height(Fill)
        .style(panel_style(Some(fg), Some(canvas), border))
        .into()
}

/// Texto de meta para tests (sin formato de color).
pub fn meta_text(model: &Model) -> String {
    let mut parts = vec![meta_label(model)];
    if model.ok() {
        parts.push(format!("{:.0}%", model.scroll_percent() * 100.0));
    }
    parts.join(COLUMN_SEPARATOR)
}
