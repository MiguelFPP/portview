//! Modelo de la tabla de puertos: snapshot, filtro, orden y selección.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use portview_core::domain::{Counts, Error, Process, ProcessRef, Scope, Signal, Snapshot, Socket};
use portview_core::keymap::{Action, Registry};
use portview_core::ports::{MonitorError, MonitorService};
use portview_core::textsafe::sanitize;

use crate::view::{Rect, human_bytes};

pub const DEFAULT_WIDTH: usize = 80;
pub const DEFAULT_HEIGHT: usize = 20;
pub const HEADER_ROWS: usize = 2;
pub const FOOTER_ROWS: usize = 1;
pub const MIN_ROWS: usize = 1;
pub const PANEL_TITLE: &str = "puertos";
pub const GUTTER_WIDTH: usize = 2;
pub const SELECTION_MARKER: &str = "▏";
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(1);
pub const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(3);
pub const ACTION_TIMEOUT: Duration = Duration::from_secs(5);
pub const WHEEL_STEP: usize = 3;
pub const COLUMN_COUNT: usize = 5;
pub const COLUMN_GAP_TEXT: &str = "  ";
pub const COLUMN_GAP: usize = 2;
pub const PROTO_LABEL: &str = "PROTO";
pub const ENDPOINT_LABEL: &str = "ENDPOINT";
pub const STATE_LABEL: &str = "ESTADO";
pub const NAME_LABEL: &str = "PROCESO";
pub const RSS_LABEL: &str = "RSS";
pub const ENDPOINT_MAX: usize = 18;
pub const NAME_MAX: usize = 20;
pub const PROTO_MIN: usize = 3;
pub const ENDPOINT_MIN: usize = 10;
pub const STATE_MIN: usize = 6;
pub const NAME_MIN: usize = 8;
pub const RSS_MIN: usize = 5;
pub const COLUMN_SEPARATOR: &str = " · ";
pub const FILTER_PROMPT: &str = "/ ";
pub const FILTER_LABEL: &str = "filtro: ";
pub const FILTER_PLACEHOLDER: &str = "filtro: puerto, proceso, pid";
pub const FILTER_CHAR_LIMIT: usize = 64;
pub const NOTICE_NO_PROCESS: &str = "sin proceso identificable";
pub const NOTICE_PROTECTED: &str = "proceso protegido";
pub const NOTICE_UNVERIFIED: &str = "identidad del proceso no verificada";
pub const MAX_ERROR_CELLS: usize = 160;

/// Orden activo de la tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    Port,
    Rss,
    Process,
    Pid,
}

impl SortMode {
    pub const ALL: [SortMode; 4] = [
        SortMode::Port,
        SortMode::Rss,
        SortMode::Process,
        SortMode::Pid,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortMode::Port => "puerto",
            SortMode::Rss => "rss",
            SortMode::Process => "proceso",
            SortMode::Pid => "pid",
        }
    }

    pub fn next(self) -> Self {
        match self {
            SortMode::Port => SortMode::Rss,
            SortMode::Rss => SortMode::Process,
            SortMode::Process => SortMode::Pid,
            SortMode::Pid => SortMode::Port,
        }
    }
}

impl fmt::Display for SortMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Colaboradores de la tabla.
#[derive(Clone, Default)]
pub struct Deps {
    pub monitor: Option<Arc<dyn MonitorService>>,
    pub keys: Registry,
    pub interval: Duration,
}

/// Una fila: socket, dueño y texto formateado.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    pub socket: Socket,
    pub process: Process,
    pub text: String,
}

impl Row {
    pub fn attributed(&self) -> bool {
        self.socket.attributed() && self.process.pid == self.socket.pid
    }

    pub fn name(&self) -> String {
        if !self.socket.attributed() {
            return "?".to_string();
        }
        let name = sanitize(&self.process.name);
        let name = name.trim();
        if name.is_empty() {
            format!("pid {}", self.socket.pid)
        } else {
            name.to_string()
        }
    }

    pub fn killable(&self) -> bool {
        self.attributed() && self.process.start_ticks != 0
    }

    pub fn rss(&self) -> String {
        if !self.attributed() {
            return "-".to_string();
        }
        human_bytes(self.process.rss)
    }
}

/// Anchos de las columnas de la tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ColumnLayout {
    pub proto: usize,
    pub endpoint: usize,
    pub state: usize,
    pub name: usize,
    pub rss: usize,
}

impl ColumnLayout {
    pub fn total(&self) -> usize {
        self.proto
            + self.endpoint
            + self.state
            + self.name
            + self.rss
            + COLUMN_GAP * (COLUMN_COUNT - 1)
    }

    pub fn header(&self) -> String {
        let mut out = String::with_capacity(self.total());
        write_cell(&mut out, PROTO_LABEL, self.proto);
        write_cell(&mut out, ENDPOINT_LABEL, self.endpoint);
        write_cell(&mut out, STATE_LABEL, self.state);
        write_cell(&mut out, NAME_LABEL, self.name);
        write_tail(&mut out, RSS_LABEL, self.rss);
        out
    }

    pub fn format_row(&self, item: &Row) -> String {
        let mut out = String::with_capacity(self.total());
        write_cell(&mut out, &item.socket.protocol.to_string(), self.proto);
        write_endpoint(
            &mut out,
            &sanitize(&item.socket.local.to_string()),
            self.endpoint,
        );
        write_cell(&mut out, &item.socket.state.to_string(), self.state);
        write_cell(&mut out, &item.name(), self.name);
        write_tail(&mut out, &item.rss(), self.rss);
        out
    }
}

fn write_cell(out: &mut String, text: &str, width: usize) {
    out.push_str(&pad_right(&truncate(text, width), width));
    out.push_str(COLUMN_GAP_TEXT);
}

fn write_endpoint(out: &mut String, text: &str, width: usize) {
    out.push_str(&pad_right(&truncate_left(text, width), width));
    out.push_str(COLUMN_GAP_TEXT);
}

fn write_tail(out: &mut String, text: &str, width: usize) {
    out.push_str(&truncate(text, width));
}

/// Anchos de las columnas según las filas y el ancho disponible.
pub fn layout_for(rows: &[Row], width: usize) -> ColumnLayout {
    let mut columns = ColumnLayout {
        proto: rune_len(PROTO_LABEL),
        endpoint: rune_len(ENDPOINT_LABEL),
        state: rune_len(STATE_LABEL),
        name: rune_len(NAME_LABEL),
        rss: rune_len(RSS_LABEL),
    };

    for item in rows {
        columns.proto = columns
            .proto
            .max(rune_len(&item.socket.protocol.to_string()));
        columns.endpoint = columns
            .endpoint
            .max(rune_len(&sanitize(&item.socket.local.to_string())));
        columns.state = columns.state.max(rune_len(&item.socket.state.to_string()));
        columns.name = columns.name.max(rune_len(&item.name()));
        columns.rss = columns.rss.max(rune_len(&item.rss()));
    }

    columns.endpoint = columns.endpoint.min(ENDPOINT_MAX);
    columns.name = columns.name.min(NAME_MAX);

    let mut need = columns.total().saturating_sub(width);
    if columns.total() <= width {
        return columns;
    }

    let mut shrunk = columns;
    need = take(&mut shrunk.name, NAME_MIN, need);
    need = take(&mut shrunk.endpoint, ENDPOINT_MIN, need);
    need = take(&mut shrunk.state, STATE_MIN, need);
    need = take(&mut shrunk.rss, RSS_MIN, need);
    take(&mut shrunk.proto, PROTO_MIN, need);

    shrunk
}

fn take(width: &mut usize, low: usize, need: usize) -> usize {
    if need == 0 {
        return 0;
    }
    let cut = (*width).saturating_sub(low).min(need);
    if cut == 0 {
        return need;
    }
    *width -= cut;
    need - cut
}

/// Filas del snapshot que pertenecen al scope y cumplen el filtro.
pub fn filtered(
    scope: Scope,
    needle: &str,
    sockets: &[Socket],
    processes: &HashMap<i32, Process>,
) -> Vec<Row> {
    let mut rows = Vec::with_capacity(sockets.len());
    for socket in sockets {
        if !socket.in_scope(scope) {
            continue;
        }
        let process = if socket.pid > 0 {
            processes.get(&socket.pid).cloned().unwrap_or_default()
        } else {
            Process::default()
        };
        let item = Row {
            socket: socket.clone(),
            process,
            text: String::new(),
        };
        if !matches(&item, needle) {
            continue;
        }
        rows.push(item);
    }
    rows
}

/// Comprueba el filtro case-insensitive sobre los campos visibles de la fila.
pub fn matches(item: &Row, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if contains_fold(&item.socket.protocol.to_string(), needle)
        || contains_fold(&item.socket.local.to_string(), needle)
        || contains_fold(&item.socket.remote.to_string(), needle)
        || contains_fold(&item.socket.state.to_string(), needle)
        || contains_fold(&item.socket.uid.to_string(), needle)
        || contains_fold(&item.process.user, needle)
    {
        return true;
    }
    if !item.socket.attributed() {
        return false;
    }
    contains_fold(&item.socket.pid.to_string(), needle) || contains_fold(&item.name(), needle)
}

fn contains_fold(haystack: &str, needle: &str) -> bool {
    needle.is_empty() || haystack.to_lowercase().contains(needle)
}

/// Ordena las filas de forma estable según el modo, con desempates fijos.
pub fn sort_rows(rows: &mut [Row], order: SortMode) {
    rows.sort_by(|left, right| {
        let primary = compare_rows(left, right, order);
        if primary != Ordering::Equal {
            return primary;
        }
        left.socket
            .local
            .port
            .cmp(&right.socket.local.port)
            .then_with(|| {
                protocol_rank(left.socket.protocol).cmp(&protocol_rank(right.socket.protocol))
            })
            .then_with(|| left.socket.inode.cmp(&right.socket.inode))
    });
}

fn compare_rows(left: &Row, right: &Row, order: SortMode) -> Ordering {
    match order {
        SortMode::Rss => right.process.rss.cmp(&left.process.rss),
        SortMode::Process => left.name().to_lowercase().cmp(&right.name().to_lowercase()),
        SortMode::Pid => left.socket.pid.cmp(&right.socket.pid),
        SortMode::Port => left.socket.local.port.cmp(&right.socket.local.port),
    }
}

pub(crate) fn protocol_rank(protocol: portview_core::domain::Protocol) -> u8 {
    use portview_core::domain::Protocol;
    match protocol {
        Protocol::Tcp => 0,
        Protocol::Tcp6 => 1,
        Protocol::Udp => 2,
        Protocol::Udp6 => 3,
    }
}

/// Indexa procesos por PID y agrupa los sockets de cada PID ordenados.
pub fn index_snapshot(snapshot: &Snapshot) -> (HashMap<i32, Process>, HashMap<i32, Vec<Socket>>) {
    let processes: HashMap<i32, Process> = snapshot
        .processes
        .iter()
        .map(|process| (process.pid, process.clone()))
        .collect();

    let mut by_pid: HashMap<i32, Vec<Socket>> = HashMap::new();
    for socket in &snapshot.sockets {
        if socket.pid <= 0 {
            continue;
        }
        by_pid.entry(socket.pid).or_default().push(socket.clone());
    }
    for sockets in by_pid.values_mut() {
        sockets.sort_by(compare_sockets);
    }

    (processes, by_pid)
}

/// Ordena los sockets de un proceso por puerto local, protocolo e inodo.
pub fn compare_sockets(left: &Socket, right: &Socket) -> Ordering {
    left.socket_local_port_cmp(right)
}

trait SocketPortCmp {
    fn socket_local_port_cmp(&self, other: &Socket) -> Ordering;
}

impl SocketPortCmp for Socket {
    fn socket_local_port_cmp(&self, other: &Socket) -> Ordering {
        self.local
            .port
            .cmp(&other.local.port)
            .then_with(|| protocol_rank(self.protocol).cmp(&protocol_rank(other.protocol)))
            .then_with(|| self.inode.cmp(&other.inode))
    }
}

pub fn truncate(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= width {
        return text.to_string();
    }
    if width == 1 {
        return "…".to_string();
    }
    let mut out: String = text.chars().take(width - 1).collect();
    out.push('…');
    out
}

pub fn truncate_left(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let runes: Vec<char> = text.chars().collect();
    if runes.len() <= width {
        return text.to_string();
    }
    if width == 1 {
        return "…".to_string();
    }
    let mut out = String::with_capacity(width);
    out.push('…');
    out.extend(&runes[runes.len() - width + 1..]);
    out
}

pub fn pad_right(text: &str, width: usize) -> String {
    let gap = width.saturating_sub(rune_len(text));
    if gap == 0 {
        text.to_string()
    } else {
        let mut out = String::with_capacity(text.len() + gap);
        out.push_str(text);
        out.extend(std::iter::repeat_n(' ', gap));
        out
    }
}

pub fn rune_len(text: &str) -> usize {
    text.chars().count()
}

/// Resume un fallo del monitor en una línea de estado.
pub fn describe_error(err: &MonitorError, timed_out: bool) -> String {
    match err {
        MonitorError::Domain(Error::Unavailable) => "monitor no disponible".to_string(),
        MonitorError::Domain(Error::Unsupported) | MonitorError::Unsupported { .. } => {
            "sistema no soportado".to_string()
        }
        MonitorError::Domain(Error::PermissionDenied) => {
            "permiso denegado sobre los procesos del sistema".to_string()
        }
        MonitorError::Domain(Error::NotFound) => "no encontrado".to_string(),
        MonitorError::Domain(Error::InvalidArgument) => "argumento inválido".to_string(),
        MonitorError::Domain(Error::ProcessProtected) => "proceso protegido".to_string(),
        MonitorError::Domain(Error::ProcessChanged) => {
            "el proceso cambió; refresca la tabla".to_string()
        }
        MonitorError::Domain(Error::TooLarge) => "demasiados elementos".to_string(),
        MonitorError::Cancelled => {
            if timed_out {
                "tiempo agotado".to_string()
            } else {
                "cancelado".to_string()
            }
        }
        MonitorError::Signal { .. } => summarize(&err.to_string()),
    }
}

/// Primera línea saneada, recortada y acotada a 160 celdas.
pub fn summarize(message: &str) -> String {
    let line = message.split('\n').next().unwrap_or("");
    truncate(sanitize(line).trim(), MAX_ERROR_CELLS)
}

/// Aviso de confirmación de una señal enviada.
pub fn notice_of(pid: i32, name: &str, signal: Signal) -> String {
    let prefix = match signal {
        Signal::Kill => "kill -9 enviado a ",
        Signal::Term => "SIGTERM enviado a ",
    };
    format!("{prefix}{} (pid {pid})", sanitize(name))
}

/// Nombre visible de la señal para el modal y los botones contextuales.
pub fn signal_label(signal: Signal) -> &'static str {
    match signal {
        Signal::Kill => "SIGKILL",
        Signal::Term => "SIGTERM",
    }
}

/// Datos revalidados de la señal que el modal muestra al usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignalPrompt {
    pub socket_id: String,
    pub target: ProcessRef,
    pub pid: i32,
    pub name: String,
    pub signal: Signal,
    pub socket_text: String,
}

/// Estado del campo de filtro editable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterInput {
    text: String,
    cursor: usize,
}

impl FilterInput {
    pub fn set(&mut self, text: &str) {
        self.text = text.chars().take(FILTER_CHAR_LIMIT).collect();
        self.cursor = self.text.chars().count();
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub(super) fn insert(&mut self, ch: char) -> bool {
        if self.text.chars().count() >= FILTER_CHAR_LIMIT {
            return false;
        }
        let mut chars: Vec<char> = self.text.chars().collect();
        let at = self.cursor.min(chars.len());
        chars.insert(at, ch);
        self.text = chars.into_iter().collect();
        self.cursor = at + 1;
        true
    }

    pub(super) fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let mut chars: Vec<char> = self.text.chars().collect();
        let at = self.cursor.min(chars.len());
        if at == 0 {
            return false;
        }
        chars.remove(at - 1);
        self.text = chars.into_iter().collect();
        self.cursor = at - 1;
        true
    }

    pub(super) fn delete(&mut self) -> bool {
        let mut chars: Vec<char> = self.text.chars().collect();
        if self.cursor >= chars.len() {
            return false;
        }
        chars.remove(self.cursor);
        self.text = chars.into_iter().collect();
        true
    }

    pub(super) fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub(super) fn right(&mut self) {
        let len = self.text.chars().count();
        self.cursor = (self.cursor + 1).min(len);
    }

    pub(super) fn home(&mut self) {
        self.cursor = 0;
    }

    pub(super) fn end(&mut self) {
        self.cursor = self.text.chars().count();
    }
}

/// Tabla de puertos; no hace I/O fuera de los efectos.
pub struct Model {
    pub(super) monitor: Option<Arc<dyn MonitorService>>,
    pub(super) keys: Registry,
    pub(super) interval: Duration,
    pub(super) snapshot_timeout: Duration,
    pub(super) action_timeout: Duration,

    pub(super) sockets: Vec<Socket>,
    pub(super) processes: HashMap<i32, Process>,
    pub(super) by_pid: HashMap<i32, Vec<Socket>>,
    pub(super) counts: Counts,
    pub(super) loaded: bool,

    pub(super) rows: Vec<Row>,
    pub(super) header: String,
    pub(super) cursor: usize,
    pub(super) offset: usize,

    pub(super) scope: Scope,
    pub(super) order: SortMode,
    pub(super) filter: String,
    pub(super) needle: String,
    pub(super) editing: bool,
    pub(super) input: FilterInput,

    pub(super) selected: Socket,
    pub(super) owner: Process,
    pub(super) siblings: Vec<Socket>,
    pub(super) has_selection: bool,

    pub(super) loading: bool,
    pub(super) writing: bool,
    pub(super) snapshot_seq: u64,
    pub(super) action_seq: u64,

    pub(super) err: Option<MonitorError>,
    pub(super) err_timed_out: bool,
    pub(super) action_err: Option<MonitorError>,
    pub(super) action_err_timed_out: bool,
    pub(super) notice: String,

    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) bounds: Rect,
    pub(super) row_rects: Vec<Rect>,
}

impl Model {
    /// Crea la tabla y fija sus bounds por defecto.
    pub fn new(deps: Deps) -> Self {
        let keys = if deps.keys.all().is_empty() {
            Registry::default()
        } else {
            deps.keys
        };
        let interval = if deps.interval.is_zero() {
            DEFAULT_INTERVAL
        } else {
            deps.interval
        };
        let mut model = Self {
            monitor: deps.monitor,
            keys,
            interval,
            snapshot_timeout: SNAPSHOT_TIMEOUT,
            action_timeout: ACTION_TIMEOUT,
            sockets: Vec::new(),
            processes: HashMap::new(),
            by_pid: HashMap::new(),
            counts: Counts::default(),
            loaded: false,
            rows: Vec::new(),
            header: String::new(),
            cursor: 0,
            offset: 0,
            scope: Scope::All,
            order: SortMode::Port,
            filter: String::new(),
            needle: String::new(),
            editing: false,
            input: FilterInput::default(),
            selected: Socket::default(),
            owner: Process::default(),
            siblings: Vec::new(),
            has_selection: false,
            loading: false,
            writing: false,
            snapshot_seq: 0,
            action_seq: 0,
            err: None,
            err_timed_out: false,
            action_err: None,
            action_err_timed_out: false,
            notice: String::new(),
            width: 0,
            height: 0,
            bounds: Rect::ZERO,
            row_rects: Vec::new(),
        };
        model.set_bounds(0, 0, DEFAULT_WIDTH, DEFAULT_HEIGHT);
        model
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }

    pub fn interval(&self) -> Duration {
        self.interval
    }

    pub fn order(&self) -> SortMode {
        self.order
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn header(&self) -> &str {
        &self.header
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn needle(&self) -> &str {
        &self.needle
    }

    pub fn editing(&self) -> bool {
        self.editing
    }

    pub fn input(&self) -> &FilterInput {
        &self.input
    }

    pub fn input_text(&self) -> &str {
        self.input.text()
    }

    pub fn loading(&self) -> bool {
        self.loading || self.writing || (!self.loaded && self.err.is_none())
    }

    pub fn writing(&self) -> bool {
        self.writing
    }

    pub fn has_selection(&self) -> bool {
        self.has_selection
    }

    pub fn captures_input(&self) -> bool {
        self.editing
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    pub fn err(&self) -> Option<&MonitorError> {
        self.action_err.as_ref().or(self.err.as_ref())
    }

    pub fn load_err(&self) -> Option<&MonitorError> {
        self.err.as_ref()
    }

    pub fn action_err(&self) -> Option<&MonitorError> {
        self.action_err.as_ref()
    }

    pub fn notice(&self) -> &str {
        &self.notice
    }

    pub fn selection(&self) -> (Socket, Process, Vec<Socket>, bool) {
        if !self.has_selection {
            return (Socket::default(), Process::default(), Vec::new(), false);
        }
        (
            self.selected.clone(),
            self.owner.clone(),
            self.siblings.clone(),
            true,
        )
    }

    pub fn selected_id(&self) -> Option<String> {
        if self.has_selection {
            Some(self.selected.id())
        } else {
            None
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn row_rects(&self) -> &[Rect] {
        &self.row_rects
    }

    pub fn row_rect(&self, index: usize) -> Option<Rect> {
        let local = index.checked_sub(self.offset)?;
        self.row_rects.get(local).copied()
    }

    pub fn snapshot_seq(&self) -> u64 {
        self.snapshot_seq
    }

    pub fn action_seq(&self) -> u64 {
        self.action_seq
    }

    pub fn keys(&self) -> &Registry {
        &self.keys
    }

    pub fn monitor(&self) -> Option<Arc<dyn MonitorService>> {
        self.monitor.clone()
    }

    pub fn snapshot_timeout(&self) -> Duration {
        self.snapshot_timeout
    }

    pub fn action_timeout(&self) -> Duration {
        self.action_timeout
    }

    #[cfg(test)]
    pub(super) fn set_timeouts(&mut self, snapshot_timeout: Duration, action_timeout: Duration) {
        self.snapshot_timeout = snapshot_timeout;
        self.action_timeout = action_timeout;
    }

    pub fn current_error_text(&self) -> Option<String> {
        if let Some(err) = &self.action_err {
            return Some(describe_error(err, self.action_err_timed_out));
        }
        self.err
            .as_ref()
            .map(|err| describe_error(err, self.err_timed_out))
    }

    pub fn load_error_text(&self) -> Option<String> {
        self.err
            .as_ref()
            .map(|err| describe_error(err, self.err_timed_out))
    }

    pub fn action_error_text(&self) -> Option<String> {
        self.action_err
            .as_ref()
            .map(|err| describe_error(err, self.action_err_timed_out))
    }

    /// Marca la señal como rechazada porque la identidad del proceso cambió.
    pub fn report_process_changed(&mut self) {
        self.notice.clear();
        self.action_err = Some(MonitorError::Domain(Error::ProcessChanged));
        self.action_err_timed_out = false;
    }

    /// Coloca la tabla en la ventana y recalcula la ventana visible.
    pub fn set_bounds(&mut self, x: usize, y: usize, width: usize, height: usize) {
        let resized = width != self.width;
        self.width = width;
        self.height = height;
        self.bounds = Rect::new(x, y, width, height);
        if resized {
            self.rebuild_rows();
        }
        self.sync();
    }

    /// Cambia el scope conservando el socket seleccionado por identidad.
    pub fn set_scope(&mut self, scope: Scope) {
        if self.scope == scope {
            return;
        }
        let id = self.selected_id();
        self.scope = scope;
        self.rebuild_rows();
        if let Some(id) = id {
            self.focus_by_id(&id);
        }
        self.sync();
    }

    pub fn rebuild_rows(&mut self) {
        let mut rows = filtered(self.scope, &self.needle, &self.sockets, &self.processes);
        sort_rows(&mut rows, self.order);
        let columns = layout_for(&rows, self.width.saturating_sub(GUTTER_WIDTH));
        self.header = columns.header();
        for row in &mut rows {
            row.text = columns.format_row(row);
        }
        self.rows = rows;
    }

    pub fn sync(&mut self) {
        let rows = self.rows.len();
        let last = rows.saturating_sub(1);
        if self.cursor > last {
            self.cursor = last;
        }
        let max_offset = rows.saturating_sub(self.body_height());
        if self.offset > max_offset {
            self.offset = max_offset;
        }
        self.scroll_to_cursor();
        self.mark_rows();
        self.sync_selection();
    }

    pub fn scroll_to_cursor(&mut self) {
        let height = self.body_height();
        if height == 0 {
            return;
        }
        if self.cursor < self.offset {
            self.offset = self.cursor;
        }
        if self.cursor >= self.offset + height {
            self.offset = self.cursor - height + 1;
        }
    }

    pub fn mark_rows(&mut self) {
        self.row_rects.clear();
        let count = self
            .body_height()
            .min(self.rows.len().saturating_sub(self.offset));
        if count == 0 || self.width == 0 {
            return;
        }
        let top = self.bounds.y + HEADER_ROWS + self.filter_rows();
        for index in 0..count {
            self.row_rects
                .push(Rect::new(self.bounds.x, top + index, self.bounds.width, 1));
        }
    }

    pub fn row_at(&self, x: usize, y: usize) -> Option<usize> {
        if !self.bounds.contains(x, y) {
            return None;
        }
        for (index, rect) in self.row_rects.iter().enumerate() {
            if !rect.contains(x, y) {
                continue;
            }
            let row = self.offset + index;
            if row < self.rows.len() {
                return Some(row);
            }
            return None;
        }
        None
    }

    pub fn sync_selection(&mut self) {
        self.selected = Socket::default();
        self.owner = Process::default();
        self.siblings.clear();
        self.has_selection = false;
        if self.cursor >= self.rows.len() {
            return;
        }
        let item = &self.rows[self.cursor];
        self.selected = item.socket.clone();
        self.owner = item.process.clone();
        self.has_selection = true;
        if item.socket.pid > 0
            && let Some(siblings) = self.by_pid.get(&item.socket.pid)
        {
            self.siblings = siblings.clone();
        }
    }

    pub fn focus_by_id(&mut self, id: &str) {
        if let Some(index) = self.rows.iter().position(|item| item.socket.id() == id) {
            self.cursor = index;
        }
    }

    pub fn body_height(&self) -> usize {
        let rows = self
            .height
            .saturating_sub(HEADER_ROWS + FOOTER_ROWS + self.filter_rows());
        rows.max(MIN_ROWS)
    }

    pub fn filter_rows(&self) -> usize {
        if self.editing || !self.filter.is_empty() {
            1
        } else {
            0
        }
    }

    pub fn meta_text(&self) -> String {
        let mut parts = vec![
            scope_label(self.scope).to_string(),
            count_label(self.rows.len()),
            format!("orden: {}", self.order),
        ];
        let body = self.body_height();
        if self.rows.len() > body {
            let first = self.offset + 1;
            let last = (self.offset + body).min(self.rows.len());
            parts.push(format!("{first}-{last}/{}", self.rows.len()));
        }
        parts.join(COLUMN_SEPARATOR)
    }

    /// Título visible de la tabla (`puertos` y meta).
    pub fn footer_hints(&self, available: usize) -> String {
        if available == 0 {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::with_capacity(7);
        if self.editing {
            parts.push(format!(
                "{}/{}: cerrar el filtro",
                self.keys.label(Action::FilterApply),
                self.keys.label(Action::FilterCancel)
            ));
        }
        parts.extend([
            "↑↓ mover".to_string(),
            format!("{} orden", self.keys.label(Action::PortsSort)),
            format!("{} filtro", self.keys.label(Action::PortsFilter)),
            format!("{} kill", self.keys.label(Action::PortsKill)),
            format!("{} TERM", self.keys.label(Action::PortsTerm)),
            format!("{} refrescar", self.keys.label(Action::PortsRefresh)),
        ]);
        let mut joined = parts.join(COLUMN_SEPARATOR);
        while parts.len() > 1 && rune_len(&joined) > available {
            parts.pop();
            joined = parts.join(COLUMN_SEPARATOR);
        }
        if rune_len(&joined) > available {
            String::new()
        } else {
            joined
        }
    }

    pub fn footer_status(&self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(2);
        if self.writing {
            parts.push("enviando señal…".to_string());
        } else if !self.notice.is_empty() {
            parts.push(sanitize(&self.notice));
        }
        if let Some(err) = self.action_error_text() {
            parts.push(format!("error: {err}"));
        } else if !self.rows.is_empty()
            && let Some(err) = self.load_error_text()
        {
            parts.push(format!("error: {err}"));
        }
        parts.join(COLUMN_SEPARATOR)
    }

    pub fn footer_text(&self) -> String {
        let left = self.footer_status();
        if left.is_empty() {
            return self.footer_hints(self.width);
        }
        let left_len = rune_len(&left);
        let available = self.width.saturating_sub(left_len + 1);
        let right = self.footer_hints(available);
        if right.is_empty() {
            return left;
        }
        let gap = self.width.saturating_sub(left_len + rune_len(&right));
        if gap < 1 {
            return left;
        }
        format!("{left}{}{right}", " ".repeat(gap))
    }

    pub fn state_text(&self) -> Option<String> {
        if !self.rows.is_empty() {
            return None;
        }
        if self.err.is_none() && !self.loaded {
            return Some("cargando…".to_string());
        }
        if let Some(err) = &self.err {
            match err {
                MonitorError::Domain(Error::Unavailable) => {
                    return Some(self.unavailable_text(false));
                }
                MonitorError::Domain(Error::Unsupported) | MonitorError::Unsupported { .. } => {
                    return Some(self.unavailable_text(true));
                }
                MonitorError::Cancelled if self.err_timed_out => {
                    return Some("error: tiempo agotado".to_string());
                }
                _ => {
                    return Some(format!(
                        "error: {}",
                        describe_error(err, self.err_timed_out)
                    ));
                }
            }
        }
        if !self.needle.is_empty() {
            return Some("sin coincidencias para el filtro".to_string());
        }
        Some("sin puertos en esta pestaña".to_string())
    }

    pub fn unavailable_text(&self, unsupported: bool) -> String {
        let hint = format!(
            " · pulsa {} para reintentar",
            self.keys.label(Action::PortsRefresh)
        );
        if unsupported {
            format!("sistema no soportado{hint}")
        } else {
            format!("monitor no disponible · revisa el acceso a los procesos del sistema{hint}")
        }
    }
}

pub fn scope_label(scope: Scope) -> &'static str {
    match scope {
        Scope::Listen => "escuchando",
        Scope::Connected => "conectadas",
        Scope::All => "todas",
    }
}

pub fn count_label(count: usize) -> String {
    match count {
        0 => "sin puertos".to_string(),
        1 => "1 puerto".to_string(),
        other => format!("{other} puertos"),
    }
}

pub fn process_ref(process: &Process) -> ProcessRef {
    process.process_ref()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use portview_core::domain::{Error, Protocol, SocketState};

    use super::super::test_support::{
        FakeMonitor, KIB, MIB, as_service, empty_registry, feed, feed_key, feed_snapshot,
        many_sockets, sample_snapshot,
    };
    use super::super::update::Message;
    use super::super::view;
    use super::*;
    use crate::components::WheelDirection;

    fn test_model(monitor: Option<Arc<FakeMonitor>>) -> Model {
        let monitor = monitor.and_then(|monitor| as_service(&monitor));
        let mut model = Model::new(Deps {
            monitor,
            keys: portview_core::keymap::Registry::default(),
            interval: Duration::from_nanos(1),
        });
        model.set_bounds(0, 0, 100, 24);
        model
    }

    fn loaded_model(monitor: Option<Arc<FakeMonitor>>) -> Model {
        let mut model = test_model(monitor);
        feed_snapshot(&mut model, 0, Ok(sample_snapshot()));
        model
    }

    fn plain(model: &Model) -> String {
        view::plain_lines(model).join("\n")
    }

    fn empty_snapshot() -> Snapshot {
        Snapshot {
            taken_at: std::time::SystemTime::UNIX_EPOCH,
            sockets: Vec::new(),
            processes: Vec::new(),
            truncated: false,
        }
    }

    fn ports_of(model: &Model) -> Vec<u16> {
        model
            .rows()
            .iter()
            .map(|row| row.socket.local.port)
            .collect()
    }

    fn type_filter(model: &mut Model, text: &str) {
        feed_key(model, "/");
        for ch in text.chars() {
            feed_key(model, &ch.to_string());
        }
    }

    fn check_view(model: &Model, label: &str) {
        let lines = view::plain_lines(model);
        assert_eq!(lines.len(), model.height(), "{label}: line count");
        for (index, line) in lines.iter().enumerate() {
            assert_eq!(
                line.chars().count(),
                model.width(),
                "{label}: line {index} width"
            );
        }
    }

    #[test]
    fn new_defaults() {
        let mut model = Model::new(Deps {
            keys: portview_core::keymap::Registry::default(),
            ..Deps::default()
        });
        assert_eq!(model.interval(), Duration::from_secs(1));
        assert_eq!(model.scope(), Scope::All);
        assert!(model.loading());
        assert!(!model.captures_input());
        assert_eq!(model.counts(), Counts::default());
        assert!(!model.selection().3);
        assert!(model.err().is_none());
        assert_eq!(model.height(), DEFAULT_HEIGHT);
        assert_eq!(model.width(), DEFAULT_WIDTH);

        let lines = view::plain_lines(&model);
        assert_eq!(lines.len(), DEFAULT_HEIGHT);
        for line in &lines {
            assert_eq!(line.chars().count(), DEFAULT_WIDTH);
        }
        assert!(plain(&model).contains("cargando…"));

        model = Model::new(Deps {
            keys: empty_registry(),
            interval: Duration::from_millis(1),
            ..Deps::default()
        });
        assert_eq!(model.interval(), Duration::from_millis(1));
        assert!(!model.keys().all().is_empty());
    }

    #[test]
    fn snapshot_applies_the_scope() {
        let mut model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        assert_eq!(model.rows().len(), 6);

        model.set_scope(Scope::Listen);
        assert_eq!(model.rows().len(), 5);
        for row in model.rows() {
            assert!(row.socket.is_listening());
        }

        model.set_scope(Scope::Connected);
        assert_eq!(model.rows().len(), 1);
        assert_eq!(model.rows()[0].socket.inode, 33);

        model.set_scope(Scope::All);
        assert_eq!(model.rows().len(), 6);
    }

    #[test]
    fn endpoint_keeps_the_port_when_truncated() {
        assert_eq!(truncate_left("127.0.0.1:34567", 13), "….0.0.1:34567");
        assert_eq!(truncate_left("*:8080", 13), "*:8080");
    }

    #[test]
    fn rows_are_ordered_by_port() {
        let model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        assert_eq!(ports_of(&model), vec![80, 3000, 3001, 5353, 5432, 5432]);
        assert_eq!(model.rows()[0].socket.inode, 11);

        let text = plain(&model);
        for want in [
            "PROTO",
            "ENDPOINT",
            "ESTADO",
            "PROCESO",
            "RSS",
            "puertos",
            "todas",
            "6 puertos",
            "orden: puerto",
            "*:80",
            "listen",
            "nginx",
            "12.0 MiB",
            "established",
            "?",
        ] {
            assert!(text.contains(want), "missing {want:?}");
        }

        let orphans: Vec<_> = model
            .rows()
            .iter()
            .filter(|row| !row.socket.attributed())
            .collect();
        assert_eq!(orphans.len(), 1);
        assert!(orphans[0].text.contains('?'));
        assert!(orphans[0].text.ends_with('-'));
    }

    #[test]
    fn selection_is_cached_and_keeps_the_id_across_refreshes() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded_model(Some(monitor.clone()));

        feed_key(&mut model, "down");
        let (socket, process, siblings, ok) = model.selection();
        assert!(ok);
        assert_eq!(socket.inode, 45);
        assert_eq!(process.name, "node");
        let ports: Vec<u16> = siblings.iter().map(|item| item.local.port).collect();
        assert_eq!(ports, vec![3000, 3001]);

        let mut refreshed = sample_snapshot();
        refreshed.processes.push(Process {
            pid: 400,
            name: "sshd".into(),
            rss: 4 * MIB,
            ..Process::default()
        });
        refreshed.sockets.insert(
            0,
            Socket {
                protocol: Protocol::Tcp,
                local: portview_core::domain::Endpoint {
                    addr: "127.0.0.1".into(),
                    port: 22,
                },
                state: SocketState::Listen,
                inode: 66,
                pid: 400,
                ..Socket::default()
            },
        );
        monitor.set_snapshot(refreshed);

        feed_key(&mut model, "r");
        assert_eq!(model.rows().len(), 7);
        assert_eq!(model.cursor(), 2);
        let (socket, process, _, ok) = model.selection();
        assert!(ok);
        assert_eq!(socket.inode, 45);
        assert_eq!(process.name, "node");
    }

    #[test]
    fn set_scope_keeps_the_selected_socket() {
        let mut model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        feed_key(&mut model, "end");
        let (socket, _, _, ok) = model.selection();
        assert!(ok);
        assert_eq!(socket.inode, 33);

        model.set_scope(Scope::Connected);
        let (socket, _, _, ok) = model.selection();
        assert!(ok);
        assert_eq!(socket.inode, 33);
        assert_eq!(model.cursor(), 0);

        model.set_scope(Scope::All);
        let (socket, _, _, _) = model.selection();
        assert_eq!(socket.inode, 33);
        assert_eq!(model.scope(), Scope::All);
        assert!(plain(&model).contains("todas"));
    }

    #[test]
    fn sort_cycles_the_order() {
        let mut model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        feed_key(&mut model, "s");
        assert!(plain(&model).contains("orden: rss"));
        assert_eq!(model.rows()[0].socket.pid, 200);
        assert_eq!(model.rows().last().map(|row| row.socket.pid), Some(0));

        feed_key(&mut model, "s");
        assert!(plain(&model).contains("orden: proceso"));
        assert_eq!(model.rows()[0].name(), "?");
        assert_eq!(model.rows()[1].name(), "nginx");

        feed_key(&mut model, "s");
        assert!(plain(&model).contains("orden: pid"));
        let pids: Vec<i32> = model.rows().iter().map(|row| row.socket.pid).collect();
        assert_eq!(pids, vec![0, 100, 200, 200, 300, 300]);

        feed_key(&mut model, "s");
        assert!(plain(&model).contains("orden: puerto"));
        assert_eq!(ports_of(&model), vec![80, 3000, 3001, 5353, 5432, 5432]);
    }

    #[test]
    fn filter_narrows_and_escape_clears() {
        let mut model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        feed_key(&mut model, "/");
        assert!(model.captures_input());
        for ch in "postgres".chars() {
            feed_key(&mut model, &ch.to_string());
        }
        assert_eq!(model.rows().len(), 2);
        assert!(plain(&model).contains("filtro"));

        feed_key(&mut model, "enter");
        assert!(!model.captures_input());
        assert_eq!(model.filter(), "postgres");
        assert_eq!(model.rows().len(), 2);

        feed_key(&mut model, "esc");
        assert_eq!(model.filter(), "");
        assert!(!model.captures_input());
        assert_eq!(model.rows().len(), 6);
    }

    #[test]
    fn filter_matches_every_field() {
        let mut model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));

        type_filter(&mut model, "5432");
        assert_eq!(model.rows().len(), 2);
        feed_key(&mut model, "esc");

        type_filter(&mut model, "www-data");
        assert_eq!(model.rows().len(), 1);
        assert_eq!(model.rows()[0].socket.pid, 100);
        feed_key(&mut model, "esc");

        type_filter(&mut model, "UDP");
        assert_eq!(model.rows().len(), 1);
        assert_eq!(model.rows()[0].socket.protocol, Protocol::Udp);
        feed_key(&mut model, "esc");

        type_filter(&mut model, "991");
        assert_eq!(model.rows().len(), 1);
        assert_eq!(model.rows()[0].socket.uid, 991);
        feed_key(&mut model, "esc");

        type_filter(&mut model, "no-existe");
        assert!(plain(&model).contains("sin coincidencias para el filtro"));
    }

    #[test]
    fn counts_summarise_the_whole_snapshot() {
        let mut model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        let want = Counts {
            ports: 6,
            listening: 5,
            connected: 1,
            processes: 3,
            rss: 12 * MIB + 256 * MIB + 90 * KIB,
        };
        assert_eq!(model.counts(), want);
        model.set_scope(Scope::Connected);
        type_filter(&mut model, "n");
        assert_eq!(model.counts(), want);
    }

    #[test]
    fn state_lines_explain_every_empty_table() {
        let mut unavailable = Model::new(Deps {
            keys: portview_core::keymap::Registry::default(),
            interval: Duration::from_nanos(1),
            ..Deps::default()
        });
        unavailable.set_bounds(0, 0, 100, 24);
        feed_snapshot(
            &mut unavailable,
            0,
            Err(portview_core::ports::MonitorError::Domain(
                Error::Unavailable,
            )),
        );
        assert!(matches!(
            unavailable.err(),
            Some(portview_core::ports::MonitorError::Domain(
                Error::Unavailable
            ))
        ));
        let text = plain(&unavailable);
        assert!(text.contains("monitor no disponible"));
        assert!(text.contains("reintentar"));
        assert!(text.contains('r'));

        let mut unsupported = test_model(None);
        feed_snapshot(
            &mut unsupported,
            0,
            Err(portview_core::ports::MonitorError::Domain(
                Error::Unsupported,
            )),
        );
        assert!(plain(&unsupported).contains("sistema no soportado"));

        let mut empty = test_model(Some(Arc::new(FakeMonitor::new(empty_snapshot()))));
        feed_snapshot(&mut empty, 0, Ok(empty_snapshot()));
        assert!(!empty.loading());
        assert!(plain(&empty).contains("sin puertos en esta pestaña"));

        let mut filtered = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        filtered.set_bounds(0, 0, 100, 24);
        filtered.set_scope(Scope::Connected);
        type_filter(&mut filtered, "nada-que-ver");
        assert!(plain(&filtered).contains("sin coincidencias para el filtro"));
    }

    #[test]
    fn click_selects_the_row_under_the_pointer() {
        let mut model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        model.set_bounds(4, 2, 100, 24);
        feed(
            &mut model,
            Message::Click {
                x: 6,
                y: 5,
                left: true,
            },
        );
        assert_eq!(model.cursor(), 1);
        let (socket, _, _, ok) = model.selection();
        assert!(ok);
        assert_eq!(socket.inode, 45);

        for (x, y, left) in [(6, 3, true), (200, 40, true), (6, 5, false)] {
            feed(&mut model, Message::Click { x, y, left });
            assert_eq!(model.cursor(), 1);
        }

        feed_key(&mut model, "/");
        feed(
            &mut model,
            Message::Click {
                x: 6,
                y: 5,
                left: true,
            },
        );
        let (socket, _, _, _) = model.selection();
        assert_eq!(socket.inode, 11);
    }

    #[test]
    fn wheel_scrolls_the_window() {
        let monitor = Arc::new(FakeMonitor::new(many_sockets(30)));
        let mut model = test_model(Some(monitor));
        model.set_bounds(0, 0, 100, 10);
        feed_snapshot(&mut model, 0, Ok(many_sockets(30)));
        assert_eq!(model.body_height(), 7);

        feed(&mut model, Message::Wheel(WheelDirection::Down));
        assert_eq!(model.offset(), 3);
        assert_eq!(model.cursor(), 0);
        assert!(plain(&model).contains("4-10/30"));

        feed_snapshot(&mut model, 0, Ok(many_sockets(30)));
        assert_eq!(model.offset(), 3);
        assert_eq!(model.cursor(), 0);

        feed(&mut model, Message::Wheel(WheelDirection::Up));
        assert_eq!(model.offset(), 0);

        for _ in 0..20 {
            feed(&mut model, Message::Wheel(WheelDirection::Down));
        }
        assert_eq!(model.offset(), 30 - 7);
        let text = plain(&model);
        assert!(!text.contains("127.0.0.1:1000"));
        assert!(text.contains("127.0.0.1:1029"));
        assert!(text.contains("24-30/30"));
    }

    #[test]
    fn view_keeps_the_line_and_width_invariants() {
        let sizes = [(40, 10), (80, 10), (120, 10), (40, 24), (80, 24), (120, 24)];
        for (width, height) in sizes {
            let mut loaded = test_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
            loaded.set_bounds(0, 0, width, height);
            feed_snapshot(&mut loaded, 0, Ok(sample_snapshot()));
            check_view(&loaded, &format!("loaded {width}x{height}"));
            if width >= 80 {
                assert!(plain(&loaded).contains("256.0 MiB"));
            }

            let mut empty = test_model(Some(Arc::new(FakeMonitor::new(empty_snapshot()))));
            empty.set_bounds(0, 0, width, height);
            feed_snapshot(&mut empty, 0, Ok(empty_snapshot()));
            check_view(&empty, &format!("empty {width}x{height}"));

            let mut filtering = loaded;
            type_filter(&mut filtering, "no-existe");
            check_view(&filtering, &format!("filtering {width}x{height}"));

            feed_key(&mut filtering, "enter");
            check_view(&filtering, &format!("filtered {width}x{height}"));
        }

        let mut tiny = test_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        tiny.set_bounds(0, 0, 12, 2);
        check_view(&tiny, "tiny");
    }

    #[test]
    fn view_pads_every_row_to_the_width() {
        let mut model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        model.set_bounds(0, 0, 60, 12);
        let lines = view::plain_lines(&model);
        for (index, line) in lines.iter().enumerate() {
            assert_eq!(line.chars().count(), 60, "line {index}");
        }
        let header = &lines[1];
        assert!(
            header
                .strip_prefix("  ")
                .is_some_and(|rest| rest.starts_with("PROTO"))
        );
        assert!(header.trim_end().ends_with("RSS"));
    }

    #[test]
    fn selected_row_uses_the_gutter_and_no_reverse_video() {
        let model = loaded_model(Some(Arc::new(FakeMonitor::new(sample_snapshot()))));
        let lines = view::plain_lines(&model);
        let selected: Vec<_> = lines
            .iter()
            .filter(|line| line.contains(SELECTION_MARKER))
            .collect();
        assert_eq!(selected.len(), 1);
        assert!(selected[0].starts_with(&format!("{SELECTION_MARKER} ")));
        assert!(model.rows()[1].text.starts_with("tcp"));
        let text = lines.join("\n");
        assert!(!text.contains("\x1b[7m"));
    }
}
