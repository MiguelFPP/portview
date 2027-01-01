//! Actualización pura de la tabla: teclas, filtro, señales y polling.

use iced::{Subscription, time};
use portview_core::domain::{ProcessRef, Signal, Snapshot};
use portview_core::keymap::{Action, Scope as KeyScope};
use portview_core::ports::MonitorError;
use portview_core::textsafe::sanitize;

use super::model::{
    Model, NOTICE_NO_PROCESS, NOTICE_PROTECTED, NOTICE_UNVERIFIED, Row, SignalPrompt, WHEEL_STEP,
    notice_of,
};
use crate::components::WheelDirection;

/// Resultado de una lectura del monitor.
#[derive(Debug, Clone)]
pub struct SnapshotOutcome {
    pub seq: u64,
    pub result: Result<Snapshot, MonitorError>,
    pub timed_out: bool,
}

/// Resultado de una señal enviada.
#[derive(Debug, Clone)]
pub struct ActionOutcome {
    pub seq: u64,
    pub pid: i32,
    pub name: String,
    pub signal: Signal,
    pub result: Result<(), MonitorError>,
    pub timed_out: bool,
}

/// Efecto externo pedido por la tabla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    LoadSnapshot {
        seq: u64,
    },
    Kill {
        seq: u64,
        target: ProcessRef,
        name: String,
        signal: Signal,
    },
}

/// Mensaje de la tabla.
#[derive(Debug, Clone)]
pub enum Message {
    Snapshot(SnapshotOutcome),
    Action(ActionOutcome),
    Tick,
    Key(String),
    FilterText(String),
    Click { x: usize, y: usize, left: bool },
    Wheel(WheelDirection),
}

impl Model {
    /// Carga inicial: pide un snapshot con la secuencia vigente.
    pub fn init(&self) -> Vec<Effect> {
        vec![Effect::LoadSnapshot {
            seq: self.snapshot_seq,
        }]
    }

    /// Ticker de polling siempre activo; el runtime lo rearma solo.
    pub fn subscription(&self) -> Subscription<Message> {
        time::every(self.interval).map(|_| Message::Tick)
    }

    /// Aplica un mensaje y devuelve los efectos externos.
    pub fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Snapshot(outcome) => {
                self.apply_snapshot(outcome);
                Vec::new()
            }
            Message::Action(outcome) => self.apply_action(outcome),
            Message::Tick => self.on_tick(),
            Message::Key(key) => self.handle_key(&key),
            Message::FilterText(text) => {
                if self.editing {
                    self.input.set(&text);
                    let value = self.input.text().to_string();
                    self.set_filter(&value);
                }
                Vec::new()
            }
            Message::Click { x, y, left } => {
                self.handle_click(x, y, left);
                Vec::new()
            }
            Message::Wheel(direction) => {
                self.handle_wheel(direction);
                Vec::new()
            }
        }
    }

    pub fn on_tick(&mut self) -> Vec<Effect> {
        if self.loading {
            Vec::new()
        } else {
            self.start_load()
        }
    }

    pub fn start_load(&mut self) -> Vec<Effect> {
        self.snapshot_seq = self.snapshot_seq.wrapping_add(1);
        self.loading = true;
        self.err = None;
        self.err_timed_out = false;
        vec![Effect::LoadSnapshot {
            seq: self.snapshot_seq,
        }]
    }

    pub fn apply_snapshot(&mut self, outcome: SnapshotOutcome) {
        if outcome.seq != self.snapshot_seq {
            return;
        }
        self.loading = false;
        match outcome.result {
            Err(err) => {
                self.err = Some(err);
                self.err_timed_out = outcome.timed_out;
            }
            Ok(snapshot) => {
                let id = self.selected_id();
                let offset = self.offset;
                self.err = None;
                self.err_timed_out = false;
                self.loaded = true;
                self.sockets = snapshot.sockets.clone();
                let (processes, by_pid) = super::model::index_snapshot(&snapshot);
                self.processes = processes;
                self.by_pid = by_pid;
                self.counts = snapshot.counts();
                self.rebuild_rows();
                if let Some(id) = id {
                    self.focus_by_id(&id);
                }
                // Mantiene la posición de scroll entre refrescos salvo que haya cambiado.
                let rows = self.rows.len();
                let last = rows.saturating_sub(1);
                if self.cursor > last {
                    self.cursor = last;
                }
                let max_offset = rows.saturating_sub(self.body_height());
                self.offset = offset.min(max_offset);
                self.mark_rows();
                self.sync_selection();
            }
        }
    }

    pub fn apply_action(&mut self, outcome: ActionOutcome) -> Vec<Effect> {
        if outcome.seq != self.action_seq {
            return Vec::new();
        }
        self.writing = false;
        match outcome.result {
            Err(err) => {
                self.action_err = Some(err);
                self.action_err_timed_out = outcome.timed_out;
                Vec::new()
            }
            Ok(()) => {
                self.action_err = None;
                self.action_err_timed_out = false;
                self.notice = notice_of(outcome.pid, &outcome.name, outcome.signal);
                self.start_load()
            }
        }
    }

    pub fn handle_key(&mut self, key: &str) -> Vec<Effect> {
        if self.editing {
            self.handle_filter_key(key);
            return Vec::new();
        }
        let Some(action) = self.keys.match_key(KeyScope::Ports, key) else {
            return Vec::new();
        };
        match action {
            Action::PortsUp => self.move_cursor(-1),
            Action::PortsDown => self.move_cursor(1),
            Action::PortsPageUp => {
                let delta = -(self.body_height() as isize);
                self.move_cursor(delta);
            }
            Action::PortsPageDown => {
                let delta = self.body_height() as isize;
                self.move_cursor(delta);
            }
            Action::PortsHome => {
                let delta = -(self.rows.len() as isize);
                self.move_cursor(delta);
            }
            Action::PortsEnd => {
                let delta = self.rows.len() as isize;
                self.move_cursor(delta);
            }
            Action::PortsSort => self.cycle_sort(),
            Action::PortsFilter => self.start_filter(),
            Action::PortsClearFilter => self.clear_filter(),
            Action::PortsKill => return self.start_action(Signal::Kill),
            Action::PortsTerm => return self.start_action(Signal::Term),
            Action::PortsRefresh => return self.start_load(),
            _ => {}
        }
        Vec::new()
    }

    fn handle_filter_key(&mut self, key: &str) {
        match key {
            "enter" => {
                self.close_filter(false);
                return;
            }
            "esc" => {
                self.close_filter(true);
                return;
            }
            "ctrl+c" => return,
            "backspace" => {
                if self.input.backspace() {
                    let text = self.input.text().to_string();
                    self.set_filter(&text);
                }
                return;
            }
            "delete" => {
                if self.input.delete() {
                    let text = self.input.text().to_string();
                    self.set_filter(&text);
                }
                return;
            }
            "left" => {
                self.input.left();
                return;
            }
            "right" => {
                self.input.right();
                return;
            }
            "home" => {
                self.input.home();
                return;
            }
            "end" => {
                self.input.end();
                return;
            }
            "space" => {
                if self.input.insert(' ') {
                    let text = self.input.text().to_string();
                    self.set_filter(&text);
                }
                return;
            }
            _ => {}
        }

        let mut chars = key.chars();
        let Some(ch) = chars.next() else {
            return;
        };
        if chars.next().is_some() || ch.is_control() {
            return;
        }
        if self.input.insert(ch) {
            let text = self.input.text().to_string();
            self.set_filter(&text);
        }
    }

    pub fn close_filter(&mut self, clear: bool) {
        self.editing = false;
        if clear {
            self.set_filter("");
        }
        self.sync();
    }

    pub fn set_filter(&mut self, filter: &str) {
        if self.filter == filter {
            return;
        }
        let id = self.selected_id();
        self.filter = filter.to_string();
        self.needle = filter.to_lowercase();
        if self.input.text() != filter {
            self.input.set(filter);
        }
        self.rebuild_rows();
        if let Some(id) = id {
            self.focus_by_id(&id);
        }
        self.sync();
    }

    pub fn start_filter(&mut self) {
        self.editing = true;
        let current = self.filter.clone();
        self.input.set(&current);
        self.sync();
    }

    pub fn clear_filter(&mut self) {
        if self.filter.is_empty() {
            return;
        }
        self.set_filter("");
    }

    pub fn cycle_sort(&mut self) {
        let id = self.selected_id();
        self.order = self.order.next();
        self.rebuild_rows();
        if let Some(id) = id {
            self.focus_by_id(&id);
        }
        self.sync();
    }

    pub fn move_cursor(&mut self, delta: isize) {
        if self.rows.is_empty() {
            return;
        }
        let target = self
            .cursor
            .saturating_add_signed(delta)
            .min(self.rows.len() - 1);
        self.cursor = target;
        self.scroll_to_cursor();
        self.mark_rows();
        self.sync_selection();
    }

    fn signal_row(&mut self) -> Option<Row> {
        if self.writing || !self.has_selection {
            return None;
        }
        let item = self.rows.get(self.cursor).cloned()?;
        if !item.attributed() {
            self.notice = NOTICE_NO_PROCESS.to_string();
            return None;
        }
        let pid = item.socket.pid;
        let self_pid = std::process::id() as i32;
        if pid <= 1 || pid == self_pid {
            self.notice = NOTICE_PROTECTED.to_string();
            return None;
        }
        if !item.killable() {
            self.notice = NOTICE_UNVERIFIED.to_string();
            return None;
        }
        Some(item)
    }

    pub fn prepare_signal(&mut self, signal: Signal) -> Option<SignalPrompt> {
        let item = self.signal_row()?;
        let socket_text = sanitize(&format!(
            "{} · {} · {}",
            item.socket.protocol, item.socket.local, item.socket.state
        ));
        Some(SignalPrompt {
            socket_id: item.socket.id(),
            target: item.process.process_ref(),
            pid: item.socket.pid,
            name: item.name(),
            signal,
            socket_text,
        })
    }

    pub fn start_action(&mut self, signal: Signal) -> Vec<Effect> {
        let Some(item) = self.signal_row() else {
            return Vec::new();
        };
        let target = item.process.process_ref();
        let name = item.name();
        self.action_seq = self.action_seq.wrapping_add(1);
        self.writing = true;
        self.notice.clear();
        self.action_err = None;
        self.action_err_timed_out = false;
        vec![Effect::Kill {
            seq: self.action_seq,
            target,
            name,
            signal,
        }]
    }

    pub fn handle_click(&mut self, x: usize, y: usize, left: bool) {
        if !left {
            return;
        }
        let Some(row) = self.row_at(x, y) else {
            return;
        };
        self.cursor = row;
        self.scroll_to_cursor();
        self.mark_rows();
        self.sync_selection();
    }

    pub fn handle_wheel(&mut self, direction: WheelDirection) {
        let max_offset = self.rows.len().saturating_sub(self.body_height());
        let next = match direction {
            WheelDirection::Up => self.offset.saturating_sub(WHEEL_STEP),
            WheelDirection::Down => self.offset.saturating_add(WHEEL_STEP),
        };
        self.offset = next.min(max_offset);
        self.mark_rows();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime};

    use portview_core::domain::{
        Endpoint, Error, Process, Protocol, Signal, Snapshot, SocketState,
    };
    use portview_core::keymap::{Action, Registry};
    use portview_core::ports::MonitorError;

    use super::super::model::{
        Deps, Model, NOTICE_NO_PROCESS, NOTICE_PROTECTED, NOTICE_UNVERIFIED, describe_error,
    };
    use super::super::test_support::{
        FakeMonitor, MIB, as_service, execute_effects, feed, feed_key, feed_snapshot,
        sample_snapshot,
    };
    use super::super::view;
    use super::*;

    fn plain(model: &Model) -> String {
        view::plain_lines(model).join("\n")
    }

    fn fresh_model(monitor: Option<Arc<FakeMonitor>>) -> Model {
        let monitor = monitor.and_then(|monitor| as_service(&monitor));
        let mut model = Model::new(Deps {
            monitor,
            keys: Registry::default(),
            interval: Duration::from_nanos(1),
        });
        model.set_bounds(0, 0, 100, 24);
        model
    }

    fn loaded(monitor: &Arc<FakeMonitor>) -> Model {
        let mut model = fresh_model(Some(monitor.clone()));
        feed_snapshot(&mut model, 0, Ok(sample_snapshot()));
        model
    }

    fn empty_snapshot() -> Snapshot {
        Snapshot {
            taken_at: SystemTime::UNIX_EPOCH,
            sockets: Vec::new(),
            processes: Vec::new(),
            truncated: false,
        }
    }

    fn apply_messages(model: &mut Model, messages: Vec<Message>) {
        for message in messages {
            feed(model, message);
        }
    }

    #[test]
    fn init_schedules_a_load_and_a_tick() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = fresh_model(Some(monitor.clone()));
        let effects = model.init();
        assert_eq!(effects, vec![Effect::LoadSnapshot { seq: 0 }]);
        assert!(
            !iced_test::runtime::futures::subscription::into_recipes(model.subscription())
                .is_empty()
        );

        let messages = execute_effects(&model, effects);
        let loads = messages
            .iter()
            .filter(|message| matches!(message, Message::Snapshot(_)))
            .count();
        let actions = messages
            .iter()
            .filter(|message| matches!(message, Message::Action(_)))
            .count();
        assert_eq!(loads, 1);
        assert_eq!(actions, 0);
        apply_messages(&mut model, messages);

        assert_eq!(monitor.snapshot_calls(), 1);
        assert_eq!(model.rows().len(), 6);
        assert!(!model.loading());
    }

    #[test]
    fn init_without_monitor_reports_unavailable() {
        let mut model = Model::new(Deps {
            monitor: None,
            keys: Registry::default(),
            interval: Duration::from_nanos(1),
        });
        model.set_bounds(0, 0, 100, 24);
        let effects = model.init();
        let messages = execute_effects(&model, effects);
        assert_eq!(messages.len(), 1);
        match &messages[0] {
            Message::Snapshot(outcome) => {
                assert!(matches!(
                    outcome.result,
                    Err(MonitorError::Domain(Error::Unavailable))
                ));
            }
            other => panic!("mensaje inesperado: {other:?}"),
        }
        apply_messages(&mut model, messages);
        assert!(matches!(
            model.err(),
            Some(MonitorError::Domain(Error::Unavailable))
        ));
        assert!(plain(&model).contains("monitor no disponible"));
    }

    #[test]
    fn tick_reloads_and_rearms() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        monitor.reset();

        let effects = model.update(Message::Tick);
        assert_eq!(effects, vec![Effect::LoadSnapshot { seq: 1 }]);
        let messages = execute_effects(&model, effects);
        assert_eq!(messages.len(), 1);
        apply_messages(&mut model, messages);
        assert_eq!(monitor.snapshot_calls(), 1);
        assert_eq!(model.rows().len(), 6);
        assert!(!model.loading());

        assert!(
            !iced_test::runtime::futures::subscription::into_recipes(model.subscription())
                .is_empty()
        );
        let effects = model.update(Message::Tick);
        assert_eq!(effects, vec![Effect::LoadSnapshot { seq: 2 }]);
    }

    #[test]
    fn tick_skips_while_a_load_is_in_flight() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        monitor.reset();
        let effects = model.update(Message::Key("r".into()));
        assert_eq!(effects, vec![Effect::LoadSnapshot { seq: 1 }]);
        assert!(model.loading);

        let tick_effects = model.update(Message::Tick);
        assert!(tick_effects.is_empty());
        assert_eq!(monitor.snapshot_calls(), 0);
    }

    #[test]
    fn stale_snapshot_is_dropped() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        let _ = model.update(Message::Key("r".into()));
        feed(
            &mut model,
            Message::Snapshot(SnapshotOutcome {
                seq: 0,
                result: Ok(empty_snapshot()),
                timed_out: false,
            }),
        );
        assert_eq!(model.rows().len(), 6);
        assert!(model.err().is_none());
        assert!(model.loading);
    }

    #[test]
    fn refresh_retries_after_a_failure() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        monitor.set_snapshot_err(Some(MonitorError::Domain(Error::PermissionDenied)));
        let mut model = fresh_model(Some(monitor.clone()));
        feed_key(&mut model, "r");
        assert!(model.err().is_some());
        assert!(!model.loaded);
        assert!(plain(&model).contains("error: permiso denegado"));

        monitor.set_snapshot_err(None);
        feed_key(&mut model, "r");
        assert!(model.err().is_none());
        assert_eq!(model.rows().len(), 6);
    }

    #[test]
    fn kill_key_signals_and_notifies() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        monitor.reset();

        let effects = model.update(Message::Key("x".into()));
        assert!(!effects.is_empty());
        assert!(model.writing());
        assert!(model.notice().is_empty());
        assert!(plain(&model).contains("enviando señal…"));

        let messages = execute_effects(&model, effects);
        let actions = messages
            .iter()
            .filter(|message| matches!(message, Message::Action(_)))
            .count();
        assert_eq!(actions, 1);
        apply_messages(&mut model, messages);

        let calls = monitor.kill_calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].target.pid, 100);
        assert_eq!(calls[0].target.start_ticks, 500);
        assert_eq!(calls[0].signal, Signal::Kill);
        assert!(!model.writing());
        let want = "kill -9 enviado a nginx (pid 100)";
        assert_eq!(model.notice(), want);
        assert!(plain(&model).contains(want));
        assert_eq!(monitor.snapshot_calls(), 1);
        assert!(model.err().is_none());
    }

    #[test]
    fn term_key_sends_sigterm() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        monitor.reset();

        let effects = model.update(Message::Key("t".into()));
        assert!(!effects.is_empty());
        let messages = execute_effects(&model, effects);
        apply_messages(&mut model, messages);

        let calls = monitor.kill_calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].signal, Signal::Term);
        let want = "SIGTERM enviado a nginx (pid 100)";
        assert_eq!(model.notice(), want);
        assert!(plain(&model).contains(want));
    }

    #[test]
    fn signal_guards() {
        // Sin selección.
        let monitor = Arc::new(FakeMonitor::new(empty_snapshot()));
        let mut model = fresh_model(Some(monitor));
        feed_snapshot(&mut model, 0, Ok(empty_snapshot()));
        assert!(model.update(Message::Key("x".into())).is_empty());

        // Sin dueño.
        let orphan = Snapshot {
            taken_at: SystemTime::UNIX_EPOCH,
            processes: Vec::new(),
            sockets: vec![portview_core::domain::Socket {
                protocol: Protocol::Udp,
                local: Endpoint {
                    addr: "0.0.0.0".into(),
                    port: 5353,
                },
                state: SocketState::Listen,
                inode: 9,
                ..portview_core::domain::Socket::default()
            }],
            truncated: false,
        };
        let monitor = Arc::new(FakeMonitor::new(orphan.clone()));
        let mut model = fresh_model(Some(monitor.clone()));
        feed_snapshot(&mut model, 0, Ok(orphan));
        monitor.reset();
        let effects = model.update(Message::Key("x".into()));
        assert!(effects.is_empty());
        assert_eq!(model.notice(), NOTICE_NO_PROCESS);
        assert!(monitor.kill_calls().is_empty());

        // PIDs protegidos.
        for pid in [1, std::process::id() as i32] {
            let snapshot = Snapshot {
                taken_at: SystemTime::UNIX_EPOCH,
                processes: vec![Process {
                    pid,
                    name: "guard".into(),
                    rss: MIB,
                    ..Process::default()
                }],
                sockets: vec![portview_core::domain::Socket {
                    protocol: Protocol::Tcp,
                    local: Endpoint {
                        addr: "127.0.0.1".into(),
                        port: 9,
                    },
                    state: SocketState::Listen,
                    inode: 8,
                    pid,
                    ..portview_core::domain::Socket::default()
                }],
                truncated: false,
            };
            let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
            let mut model = fresh_model(Some(monitor.clone()));
            feed_snapshot(&mut model, 0, Ok(snapshot));
            monitor.reset();
            let effects = model.update(Message::Key("x".into()));
            assert!(effects.is_empty(), "pid {pid}");
            assert_eq!(model.notice(), NOTICE_PROTECTED, "pid {pid}");
            assert!(monitor.kill_calls().is_empty(), "pid {pid}");
        }

        // Una señal ya en vuelo bloquea la siguiente.
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        assert!(!model.update(Message::Key("x".into())).is_empty());
        assert!(model.update(Message::Key("x".into())).is_empty());
        assert!(monitor.kill_calls().is_empty());
    }

    #[test]
    fn signal_failure_is_reported() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        monitor.set_kill_err(Some(MonitorError::Domain(Error::PermissionDenied)));
        let mut model = loaded(&monitor);
        monitor.reset();

        let effects = model.update(Message::Key("x".into()));
        assert!(!effects.is_empty());
        let messages = execute_effects(&model, effects);
        apply_messages(&mut model, messages);

        assert!(matches!(
            model.err(),
            Some(MonitorError::Domain(Error::PermissionDenied))
        ));
        assert!(!model.writing());
        assert!(model.notice().is_empty());
        assert!(plain(&model).contains("error: permiso denegado"));
        assert_eq!(monitor.snapshot_calls(), 0);

        monitor.set_kill_err(None);
        let effects = model.update(Message::Key("t".into()));
        let messages = execute_effects(&model, effects);
        apply_messages(&mut model, messages);
        assert!(model.err().is_none());
    }

    #[test]
    fn stale_action_is_dropped() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        let effects = model.update(Message::Key("x".into()));
        assert!(!effects.is_empty());
        assert!(model.writing());

        let _ = model.update(Message::Action(ActionOutcome {
            seq: 0,
            pid: 100,
            name: "nginx".into(),
            signal: Signal::Kill,
            result: Ok(()),
            timed_out: false,
        }));
        assert!(model.writing());
        assert!(model.notice().is_empty());
        assert!(model.err().is_none());
    }

    #[test]
    fn keymap_drives_the_table() {
        let entries: [(Action, &str); 12] = [
            (Action::PortsDown, "n"),
            (Action::PortsSort, "o"),
            (Action::PortsRefresh, "f5"),
            (Action::PortsClearFilter, "q"),
            (Action::PortsFilter, "f"),
            (Action::PortsKill, "K"),
            (Action::PortsTerm, "T"),
            (Action::PortsUp, "p"),
            (Action::PortsHome, "f1"),
            (Action::PortsEnd, "f2"),
            (Action::PortsPageUp, "f3"),
            (Action::PortsPageDown, "f4"),
        ];
        let mut overrides: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (action, key) in entries {
            overrides.insert(action.as_str().to_string(), vec![key.to_string()]);
        }
        let keys = Registry::default().apply(&overrides).expect("apply");
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = Model::new(Deps {
            monitor: as_service(&monitor),
            keys,
            interval: Duration::from_nanos(1),
        });
        model.set_bounds(0, 0, 100, 24);
        feed_snapshot(&mut model, 0, Ok(sample_snapshot()));

        feed_key(&mut model, "n");
        assert_eq!(model.cursor(), 1);
        feed_key(&mut model, "o");
        assert!(plain(&model).contains("orden: rss"));

        monitor.reset();
        feed_key(&mut model, "f5");
        assert_eq!(monitor.snapshot_calls(), 1);

        feed_key(&mut model, "f");
        assert!(model.captures_input());
    }

    #[test]
    fn commands_use_a_bounded_context() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        model.set_timeouts(Duration::from_millis(20), Duration::from_millis(20));
        monitor.set_block_snapshot(true);
        monitor.reset();

        let effects = model.update(Message::Key("r".into()));
        let messages = execute_effects(&model, effects);
        assert_eq!(messages.len(), 1);
        match &messages[0] {
            Message::Snapshot(outcome) => {
                assert!(outcome.timed_out);
                assert!(matches!(outcome.result, Err(MonitorError::Cancelled)));
                assert_eq!(
                    describe_error(
                        outcome.result.as_ref().expect_err("error"),
                        outcome.timed_out
                    ),
                    "tiempo agotado"
                );
            }
            other => panic!("mensaje inesperado: {other:?}"),
        }
        apply_messages(&mut model, messages);
        assert_eq!(
            model.current_error_text().as_deref(),
            Some("tiempo agotado")
        );
        assert!(plain(&model).contains("error: tiempo agotado"));

        monitor.set_block_snapshot(false);
        monitor.set_block_kill(true);
        let effects = model.update(Message::Key("x".into()));
        let messages = execute_effects(&model, effects);
        match &messages[0] {
            Message::Action(outcome) => {
                assert!(outcome.timed_out);
                assert!(matches!(outcome.result, Err(MonitorError::Cancelled)));
            }
            other => panic!("mensaje inesperado: {other:?}"),
        }
        apply_messages(&mut model, messages);
        assert!(!model.writing());
        assert_eq!(
            model.current_error_text().as_deref(),
            Some("tiempo agotado")
        );

        let cancelled = Arc::new(FakeMonitor::new(sample_snapshot()));
        cancelled.set_snapshot_err(Some(MonitorError::Cancelled));
        let mut model = fresh_model(Some(cancelled));
        let effects = model.update(Message::Key("r".into()));
        let messages = execute_effects(&model, effects);
        match &messages[0] {
            Message::Snapshot(outcome) => {
                assert!(!outcome.timed_out);
                assert_eq!(
                    describe_error(
                        outcome.result.as_ref().expect_err("error"),
                        outcome.timed_out
                    ),
                    "cancelado"
                );
            }
            other => panic!("mensaje inesperado: {other:?}"),
        }
    }

    #[test]
    fn process_name_cannot_inject_terminal_sequences() {
        let mut snapshot = sample_snapshot();
        for process in &mut snapshot.processes {
            if process.pid == 100 {
                process.name = "\x1b]52;c;SGVtbw==\x07nginx".into();
            }
        }
        let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
        let mut model = fresh_model(Some(monitor));
        feed_snapshot(&mut model, 0, Ok(snapshot));

        let mut name = String::new();
        for row in model.rows() {
            if row.socket.pid == 100 {
                name = row.name();
            }
        }
        assert!(!name.contains('\x1b') && !name.contains('\x07'));
        assert!(name.contains("nginx"));
        let text = plain(&model);
        assert!(!text.contains("\x1b]52"));
        assert!(!text.contains('\x07'));

        let effects = model.update(Message::Key("x".into()));
        assert!(!effects.is_empty());
        let messages = execute_effects(&model, effects);
        apply_messages(&mut model, messages);
        assert!(!model.notice().contains('\x1b') && !model.notice().contains('\x07'));
        assert!(!plain(&model).contains("\x1b]52"));
    }

    #[test]
    fn unverified_process_is_not_signaled() {
        let mut snapshot = sample_snapshot();
        for process in &mut snapshot.processes {
            if process.pid == 100 {
                process.start_ticks = 0;
            }
        }
        let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
        let mut model = fresh_model(Some(monitor.clone()));
        feed_snapshot(&mut model, 0, Ok(snapshot));
        monitor.reset();

        let effects = model.update(Message::Key("x".into()));
        assert!(effects.is_empty());
        assert_eq!(model.notice(), NOTICE_UNVERIFIED);
        assert!(monitor.kill_calls().is_empty());
    }

    #[test]
    fn recycled_process_is_reported() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        monitor.set_kill_err(Some(MonitorError::Domain(Error::ProcessChanged)));
        let mut model = loaded(&monitor);
        monitor.reset();

        let effects = model.update(Message::Key("x".into()));
        assert!(!effects.is_empty());
        let messages = execute_effects(&model, effects);
        apply_messages(&mut model, messages);
        assert!(matches!(
            model.err(),
            Some(MonitorError::Domain(Error::ProcessChanged))
        ));
        assert!(plain(&model).contains("el proceso cambió; refresca la tabla"));
        assert_eq!(monitor.snapshot_calls(), 0);
    }

    #[test]
    fn filter_and_errors_cannot_inject_terminal_sequences() {
        let monitor = Arc::new(FakeMonitor::new(sample_snapshot()));
        let mut model = loaded(&monitor);
        model.set_filter("\x1b]0;owned\x07");
        assert!(!plain(&model).contains("\x1b]0;"));

        model.action_err = Some(MonitorError::Signal {
            pid: 0,
            errno: 0,
            detail: "fallo \x1b]0;owned\x07".into(),
        });
        model.action_err_timed_out = false;
        assert!(!plain(&model).contains("\x1b]0;"));
    }
}
