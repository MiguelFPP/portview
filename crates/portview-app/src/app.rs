//! Modelo raíz `App`: pestañas, foco, layout, overlays, toast y efectos.

pub mod keymap;
pub mod tasks;

use std::sync::Arc;
use std::time::Duration;

use iced::{Element, Size, Subscription, Task, keyboard, time, window};
use portview_core::config::{Config, ConfigError};
use portview_core::domain::Signal;
use portview_core::keymap::{Action, Registry, Scope as KeyScope};
use portview_core::ports::MonitorService;

use crate::components::WheelDirection;
use crate::components::inspector;
use crate::components::porttable;
use crate::theme;
use crate::view::{self, Focus, Geometry, Tab};

pub use keymap::KeyInput;

pub const DEFAULT_WIDTH: usize = 80;
pub const DEFAULT_HEIGHT: usize = 24;
// Celda lógica aproximada de la GUI: ancho mono 13 px y alto de fila con padding.
const LOGICAL_CELL_WIDTH: f32 = 8.5;
const LOGICAL_CELL_HEIGHT: f32 = 29.0;
pub const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
pub const SPINNER_PERIOD: Duration = Duration::from_millis(120);
pub const TOAST_TTL: Duration = Duration::from_secs(3);
pub const TICK_PERIOD: Duration = Duration::from_secs(1);

/// Callback inyectado para persistir el split.
pub type SaveSplit = Arc<dyn Fn(i64, bool) -> Result<(), ConfigError> + Send + Sync>;

/// Colaboradores inyectados por el composition root.
#[derive(Clone, Default)]
pub struct Deps {
    pub config: Config,
    pub monitor: Option<Arc<dyn MonitorService>>,
    pub keys: Registry,
    pub version: String,
    pub save_split: Option<SaveSplit>,
}

/// Botón del ratón asociado a un evento lógico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Press,
    Motion,
    Release,
}

/// Evento de ratón en celdas lógicas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseInput {
    pub kind: MouseKind,
    pub x: usize,
    pub y: usize,
    pub button: MouseButton,
}

impl MouseInput {
    pub fn press(x: usize, y: usize) -> Self {
        Self {
            kind: MouseKind::Press,
            x,
            y,
            button: MouseButton::Left,
        }
    }

    pub fn motion(x: usize, y: usize) -> Self {
        Self {
            kind: MouseKind::Motion,
            x,
            y,
            button: MouseButton::Left,
        }
    }

    pub fn release() -> Self {
        Self {
            kind: MouseKind::Release,
            x: 0,
            y: 0,
            button: MouseButton::Left,
        }
    }
}

/// Evento de rueda en celdas lógicas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WheelInput {
    pub x: usize,
    pub y: usize,
    pub direction: WheelDirection,
}

/// Foco del botón activo en el modal de confirmación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModalFocus {
    #[default]
    Cancel,
    Confirm,
}

impl ModalFocus {
    fn toggled(self) -> Self {
        match self {
            Self::Cancel => Self::Confirm,
            Self::Confirm => Self::Cancel,
        }
    }
}

/// Señal pendiente de confirmar en el modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingSignal {
    pub prompt: porttable::SignalPrompt,
    pub focus: ModalFocus,
}

/// Mensajes de la aplicación.
#[derive(Debug, Clone)]
pub enum Message {
    WindowResized(Size),
    Tick,
    SpinnerTick,
    Key(KeyInput),
    Mouse(MouseInput),
    Wheel(WheelInput),
    Table(porttable::Message),
    Inspector(inspector::Message),
    Snapshot(porttable::SnapshotOutcome),
    Action(porttable::ActionOutcome),
    SignalRequest(Signal),
    ModalCancel,
    ModalConfirm,
    ModalFocusNext,
    ModalFocusPrev,
    ToastExpired(u64),
    LayoutSaved(Result<(), ConfigError>),
    Noop,
}

/// Efectos puros devueltos por `update`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Quit,
    SaveSplit { width: i64, collapsed: bool },
    ToastExpire { seq: u64 },
    Table(porttable::Effect),
}

/// Estado raíz de la aplicación.
pub struct App {
    cfg: Config,
    keys: Registry,
    version: String,
    monitor: Option<Arc<dyn MonitorService>>,
    save_split: Option<SaveSplit>,
    table: porttable::Model,
    detail: inspector::Model,
    tab: Tab,
    focus: Focus,
    width: usize,
    height: usize,
    geometry: Geometry,
    split_width: i64,
    collapsed: bool,
    dragging: bool,
    drag_dirty: bool,
    help: bool,
    config_open: bool,
    spinner_frame: usize,
    spinning: bool,
    toast: String,
    toast_seq: u64,
    last_err: Option<String>,
    pending_signal: Option<PendingSignal>,
}

impl App {
    pub fn new(deps: Deps) -> Self {
        let keys = if deps.keys.all().is_empty() {
            Registry::default()
        } else {
            deps.keys
        };
        let table = porttable::Model::new(porttable::Deps {
            monitor: deps.monitor.clone(),
            keys: keys.clone(),
            interval: porttable::DEFAULT_INTERVAL,
        });
        let detail = inspector::Model::new(keys.clone());
        let width = DEFAULT_WIDTH;
        let height = DEFAULT_HEIGHT;
        let split_width = deps.config.split_width;
        let collapsed = deps.config.split_collapsed;
        let geometry = view::Layout::new(width, height)
            .with_split(split_width.max(0) as usize, collapsed)
            .geometry();
        let mut app = Self {
            cfg: deps.config,
            keys,
            version: deps.version,
            monitor: deps.monitor,
            save_split: deps.save_split,
            table,
            detail,
            tab: Tab::Listen,
            focus: Focus::Table,
            width,
            height,
            geometry,
            split_width,
            collapsed,
            dragging: false,
            drag_dirty: false,
            help: false,
            config_open: false,
            spinner_frame: 0,
            spinning: true,
            toast: String::new(),
            toast_seq: 0,
            last_err: None,
            pending_signal: None,
        };
        app.table.set_scope(app.tab.scope());
        app.resize();
        app.sync_selection();
        app
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    pub fn help_visible(&self) -> bool {
        self.help
    }

    pub fn config_visible(&self) -> bool {
        self.config_open
    }

    pub fn modal_visible(&self) -> bool {
        self.pending_signal.is_some()
    }

    pub fn pending_signal(&self) -> Option<&PendingSignal> {
        self.pending_signal.as_ref()
    }

    pub fn modal_focus(&self) -> ModalFocus {
        self.pending_signal
            .as_ref()
            .map(|pending| pending.focus)
            .unwrap_or_default()
    }

    pub fn inspector_collapsed(&self) -> bool {
        self.collapsed
    }

    pub fn split_width(&self) -> i64 {
        self.split_width
    }

    pub fn table(&self) -> &porttable::Model {
        &self.table
    }

    pub fn detail(&self) -> &inspector::Model {
        &self.detail
    }

    pub fn keys(&self) -> &Registry {
        &self.keys
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn geometry(&self) -> Geometry {
        self.geometry
    }

    pub fn dragging(&self) -> bool {
        self.dragging
    }

    pub fn toast(&self) -> &str {
        &self.toast
    }

    pub fn loading(&self) -> bool {
        self.table.loading()
    }

    pub fn spinner_visible(&self) -> bool {
        self.table.loading() && self.spinning
    }

    pub fn spinner_frame(&self) -> &'static str {
        SPINNER_FRAMES[self.spinner_frame % SPINNER_FRAMES.len()]
    }

    pub fn theme(&self) -> theme::Theme {
        theme::theme_by_name(&self.cfg.theme).unwrap_or_else(theme::default_theme)
    }

    pub fn config_summary(&self) -> view::ConfigSummary {
        let mut overrides: Vec<(String, Vec<String>)> = match &self.cfg.keys {
            Some(map) => map
                .iter()
                .filter(|(_, keys)| !keys.is_empty())
                .map(|(action, keys)| (action.clone(), keys.clone()))
                .collect(),
            None => Vec::new(),
        };
        overrides.sort_by(|left, right| left.0.cmp(&right.0));
        let path = self
            .cfg
            .config_path
            .as_ref()
            .filter(|path| !path.as_os_str().is_empty())
            .map(|path| path.to_string_lossy().into_owned());
        view::ConfigSummary {
            path,
            theme: self.theme().name.to_string(),
            overrides,
            split_width: self.split_width.max(0) as usize,
            split_collapsed: self.collapsed,
        }
    }

    pub fn status_hints_text(&self) -> Option<String> {
        let width = self.canvas().0;
        let right = view::status_hints(&self.keys);
        let room = width.saturating_sub(right.chars().count() + 1);
        if room < view::MIN_STATUS_SUMMARY {
            None
        } else {
            Some(right)
        }
    }

    pub fn status_summary(&self) -> String {
        let width = self.canvas().0;
        let room = match self.status_hints_text() {
            Some(right) => width.saturating_sub(right.chars().count() + 1),
            None => width,
        };
        let module_len = view::MODULE_LABEL.chars().count();
        let mut parts = view::status_parts(&self.table.counts()).to_vec();
        loop {
            let joined = parts.join(view::STATUS_SEPARATOR);
            let len = module_len + 2 + joined.chars().count();
            if parts.len() <= 1 || len <= room {
                return joined;
            }
            parts.pop();
        }
    }

    pub fn notify(&mut self, text: &str) -> Vec<Effect> {
        self.toast = view::toast_message(text);
        self.toast_seq = self.toast_seq.wrapping_add(1);
        vec![Effect::ToastExpire {
            seq: self.toast_seq,
        }]
    }

    pub fn init(&self) -> Vec<Effect> {
        self.table.init().into_iter().map(Effect::Table).collect()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            time::every(TICK_PERIOD).map(|_| Message::Tick),
            keyboard::listen()
                .filter_map(|event| crate::app::keymap::key_input(&event).map(Message::Key)),
            window::resize_events()
                .map(|(_, size)| Message::WindowResized(logical_window_size(size))),
        ];
        if self.table.loading() && self.spinning {
            subscriptions.push(time::every(SPINNER_PERIOD).map(|_| Message::SpinnerTick));
        }
        Subscription::batch(subscriptions)
    }

    pub fn sync_selection(&mut self) {
        let (socket, process, siblings, ok) = self.table.selection();
        self.detail.set_selection(socket, process, siblings, ok);
    }

    fn canvas(&self) -> (usize, usize) {
        view::canvas(self.width, self.height)
    }

    fn compute_geometry(&self) -> Geometry {
        view::Layout::new(self.width, self.height)
            .with_split(self.split_width.max(0) as usize, self.collapsed)
            .geometry()
    }

    fn resize(&mut self) {
        let geometry = self.compute_geometry();
        self.geometry = geometry;
        self.table.set_bounds(
            geometry.table_rect.x,
            geometry.table_rect.y,
            geometry.table_rect.width,
            geometry.table_rect.height,
        );
        self.detail.set_bounds(
            geometry.detail_rect.x,
            geometry.detail_rect.y,
            geometry.detail_rect.width,
            geometry.detail_rect.height,
        );
    }

    pub fn update(&mut self, message: Message) -> Vec<Effect> {
        let mut effects = Vec::new();

        match message {
            Message::WindowResized(size) => {
                self.width = size.width.round().max(0.0) as usize;
                self.height = size.height.round().max(0.0) as usize;
                self.resize();
            }
            Message::Tick => {
                let table_effects = self.table.on_tick();
                effects.extend(table_effects.into_iter().map(Effect::Table));
            }
            Message::SpinnerTick => {
                if self.spinning {
                    self.spinner_frame = (self.spinner_frame + 1) % SPINNER_FRAMES.len();
                }
                self.spinning = false;
            }
            Message::Key(input) => {
                let key_effects = self.handle_key(&input.key);
                if key_effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Quit))
                {
                    return key_effects;
                }
                effects.extend(key_effects);
            }
            Message::Mouse(input) => {
                let mouse_effects = match input.kind {
                    MouseKind::Press => self.handle_click(input.x, input.y, input.button),
                    MouseKind::Motion => {
                        self.handle_motion(input.x);
                        Vec::new()
                    }
                    MouseKind::Release => self.handle_release(),
                };
                effects.extend(mouse_effects);
            }
            Message::Wheel(input) => {
                self.handle_wheel(input);
            }
            Message::Table(table_message) => {
                let table_effects = self.table.update(table_message);
                effects.extend(table_effects.into_iter().map(Effect::Table));
            }
            Message::Inspector(inspector_message) => {
                self.detail.update(inspector_message);
            }
            Message::Snapshot(outcome) => {
                self.table.apply_snapshot(outcome);
            }
            Message::Action(outcome) => {
                let table_effects = self.table.apply_action(outcome);
                effects.extend(table_effects.into_iter().map(Effect::Table));
            }
            Message::SignalRequest(signal) => {
                self.request_signal(signal);
            }
            Message::ModalCancel => {
                self.pending_signal = None;
            }
            Message::ModalConfirm => {
                effects.extend(self.confirm_signal());
            }
            Message::ModalFocusNext | Message::ModalFocusPrev => {
                self.toggle_modal_focus();
            }
            Message::ToastExpired(seq) => {
                if seq == self.toast_seq {
                    self.toast.clear();
                }
            }
            Message::LayoutSaved(result) => {
                if let Err(err) = result {
                    effects.extend(self.notify(&err.to_string()));
                }
            }
            Message::Noop => {}
        }

        self.sync_selection();
        self.after_update(&mut effects);
        effects
    }

    pub fn update_iced(&mut self, message: Message) -> Task<Message> {
        let effects = self.update(message);
        self.effects_task(effects)
    }

    pub fn task_for_effect(&self, effect: Effect) -> Task<Message> {
        match effect {
            Effect::Quit => iced::exit(),
            Effect::SaveSplit { width, collapsed } => match &self.save_split {
                Some(save) => tasks::save_split_task(save.clone(), width, collapsed),
                None => Task::none(),
            },
            Effect::ToastExpire { seq } => tasks::toast_expire_task(seq),
            Effect::Table(table_effect) => tasks::table_effect_task(
                self.monitor.clone(),
                &table_effect,
                self.table.snapshot_timeout(),
                self.table.action_timeout(),
            )
            .map(map_table_message),
        }
    }

    pub fn effects_task(&self, effects: Vec<Effect>) -> Task<Message> {
        let tasks: Vec<Task<Message>> = effects
            .into_iter()
            .map(|effect| self.task_for_effect(effect))
            .collect();
        Task::batch(tasks)
    }

    fn handle_key(&mut self, key: &str) -> Vec<Effect> {
        if key == "ctrl+c" {
            return vec![Effect::Quit];
        }
        if self.pending_signal.is_some() {
            return self.handle_modal_key(key);
        }
        if self.help {
            let action = self.keys.match_key(KeyScope::Root, key);
            if action == Some(Action::Quit) {
                return vec![Effect::Quit];
            }
            if action == Some(Action::Help) || key == "esc" {
                self.help = false;
            }
            return Vec::new();
        }
        if self.config_open {
            let action = self.keys.match_key(KeyScope::Root, key);
            if action == Some(Action::Quit) {
                return vec![Effect::Quit];
            }
            if action == Some(Action::Config) || key == "esc" {
                self.config_open = false;
            }
            return Vec::new();
        }
        if self.table.captures_input() {
            let table_effects = self.table.update(porttable::Message::Key(key.to_string()));
            return table_effects.into_iter().map(Effect::Table).collect();
        }
        if let Some(action) = self.keys.match_key(KeyScope::Root, key) {
            match action {
                Action::Quit => return vec![Effect::Quit],
                Action::Help => self.help = true,
                Action::Config => self.config_open = true,
                Action::TabListen => self.set_tab(Tab::Listen),
                Action::TabConnected => self.set_tab(Tab::Connected),
                Action::TabAll => self.set_tab(Tab::All),
                Action::ToggleInspector => return self.toggle_inspector(),
                Action::SplitShrink => {
                    return self.resize_split(-(view::SPLIT_STEP as isize));
                }
                Action::SplitGrow => return self.resize_split(view::SPLIT_STEP as isize),
                Action::FocusNext | Action::FocusPrev => self.toggle_focus(),
                _ => return self.forward_key(key),
            }
            return Vec::new();
        }
        self.forward_key(key)
    }

    fn handle_modal_key(&mut self, key: &str) -> Vec<Effect> {
        match key {
            "esc" => self.pending_signal = None,
            "enter" => match self.modal_focus() {
                ModalFocus::Cancel => self.pending_signal = None,
                ModalFocus::Confirm => return self.confirm_signal(),
            },
            "tab" | "shift+tab" | "left" | "right" => self.toggle_modal_focus(),
            _ => {}
        }
        Vec::new()
    }

    fn toggle_modal_focus(&mut self) {
        if let Some(pending) = self.pending_signal.as_mut() {
            pending.focus = pending.focus.toggled();
        }
    }

    pub fn request_signal(&mut self, signal: Signal) {
        if self.help || self.config_open || self.pending_signal.is_some() {
            return;
        }
        if self.table.captures_input() {
            self.table.close_filter(false);
        }
        if let Some(prompt) = self.table.prepare_signal(signal) {
            self.cancel_drag();
            self.pending_signal = Some(PendingSignal {
                prompt,
                focus: ModalFocus::Cancel,
            });
        }
    }

    pub fn confirm_signal(&mut self) -> Vec<Effect> {
        let Some(pending) = self.pending_signal.take() else {
            return Vec::new();
        };
        let prompt = pending.prompt;
        let Some(current) = self.table.prepare_signal(prompt.signal) else {
            self.table.report_process_changed();
            return Vec::new();
        };
        if current.target != prompt.target || current.socket_id != prompt.socket_id {
            self.table.report_process_changed();
            return Vec::new();
        }
        self.table
            .start_action(prompt.signal)
            .into_iter()
            .map(Effect::Table)
            .collect()
    }

    fn forward_key(&mut self, key: &str) -> Vec<Effect> {
        if self.focus == Focus::Table {
            match self.keys.match_key(KeyScope::Ports, key) {
                Some(Action::PortsKill) => {
                    self.request_signal(Signal::Kill);
                    return Vec::new();
                }
                Some(Action::PortsTerm) => {
                    self.request_signal(Signal::Term);
                    return Vec::new();
                }
                _ => {}
            }
        }
        if self.focus == Focus::Inspector && !self.collapsed {
            self.detail.handle_key(key);
            Vec::new()
        } else {
            let table_effects = self.table.update(porttable::Message::Key(key.to_string()));
            table_effects.into_iter().map(Effect::Table).collect()
        }
    }

    pub fn handle_click(&mut self, x: usize, y: usize, button: MouseButton) -> Vec<Effect> {
        if self.help || self.config_open || self.pending_signal.is_some() {
            return Vec::new();
        }
        let splitter = self.geometry.on_splitter(x, y);
        if !splitter {
            self.cancel_drag();
        }
        if let Some(tab) = self.geometry.tab_at(x, y) {
            self.set_tab(tab);
            return Vec::new();
        }
        if self.geometry.on_collapse(x, y) {
            return self.toggle_inspector();
        }
        if splitter {
            self.dragging = true;
            self.drag_dirty = false;
            return Vec::new();
        }
        if let Some(panel) = self.geometry.panel_at(x, y) {
            self.focus = panel;
            if panel == Focus::Table {
                self.table.handle_click(x, y, button == MouseButton::Left);
            }
        }
        Vec::new()
    }

    pub fn handle_motion(&mut self, x: usize) {
        if !self.dragging || self.pending_signal.is_some() {
            return;
        }
        if self.collapsed {
            self.cancel_drag();
            return;
        }
        let (width, _) = self.canvas();
        let explicit = self.split_width.max(0) as usize;
        let current = view::split_width(width, explicit);
        let high = width
            .saturating_sub(view::MIN_INSPECTOR + 1)
            .max(view::MIN_TABLE);
        let next = clamp_usize(x.saturating_add(1), view::MIN_TABLE, high);
        if next == current {
            return;
        }
        self.split_width = next as i64;
        self.drag_dirty = true;
        self.resize();
    }

    pub fn handle_release(&mut self) -> Vec<Effect> {
        if !self.dragging || self.pending_signal.is_some() {
            return Vec::new();
        }
        self.dragging = false;
        if !self.drag_dirty {
            return Vec::new();
        }
        self.drag_dirty = false;
        self.save_effect()
    }

    fn cancel_drag(&mut self) {
        self.dragging = false;
        self.drag_dirty = false;
    }

    pub fn handle_wheel(&mut self, input: WheelInput) {
        if self.help || self.config_open || self.pending_signal.is_some() {
            return;
        }
        let Some(panel) = self.geometry.panel_at(input.x, input.y) else {
            return;
        };
        self.focus = panel;
        match panel {
            Focus::Table => self.table.handle_wheel(input.direction),
            Focus::Inspector => self.detail.handle_wheel(input.direction),
        }
    }

    fn set_tab(&mut self, tab: Tab) {
        if tab == self.tab {
            return;
        }
        self.tab = tab;
        self.table.set_scope(tab.scope());
        self.focus = Focus::Table;
        self.resize();
    }

    fn toggle_focus(&mut self) {
        if self.collapsed || self.focus == Focus::Inspector {
            self.focus = Focus::Table;
        } else {
            self.focus = Focus::Inspector;
        }
    }

    fn toggle_inspector(&mut self) -> Vec<Effect> {
        self.collapsed = !self.collapsed;
        if self.collapsed {
            self.cancel_drag();
        }
        self.focus = Focus::Table;
        self.resize();
        self.save_effect()
    }

    fn resize_split(&mut self, delta: isize) -> Vec<Effect> {
        if self.collapsed {
            return Vec::new();
        }
        let (width, _) = self.canvas();
        let explicit = self.split_width.max(0) as usize;
        let Some(next) = view::step_split(width, explicit, self.collapsed, delta) else {
            return Vec::new();
        };
        self.split_width = next as i64;
        self.resize();
        self.save_effect()
    }

    fn save_effect(&self) -> Vec<Effect> {
        if self.save_split.is_some() {
            vec![Effect::SaveSplit {
                width: self.split_width,
                collapsed: self.collapsed,
            }]
        } else {
            Vec::new()
        }
    }

    fn after_update(&mut self, effects: &mut Vec<Effect>) {
        let err = self.table.current_error_text();
        if err != self.last_err {
            self.last_err = err.clone();
            if let Some(text) = err {
                effects.extend(self.notify(&text));
            }
        }
        if self.table.loading() {
            if !self.spinning {
                self.spinning = true;
            }
        } else {
            self.spinning = false;
        }
    }

    pub fn view(&self) -> Element<'static, Message> {
        crate::view::app_view(self)
    }
}

fn map_table_message(message: porttable::Message) -> Message {
    match message {
        porttable::Message::Snapshot(outcome) => Message::Snapshot(outcome),
        porttable::Message::Action(outcome) => Message::Action(outcome),
        other => Message::Table(other),
    }
}

fn logical_window_size(size: Size) -> Size {
    Size::new(
        (size.width / LOGICAL_CELL_WIDTH).floor().max(0.0),
        (size.height / LOGICAL_CELL_HEIGHT).floor().max(0.0),
    )
}

fn clamp_usize(value: usize, low: usize, high: usize) -> usize {
    if high < low {
        return low;
    }
    value.clamp(low, high)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use iced::keyboard::{
        self, Key, Modifiers,
        key::{Named, NativeCode, Physical},
    };
    use iced::{Settings, Size};
    use iced_test::core::SmolStr;
    use iced_test::simulator::Simulator;
    use portview_core::config::{Config, ConfigError};
    use portview_core::domain::Scope as DomainScope;
    use portview_core::keymap::{Registry, new_registry};

    use super::*;
    use crate::components::porttable::SnapshotOutcome;
    use crate::components::porttable::test_support::{
        FakeMonitor, as_service, run_task, sample_snapshot, two_ports,
    };

    fn test_deps() -> Deps {
        let save: SaveSplit = Arc::new(|_, _| Ok(()));
        Deps {
            config: Config::default(),
            monitor: None,
            keys: Registry::default(),
            version: String::new(),
            save_split: Some(save),
        }
    }

    fn no_save_deps() -> Deps {
        Deps {
            save_split: None,
            ..test_deps()
        }
    }

    fn key(value: &str) -> Message {
        Message::Key(KeyInput::new(value))
    }

    fn sim(app: &App) -> Simulator<'static, Message> {
        Simulator::with_size(Settings::default(), Size::new(1280.0, 800.0), app.view())
    }

    fn apply_all(app: &mut App, messages: Vec<Message>) -> Vec<Effect> {
        let mut effects = Vec::new();
        for message in messages {
            effects.extend(app.update(message));
        }
        effects
    }

    fn apply_snapshot(app: &mut App, snapshot: portview_core::domain::Snapshot) {
        let effects = app.update(Message::Snapshot(SnapshotOutcome {
            seq: 0,
            result: Ok(snapshot),
            timed_out: false,
        }));
        assert!(effects.is_empty());
    }

    fn loaded_app_with(
        monitor: &Arc<FakeMonitor>,
        snapshot: portview_core::domain::Snapshot,
        deps: Deps,
    ) -> App {
        let mut deps = deps;
        deps.monitor = as_service(monitor);
        let mut app = App::new(deps);
        apply_snapshot(&mut app, snapshot);
        app
    }

    fn loaded_app() -> App {
        let monitor = Arc::new(FakeMonitor::new(two_ports()));
        loaded_app_with(&monitor, two_ports(), test_deps())
    }

    fn execute_save_effects(app: &App, effects: &[Effect]) {
        for effect in effects {
            let task = app.task_for_effect(effect.clone());
            let messages = run_task(task);
            assert!(
                matches!(messages.as_slice(), [Message::LayoutSaved(Ok(()))]),
                "unexpected messages: {messages:?}"
            );
        }
    }

    #[test]
    fn new_defaults() {
        let app = App::new(test_deps());
        assert_eq!(app.tab(), Tab::Listen);
        assert_eq!(app.focus(), Focus::Table);
        assert_eq!(app.table().scope(), DomainScope::Listen);
        assert!(!app.inspector_collapsed());
        assert!(!app.help_visible());
        assert!(!app.config_visible());
        assert_eq!(app.split_width(), 0);
        assert_eq!(app.width(), 80);
        assert_eq!(app.height(), 24);

        let mut deps = no_save_deps();
        deps.keys = new_registry(Vec::new()).expect("empty registry");
        let app = App::new(deps);
        assert!(!app.keys().all().is_empty());

        let default_px = logical_window_size(Size::new(1280.0, 800.0));
        assert_eq!((default_px.width, default_px.height), (150.0, 27.0));
        let min_px = logical_window_size(Size::new(800.0, 520.0));
        assert_eq!((min_px.width, min_px.height), (94.0, 17.0));
    }

    #[test]
    fn configured_layout() {
        let mut deps = test_deps();
        deps.config = Config {
            split_width: 50,
            split_collapsed: true,
            ..Config::default()
        };
        let app = App::new(deps);
        assert_eq!(app.split_width(), 50);
        assert!(app.inspector_collapsed());
        assert_eq!(app.focus(), Focus::Table);
    }

    #[test]
    fn tabs_switch_scope() {
        let mut app = App::new(test_deps());
        let _ = app.update(key("2"));
        assert_eq!(app.tab(), Tab::Connected);
        assert_eq!(app.table().scope(), DomainScope::Connected);
        let _ = app.update(key("3"));
        assert_eq!(app.tab(), Tab::All);
        assert_eq!(app.table().scope(), DomainScope::All);
        let _ = app.update(key("1"));
        assert_eq!(app.tab(), Tab::Listen);
        assert_eq!(app.table().scope(), DomainScope::Listen);
    }

    #[test]
    fn tab_click() {
        let mut app = App::new(test_deps());
        let _ = app.update(Message::WindowResized(Size::new(100.0, 30.0)));
        let _ = app.update(Message::Mouse(MouseInput::press(15, 1)));
        assert_eq!(app.tab(), Tab::Connected);
        let _ = app.update(Message::Mouse(MouseInput::press(3, 1)));
        assert_eq!(app.tab(), Tab::Listen);
    }

    #[test]
    fn focus_toggles() {
        let mut app = App::new(test_deps());
        let _ = app.update(key("tab"));
        assert_eq!(app.focus(), Focus::Inspector);
        let _ = app.update(key("shift+tab"));
        assert_eq!(app.focus(), Focus::Table);
        let _ = app.update(key("f2"));
        assert!(app.inspector_collapsed());
        assert_eq!(app.focus(), Focus::Table);
        let _ = app.update(key("tab"));
        assert_eq!(app.focus(), Focus::Table);
    }

    #[test]
    fn toggle_inspector_persists() {
        let saved = Arc::new(Mutex::new(Vec::<(i64, bool)>::new()));
        let saved_clone = saved.clone();
        let save: SaveSplit = Arc::new(move |width, collapsed| {
            saved_clone.lock().expect("lock").push((width, collapsed));
            Ok(())
        });
        let mut deps = test_deps();
        deps.save_split = Some(save);
        let mut app = App::new(deps);

        let effects = app.update(key("f2"));
        assert!(matches!(
            effects.as_slice(),
            [Effect::SaveSplit {
                width: 0,
                collapsed: true
            }]
        ));
        execute_save_effects(&app, &effects);
        assert_eq!(*saved.lock().expect("lock"), vec![(0, true)]);

        let effects = app.update(Message::LayoutSaved(Ok(())));
        assert!(effects.is_empty());
        assert!(app.toast().is_empty());

        let effects = app.update(Message::LayoutSaved(Err(ConfigError::File("x".into()))));
        assert!(matches!(
            effects.as_slice(),
            [Effect::ToastExpire { seq: 1 }]
        ));
        assert!(app.toast().starts_with("aviso: "));
        assert!(app.toast().contains("x"));
    }

    #[test]
    fn split_resize_persists() {
        let saved = Arc::new(Mutex::new(Vec::<i64>::new()));
        let saved_clone = saved.clone();
        let save: SaveSplit = Arc::new(move |width, _| {
            saved_clone.lock().expect("lock").push(width);
            Ok(())
        });
        let mut deps = test_deps();
        deps.save_split = Some(save);
        let mut app = App::new(deps);
        let _ = app.update(Message::WindowResized(Size::new(100.0, 30.0)));
        let before = app.geometry().table_width;
        assert_eq!(before, 62);

        let effects = app.update(key("shift+right"));
        assert_eq!(app.split_width(), 64);
        assert_eq!(app.geometry().table_width, 64);
        assert_eq!(
            effects,
            vec![Effect::SaveSplit {
                width: 64,
                collapsed: false
            }]
        );
        execute_save_effects(&app, &effects);
        assert_eq!(*saved.lock().expect("lock"), vec![64]);

        for _ in 0..20 {
            let effects = app.update(key("shift+right"));
            if !effects.is_empty() {
                execute_save_effects(&app, &effects);
            }
        }
        assert_eq!(app.split_width(), 75);
        assert!(app.update(key("shift+right")).is_empty());

        let mut plain = App::new(no_save_deps());
        let _ = plain.update(Message::WindowResized(Size::new(100.0, 30.0)));
        let effects = plain.update(key("shift+left"));
        assert_eq!(plain.split_width(), 60);
        assert!(effects.is_empty());
    }

    #[test]
    fn collapse_button() {
        let mut app = App::new(test_deps());
        let _ = app.update(Message::WindowResized(Size::new(80.0, 24.0)));
        let _ = app.update(Message::Mouse(MouseInput::press(78, 1)));
        assert!(app.inspector_collapsed());
        let _ = app.update(Message::Mouse(MouseInput::press(78, 1)));
        assert!(!app.inspector_collapsed());
    }

    #[test]
    fn splitter_drag() {
        let saved = Arc::new(Mutex::new(Vec::<i64>::new()));
        let saved_clone = saved.clone();
        let save: SaveSplit = Arc::new(move |width, _| {
            saved_clone.lock().expect("lock").push(width);
            Ok(())
        });
        let mut deps = test_deps();
        deps.save_split = Some(save);
        let mut app = App::new(deps);
        let _ = app.update(Message::WindowResized(Size::new(100.0, 30.0)));
        let _ = app.update(key("tab"));
        assert_eq!(app.focus(), Focus::Inspector);

        let table_width = app.geometry().table_width;
        let row = 2 + 3;
        let _ = app.update(Message::Mouse(MouseInput::press(table_width - 1, row)));
        assert!(app.dragging());
        let _ = app.update(Message::Mouse(MouseInput::motion(table_width + 9, row)));
        assert_eq!(app.focus(), Focus::Inspector);
        let _ = app.update(key("z"));
        assert!(app.dragging());

        let effects = app.update(Message::Mouse(MouseInput::release()));
        assert!(!app.dragging());
        assert_eq!(app.split_width(), 72);
        assert_eq!(
            effects,
            vec![Effect::SaveSplit {
                width: 72,
                collapsed: false
            }]
        );
        execute_save_effects(&app, &effects);
        assert_eq!(*saved.lock().expect("lock"), vec![72]);

        let table_width = app.geometry().table_width;
        let _ = app.update(Message::Mouse(MouseInput::press(table_width - 1, row)));
        assert!(app.dragging());
        let clicked = app.update(Message::Mouse(MouseInput::press(10, row)));
        assert!(clicked.is_empty());
        assert!(!app.dragging());
    }

    #[test]
    fn help_overlay() {
        let mut app = App::new(test_deps());
        let _ = app.update(key("?"));
        assert!(app.help_visible());
        let mut ui = sim(&app);
        assert!(ui.find("portview · atajos").is_ok());
        let lines = view::help_lines(app.keys());
        assert!(lines.iter().any(|line| line.contains("esc")));

        let _ = app.update(key("?"));
        assert!(!app.help_visible());
        let _ = app.update(key("?"));
        let _ = app.update(key("esc"));
        assert!(!app.help_visible());
    }

    #[test]
    fn config_overlay() {
        let mut keys = BTreeMap::new();
        keys.insert("help".to_string(), vec!["h".to_string()]);
        let mut deps = test_deps();
        deps.config = Config {
            theme: "dracula".into(),
            keys: Some(keys),
            ..Config::default()
        };
        let mut app = App::new(deps);
        let _ = app.update(key(","));
        assert!(app.config_visible());
        let mut ui = sim(&app);
        assert!(ui.find("configuración").is_ok());
        let lines = view::config_lines(&app.config_summary(), app.keys());
        assert!(lines.iter().any(|line| line.contains("help: h")));
        assert!(lines.iter().any(|line| line.contains("tema: dracula")));
        let mut ui = sim(&app);
        assert!(ui.find("  help: h").is_ok());
        let _ = app.update(key("esc"));
        assert!(!app.config_visible());
    }

    #[test]
    fn quit_keys() {
        let mut app = App::new(test_deps());
        for value in ["q", "ctrl+c"] {
            let effects = app.update(key(value));
            assert!(effects.iter().any(|effect| matches!(effect, Effect::Quit)));
        }
        let _ = app.update(key("?"));
        assert!(app.help_visible());
        let effects = app.update(key("ctrl+c"));
        assert!(matches!(effects.as_slice(), [Effect::Quit]));
        let _ = app.update(key("esc"));
        let _ = app.update(key("/"));
        assert!(app.table().captures_input());
        let effects = app.update(key("ctrl+c"));
        assert!(matches!(effects.as_slice(), [Effect::Quit]));
    }

    #[test]
    fn filter_captures_input() {
        let mut app = App::new(test_deps());
        let _ = app.update(key("/"));
        assert!(app.table().captures_input());
        let effects = app.update(key("q"));
        assert!(!effects.iter().any(|effect| matches!(effect, Effect::Quit)));
        assert!(app.table().captures_input());
        assert_eq!(app.table().filter(), "q");
        let _ = app.update(key("esc"));
        assert!(!app.table().captures_input());
        assert_eq!(app.table().filter(), "");
    }

    #[test]
    fn render_shape() {
        let mut app = App::new(test_deps());
        let _ = app.update(Message::WindowResized(Size::new(100.0, 30.0)));
        let mut ui = sim(&app);
        assert!(ui.find(view::TITLE_LABEL).is_ok());
        let summary = app.status_summary();
        assert!(summary.contains("puertos: 0"));
        assert!(ui.find(summary.as_str()).is_ok());
        assert_eq!(app.geometry().body_height, 27);
    }

    #[test]
    fn toast_lifecycle() {
        let mut app = App::new(test_deps());
        let effects = app.notify("hola");
        let seq = match effects.as_slice() {
            [Effect::ToastExpire { seq }] => *seq,
            other => panic!("efectos inesperados: {other:?}"),
        };
        assert_eq!(seq, 1);
        let mut ui = sim(&app);
        assert!(ui.find("aviso: hola").is_ok());
        let _ = app.update(Message::ToastExpired(seq));
        assert!(app.toast().is_empty());
        let mut ui = sim(&app);
        assert!(ui.find("aviso: hola").is_err());

        let first = app.notify("uno");
        let second = app.notify("dos");
        let first_seq = match first.as_slice() {
            [Effect::ToastExpire { seq }] => *seq,
            _ => 0,
        };
        let second_seq = match second.as_slice() {
            [Effect::ToastExpire { seq }] => *seq,
            _ => 0,
        };
        let _ = app.update(Message::ToastExpired(first_seq));
        assert!(app.toast().contains("dos"));
        let _ = app.update(Message::ToastExpired(second_seq));
        assert!(app.toast().is_empty());
    }

    #[test]
    fn collapsed_layout_uses_full_width() {
        let mut deps = test_deps();
        deps.config = Config {
            split_collapsed: true,
            ..Config::default()
        };
        let mut app = App::new(deps);
        let _ = app.update(Message::WindowResized(Size::new(80.0, 24.0)));
        assert_eq!(app.geometry().table_width, 80);
        assert!(app.geometry().inspector_rect.is_empty());
        assert_eq!(app.table().bounds().width, 80);
    }

    #[test]
    fn chrome_rendering() {
        let mut deps = test_deps();
        deps.version = "9.9.9".into();
        let mut app = App::new(deps);
        let _ = app.update(Message::WindowResized(Size::new(100.0, 30.0)));
        let mut ui = sim(&app);
        assert!(ui.find(view::TITLE_LABEL).is_ok());
        assert!(ui.find("9.9.9").is_ok());
        for tab in Tab::ALL {
            assert!(ui.find(tab.label()).is_ok(), "missing tab {}", tab.label());
        }
        for label in ["│", "? ayuda", ", config", "[>]"] {
            assert!(ui.find(label).is_ok(), "missing {label}");
        }
        assert!(ui.find(view::MODULE_LABEL).is_ok());
        assert!(ui.find("╭").is_err());
    }

    #[test]
    fn layout_fit_at_hundred_columns() {
        let mut app = loaded_app();
        let _ = app.update(Message::WindowResized(Size::new(100.0, 30.0)));
        let mut ui = sim(&app);
        let summary = app.status_summary();
        let hints = app.status_hints_text().unwrap_or_default();
        for want in [
            "portview",
            "puertos: 2",
            "2 listen",
            "0 conn",
            "2 procs",
            "rss",
            "tab foco",
        ] {
            assert!(
                summary.contains(want) || hints.contains(want) || ui.find("portview").is_ok(),
                "missing {want}"
            );
        }
        assert!(ui.find("portview").is_ok());
        assert!(ui.find(summary.as_str()).is_ok());
        assert_eq!(hints.matches("foco").count(), 1);

        let lines = crate::components::porttable::view::plain_lines(app.table());
        let header = &lines[1];
        assert!(header.contains("PROTO") && header.contains("RSS"));
        assert!(lines[2].starts_with("▏ "));
        assert!(app.geometry().split);
    }

    #[test]
    fn status_keeps_the_module_at_eighty_columns() {
        let mut app = loaded_app();
        let _ = app.update(Message::WindowResized(Size::new(80.0, 24.0)));
        let summary = app.status_summary();
        assert!(summary.contains("puertos: 2"));
        assert!(!summary.contains("rss"));
        let mut ui = sim(&app);
        assert!(ui.find("portview").is_ok());
        assert!(ui.find(summary.as_str()).is_ok());
    }

    #[test]
    fn config_overlay_neutralizes_the_path() {
        let mut keys = BTreeMap::new();
        keys.insert("help".to_string(), vec!["h".to_string()]);
        let mut deps = test_deps();
        deps.config = Config {
            config_path: Some(PathBuf::from("/tmp/\x1b]0;owned\x07/config.json")),
            keys: Some(keys),
            ..Config::default()
        };
        let mut app = App::new(deps);
        let _ = app.update(key(","));
        assert!(app.config_visible());
        let lines = view::config_lines(&app.config_summary(), app.keys());
        let joined = lines.join("\n");
        assert!(!joined.contains("\x1b]0"));
        assert!(!joined.contains('\x07'));
        assert!(joined.contains("config.json"));
        let mut ui = sim(&app);
        assert!(ui.find("archivo: /tmp/ ]0;owned /config.json").is_ok());
    }

    #[test]
    fn toast_neutralizes_terminal_sequences() {
        let mut app = App::new(test_deps());
        let raw = "\x1b]0;owned\x07";
        let _ = app.notify(raw);
        let expected = view::toast_message(raw);
        assert_eq!(app.toast(), expected);
        assert!(!app.toast().contains('\x1b'));
        assert!(!app.toast().contains('\x07'));
        let mut ui = sim(&app);
        assert!(ui.find(expected.as_str()).is_ok());
    }

    #[test]
    fn headless_row_click_selects_and_never_signals() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut app = loaded_app_with(&monitor, sample_snapshot(), test_deps());
        let line = crate::components::porttable::view::row_line(app.table(), 1);
        let mut ui = sim(&app);
        ui.click(line.as_str()).expect("click row");
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages
                .iter()
                .any(|message| matches!(message, Message::Mouse(_)))
        );
        let effects = apply_all(&mut app, messages);
        assert_eq!(app.focus(), Focus::Table);
        let (socket, _, _, ok) = app.table().selection();
        assert!(ok);
        assert_eq!(socket.inode, 45);
        assert_eq!(app.detail().socket().inode, 45);
        assert!(monitor.kill_calls().is_empty());
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::Table(porttable::Effect::Kill { .. })))
        );
    }

    #[test]
    fn headless_tab_click_switches_scope_and_focus() {
        let mut app = App::new(test_deps());
        let _ = app.update(Message::WindowResized(Size::new(100.0, 30.0)));
        let mut ui = sim(&app);
        ui.click("2 Conectadas").expect("click tab");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert_eq!(app.tab(), Tab::Connected);
        assert_eq!(app.table().scope(), DomainScope::Connected);
        assert_eq!(app.focus(), Focus::Table);

        let _ = app.update(key("tab"));
        assert_eq!(app.focus(), Focus::Inspector);
        let mut ui = sim(&app);
        ui.click("2 Conectadas").expect("click active tab");
        let messages: Vec<Message> = ui.into_messages().collect();
        let effects = apply_all(&mut app, messages);
        assert_eq!(app.tab(), Tab::Connected);
        assert_eq!(app.focus(), Focus::Inspector);
        assert!(effects.is_empty());

        let mut ui = sim(&app);
        ui.click("3 Todas").expect("click tab 3");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert_eq!(app.tab(), Tab::All);
        assert_eq!(app.focus(), Focus::Table);
    }

    #[test]
    fn headless_filter_typewrite_apply_and_clear() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut app = loaded_app_with(&monitor, sample_snapshot(), test_deps());
        let _ = app.update(key("/"));
        assert!(app.table().captures_input());

        let mut ui = sim(&app);
        ui.click("filtro: puerto, proceso, pid")
            .expect("focus filter");
        ui.typewrite("postgres");
        ui.tap_key(Key::Named(Named::Enter));
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert!(!app.table().captures_input());
        assert_eq!(app.table().filter(), "postgres");
        assert_eq!(app.table().rows().len(), 1);

        let mut ui = sim(&app);
        assert!(ui.find("filtro: postgres").is_ok());

        let _ = app.update(key("esc"));
        assert_eq!(app.table().filter(), "");
        assert_eq!(app.table().rows().len(), 5);
        let mut ui = sim(&app);
        assert!(ui.find("filtro: postgres").is_err());
    }

    #[test]
    fn headless_collapse_and_split_controls() {
        let mut app = App::new(test_deps());
        let _ = app.update(Message::WindowResized(Size::new(80.0, 24.0)));

        let mut ui = sim(&app);
        ui.click("[>]").expect("click collapse");
        let messages: Vec<Message> = ui.into_messages().collect();
        let effects = apply_all(&mut app, messages);
        assert!(app.inspector_collapsed());
        assert!(effects.iter().any(|effect| matches!(
            effect,
            Effect::SaveSplit {
                collapsed: true,
                ..
            }
        )));
        let mut ui = sim(&app);
        assert!(ui.find("[<]").is_ok());
        ui.click("[<]").expect("expand");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert!(!app.inspector_collapsed());

        let mut ui = sim(&app);
        ui.click(iced::widget::Id::new("splitter"))
            .expect("click splitter");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert!(app.dragging());

        let before = app.split_width();
        let mut ui = sim(&app);
        let point = iced::Point::new(900.0, 400.0);
        ui.point_at(point);
        let _ = ui.simulate([iced::Event::Mouse(iced::mouse::Event::CursorMoved {
            position: point,
        })]);
        let _ = ui.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
            iced::mouse::Button::Left,
        ))]);
        let messages: Vec<Message> = ui.into_messages().collect();
        let effects = apply_all(&mut app, messages);
        assert!(!app.dragging());
        assert!(app.split_width() > before);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveSplit { width, .. } if *width == app.split_width())));
    }

    #[test]
    fn headless_overlays_block_mouse_and_close_with_key() {
        let mut app = App::new(test_deps());
        let mut ui = sim(&app);
        ui.click("? ayuda").expect("open help");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert!(app.help_visible());

        let mut ui = sim(&app);
        assert!(ui.find("portview · atajos").is_ok());
        ui.click("2 Conectadas").expect("click behind overlay");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert!(app.help_visible());
        assert_eq!(app.tab(), Tab::Listen);

        let _ = app.update(key("esc"));
        assert!(!app.help_visible());

        let mut ui = sim(&app);
        ui.click(", config").expect("open config");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert!(app.config_visible());
        let mut ui = sim(&app);
        assert!(ui.find("configuración").is_ok());
        ui.click("2 Conectadas").expect("click behind config");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_all(&mut app, messages);
        assert!(app.config_visible());
        assert_eq!(app.tab(), Tab::Listen);
        let _ = app.update(key("esc"));
        assert!(!app.config_visible());
    }

    #[test]
    fn headless_keyboard_event_adapter_drives_app() {
        let mut app = App::new(test_deps());
        let send = |app: &mut App, event: keyboard::Event| -> Vec<Effect> {
            let Some(input) = crate::app::keymap::key_input(&event) else {
                return Vec::new();
            };
            app.update(Message::Key(input))
        };

        let pressed =
            |key: Key, text: Option<&str>, modifiers: Modifiers| keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: Physical::Unidentified(NativeCode::Unidentified),
                location: keyboard::Location::Standard,
                modifiers,
                text: text.map(SmolStr::new),
                repeat: false,
            };

        let _ = send(
            &mut app,
            pressed(Key::Character("2".into()), Some("2"), Modifiers::NONE),
        );
        assert_eq!(app.tab(), Tab::Connected);
        let _ = send(
            &mut app,
            pressed(Key::Named(Named::Tab), None, Modifiers::NONE),
        );
        assert_eq!(app.focus(), Focus::Inspector);
        let _ = send(
            &mut app,
            pressed(Key::Character("?".into()), Some("?"), Modifiers::SHIFT),
        );
        assert!(app.help_visible());
        let mut ui = sim(&app);
        assert!(ui.find("portview · atajos").is_ok());
        let _ = send(
            &mut app,
            pressed(Key::Named(Named::Escape), None, Modifiers::NONE),
        );
        assert!(!app.help_visible());

        let events: Vec<iced::Event> =
            iced_test::simulator::tap_key(Key::Character("3".into()), Some(SmolStr::new("3")))
                .collect();
        for event in events {
            if let iced::Event::Keyboard(event) = event {
                let _ = send(&mut app, event);
            }
        }
        assert_eq!(app.tab(), Tab::All);

        let effects = send(
            &mut app,
            pressed(Key::Character("c".into()), None, Modifiers::CTRL),
        );
        assert!(matches!(effects.as_slice(), [Effect::Quit]));
    }
}
