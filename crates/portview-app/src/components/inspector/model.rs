//! Modelo del inspector: selección, digest de caché y scroll.

use std::fmt::Write as _;
use std::time::SystemTime;

use iced::Size;
use portview_core::domain::{Process, Socket};
use portview_core::keymap::{Action, Registry, Scope as KeyScope};
use portview_core::textsafe::sanitize;

use super::view::{human_bytes, started_label};
use crate::components::WheelDirection;
use crate::components::porttable::model::protocol_rank;
use crate::view::clip_cells;

pub const DEFAULT_WIDTH: usize = 80;
pub const DEFAULT_HEIGHT: usize = 20;
pub const HEADER_ROWS: usize = 1;
pub const FOOTER_ROWS: usize = 1;
pub const MIN_BODY: usize = 1;
pub const WHEEL_STEP: usize = 3;
pub const TITLE_TEXT: &str = "detalle · socket";
pub const PLACEHOLDER_TEXT: &str = "selecciona un puerto";
pub const MAX_CMDLINE_LINES: usize = 6;
pub const COLUMN_SEPARATOR: &str = " · ";
pub const INDENT: &str = "  ";
pub const MARKER: &str = "▸";
pub const CMDLINE_LABEL: &str = "  cmdline: ";
pub const FOOTER_TEXT: &str = "↑↓ mover · pgup/pgdn página";

/// Mensaje del inspector.
#[derive(Debug, Clone)]
pub enum Message {
    Key(String),
    Wheel(WheelDirection),
    WindowResized(Size),
}

/// Detalle read-only del socket seleccionado.
pub struct Model {
    pub(super) keys: Registry,
    pub(super) socket: Socket,
    pub(super) process: Process,
    pub(super) siblings: Vec<Socket>,
    pub(super) ok: bool,
    pub(super) lines: Vec<String>,
    pub(super) cache: String,
    pub(super) selection_id: String,
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) offset: usize,
}

impl Model {
    pub fn new(keys: Registry) -> Self {
        let keys = if keys.all().is_empty() {
            Registry::default()
        } else {
            keys
        };
        let mut model = Self {
            keys,
            socket: Socket::default(),
            process: Process::default(),
            siblings: Vec::new(),
            ok: false,
            lines: Vec::new(),
            cache: String::new(),
            selection_id: String::new(),
            width: 0,
            height: 0,
            offset: 0,
        };
        model.set_bounds(0, 0, DEFAULT_WIDTH, DEFAULT_HEIGHT);
        model
    }

    pub fn set_bounds(&mut self, _x: usize, _y: usize, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        self.clamp_offset();
        self.refresh();
    }

    pub fn set_selection(
        &mut self,
        socket: Socket,
        process: Process,
        siblings: Vec<Socket>,
        ok: bool,
    ) {
        let key = selection_key(ok, &socket, &process, &siblings, self.width);
        if key == self.cache {
            return;
        }
        self.ok = ok;
        self.socket = socket;
        self.process = process;
        self.siblings = siblings;
        self.cache = key;
        self.rebuild();
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::Key(key) => self.handle_key(&key),
            Message::Wheel(direction) => self.handle_wheel(direction),
            Message::WindowResized(size) => self.window_size(size),
        }
    }

    pub fn window_size(&mut self, _size: Size) {}

    pub fn handle_key(&mut self, key: &str) {
        let Some(action) = self.keys.match_key(KeyScope::Inspector, key) else {
            return;
        };
        match action {
            Action::InspectorUp => self.scroll_up(1),
            Action::InspectorDown => self.scroll_down(1),
            Action::InspectorPageUp => self.page_up(),
            Action::InspectorPageDown => self.page_down(),
            Action::InspectorHome => self.goto_top(),
            Action::InspectorEnd => self.goto_bottom(),
            _ => {}
        }
    }

    pub fn handle_wheel(&mut self, direction: WheelDirection) {
        match direction {
            WheelDirection::Up => self.scroll_up(WHEEL_STEP),
            WheelDirection::Down => self.scroll_down(WHEEL_STEP),
        }
    }

    pub fn scroll_up(&mut self, rows: usize) {
        self.offset = self.offset.saturating_sub(rows);
        self.clamp_offset();
    }

    pub fn scroll_down(&mut self, rows: usize) {
        self.offset = self.offset.saturating_add(rows);
        self.clamp_offset();
    }

    pub fn page_up(&mut self) {
        self.scroll_up(self.body_height());
    }

    pub fn page_down(&mut self) {
        self.scroll_down(self.body_height());
    }

    pub fn goto_top(&mut self) {
        self.offset = 0;
    }

    pub fn goto_bottom(&mut self) {
        self.offset = self.max_offset();
    }

    pub fn at_bottom(&self) -> bool {
        self.offset >= self.max_offset()
    }

    pub fn body_height(&self) -> usize {
        self.height
            .saturating_sub(HEADER_ROWS + FOOTER_ROWS)
            .max(MIN_BODY)
    }

    pub fn max_offset(&self) -> usize {
        self.lines.len().saturating_sub(self.body_height())
    }

    fn clamp_offset(&mut self) {
        self.offset = self.offset.min(self.max_offset());
    }

    pub fn scroll_percent(&self) -> f32 {
        let max = self.max_offset();
        if max == 0 {
            1.0
        } else {
            self.offset as f32 / max as f32
        }
    }

    pub fn attributed(&self) -> bool {
        self.socket.pid > 0 && self.process.pid > 0
    }

    pub fn ok(&self) -> bool {
        self.ok
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn socket(&self) -> &Socket {
        &self.socket
    }

    pub fn process(&self) -> &Process {
        &self.process
    }

    pub fn siblings(&self) -> &[Socket] {
        &self.siblings
    }

    pub fn keys(&self) -> &Registry {
        &self.keys
    }

    fn refresh(&mut self) {
        let key = selection_key(
            self.ok,
            &self.socket,
            &self.process,
            &self.siblings,
            self.width,
        );
        if key == self.cache {
            return;
        }
        self.cache = key;
        self.rebuild();
    }

    fn rebuild(&mut self) {
        let selected = if self.ok {
            self.socket.id()
        } else {
            String::new()
        };
        let reset = selected != self.selection_id;
        self.selection_id = selected;
        if !self.ok {
            self.lines.clear();
            self.offset = 0;
            return;
        }
        self.lines = self.content_lines();
        if reset {
            self.offset = 0;
        }
        self.clamp_offset();
    }

    fn content_lines(&self) -> Vec<String> {
        let width = self.width;
        if width == 0 {
            return Vec::new();
        }
        let mut lines: Vec<String> = Vec::with_capacity(24);
        lines.push(clip_cells("socket", width));
        lines.extend(self.socket_lines());
        lines.push(String::new());
        lines.push(clip_cells("proceso", width));

        if self.attributed() {
            lines.extend(self.process_lines());
            lines.push(String::new());
            lines.extend(self.port_lines());
        } else {
            lines.extend(self.unattributed_lines());
        }

        let clipped: Vec<String> = lines
            .into_iter()
            .map(|line| clip_cells(&line, width))
            .collect();
        trim_blank(clipped)
    }

    fn socket_lines(&self) -> Vec<String> {
        vec![
            format!("{INDENT}proto: {}", self.socket.protocol),
            format!("{INDENT}local: {}", endpoint_label(&self.socket)),
            format!("{INDENT}remoto: {}", remote_label(&self.socket)),
            format!("{INDENT}estado: {}", self.socket.state),
            format!(
                "{INDENT}uid: {} · inode: {}",
                self.socket.uid, self.socket.inode
            ),
        ]
    }

    fn process_lines(&self) -> Vec<String> {
        let mut lines = vec![
            format!("{INDENT}nombre: {}", process_label(&self.process)),
            format!(
                "{INDENT}usuario: {} · ppid: {}",
                value_or_dash(&self.process.user),
                self.process.ppid
            ),
            format!(
                "{INDENT}rss: {} · hilos: {}",
                human_bytes(self.process.rss),
                self.process.threads
            ),
            format!(
                "{INDENT}inicio: {}",
                started_label(self.process.started_at, SystemTime::now())
            ),
        ];
        lines.extend(cmdline_lines(&self.process.cmdline, self.width));
        lines
    }

    fn unattributed_lines(&self) -> Vec<String> {
        vec![
            format!("{INDENT}sin proceso identificable"),
            format!(
                "{INDENT}uid {} · ejecuta como root para ver todos los procesos",
                self.socket.uid
            ),
        ]
    }

    fn port_lines(&self) -> Vec<String> {
        let siblings = sorted_siblings(&self.siblings);
        let mut lines = vec![format!("puertos del proceso ({})", siblings.len())];
        if siblings.is_empty() {
            lines.push(format!("{INDENT}sin puertos"));
            return lines;
        }
        let selected = self.socket.id();
        for sibling in siblings {
            let glyph = if sibling.id() == selected {
                MARKER
            } else {
                " "
            };
            lines.push(format!(
                "{INDENT}{glyph} {} {} {}",
                sibling.protocol,
                sanitize(&sibling.local.to_string()),
                sibling.state
            ));
        }
        lines
    }
}

/// Digesto de todo lo que afecta al contenido renderizado.
pub fn selection_key(
    ok: bool,
    socket: &Socket,
    process: &Process,
    siblings: &[Socket],
    width: usize,
) -> String {
    let mut key = String::with_capacity(128 + siblings.len() * 48);
    let _ = write!(key, "{ok}|{width}");
    if ok {
        let _ = write!(
            key,
            "|{}|{}|{}|{}|{}|{}|{}",
            socket.id(),
            socket.local,
            socket.remote,
            socket.state,
            socket.uid,
            socket.inode,
            socket.pid
        );
        let _ = write!(
            key,
            "|{}|{}|{:?}|{:?}|{:?}|{}|{}|{:?}|{}",
            process.pid,
            process.ppid,
            process.name,
            process.user,
            process.cmdline,
            process.rss,
            process.threads,
            process.started_at,
            process.start_ticks
        );
    }
    let _ = write!(key, "|{}", siblings.len());
    for sibling in siblings {
        let _ = write!(key, "|{}|{}|{}", sibling.id(), sibling.local, sibling.state);
    }
    key
}

/// Ordena los puertos del proceso por puerto local y protocolo.
pub fn sorted_siblings(siblings: &[Socket]) -> Vec<Socket> {
    let mut ordered = siblings.to_vec();
    ordered.sort_by(|left, right| {
        left.local
            .port
            .cmp(&right.local.port)
            .then_with(|| protocol_rank(left.protocol).cmp(&protocol_rank(right.protocol)))
    });
    ordered
}

fn process_label(process: &Process) -> String {
    let name = sanitize(&process.name);
    let name = name.trim();
    if name.is_empty() {
        format!("pid {}", process.pid)
    } else {
        format!("{name} (pid {})", process.pid)
    }
}

fn endpoint_label(socket: &Socket) -> String {
    if socket.local.addr.is_empty() && socket.local.port == 0 {
        "-".to_string()
    } else {
        sanitize(&socket.local.to_string())
    }
}

fn remote_label(socket: &Socket) -> String {
    if !socket.has_peer() {
        "-".to_string()
    } else {
        sanitize(&socket.remote.to_string())
    }
}

fn value_or_dash(value: &str) -> String {
    let clean = sanitize(value);
    let clean = clean.trim();
    if clean.is_empty() {
        "-".to_string()
    } else {
        clean.to_string()
    }
}

fn sanitize_cmdline(cmdline: &str) -> String {
    sanitize(cmdline).trim().to_string()
}

fn cmdline_lines(cmdline: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return Vec::new();
    }
    let text = sanitize_cmdline(cmdline);
    if text.is_empty() {
        return vec![clip_cells(&format!("{CMDLINE_LABEL}-"), width)];
    }
    let pad = " ".repeat(CMDLINE_LABEL.chars().count());
    let limit = width.saturating_sub(CMDLINE_LABEL.chars().count()).max(1);
    let chunks = wrap_words(&text, limit);
    let total = chunks.len().min(MAX_CMDLINE_LINES);
    let mut plain: Vec<String> = Vec::with_capacity(total);
    for (index, chunk) in chunks.iter().take(total).enumerate() {
        let prefix = if index == 0 { CMDLINE_LABEL } else { &pad };
        plain.push(clip_cells(&format!("{prefix}{chunk}"), width));
    }
    if chunks.len() > total
        && let Some(last) = plain.last_mut()
    {
        if last.chars().count() < width {
            last.push('…');
        } else {
            *last = mark_cut(last, width);
        }
    }
    plain
}

fn mark_cut(line: &str, width: usize) -> String {
    match width {
        0 => String::new(),
        1 => "…".to_string(),
        _ => format!("{}…", clip_cells(line, width - 1)),
    }
}

fn wrap_words(text: &str, limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let mut rows: Vec<String> = Vec::with_capacity(4);
    let mut line = String::new();
    let mut used = 0usize;

    let flush = |rows: &mut Vec<String>, line: &mut String, used: &mut usize| {
        rows.push(std::mem::take(line));
        *used = 0;
    };

    for raw_word in text.split_whitespace() {
        let mut word = raw_word.to_string();
        while word.chars().count() > limit {
            if used > 0 {
                flush(&mut rows, &mut line, &mut used);
            }
            let chars: Vec<char> = word.chars().collect();
            let head: String = chars.iter().take(limit).collect();
            let tail: String = chars.iter().skip(limit).collect();
            rows.push(head);
            word = tail;
        }
        if word.is_empty() {
            continue;
        }
        let word_len = word.chars().count();
        let mut gap = if used > 0 { 1 } else { 0 };
        if used + gap + word_len > limit {
            flush(&mut rows, &mut line, &mut used);
            gap = 0;
        }
        if gap > 0 {
            line.push(' ');
        }
        line.push_str(&word);
        used += gap + word_len;
    }
    if used > 0 || rows.is_empty() {
        flush(&mut rows, &mut line, &mut used);
    }
    rows
}

fn trim_blank(mut lines: Vec<String>) -> Vec<String> {
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}
