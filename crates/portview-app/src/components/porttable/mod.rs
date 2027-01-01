//! Tabla de puertos: modelo, actualización pura y vista.

pub mod model;
pub mod update;
pub mod view;

pub use model::*;
pub use update::{ActionOutcome, Effect, Message, SnapshotOutcome};

#[cfg(test)]
pub(crate) mod test_support {
    use std::collections::VecDeque;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::{Duration, SystemTime};

    use iced::task::Task;
    use portview_core::domain::{
        Endpoint, Process, ProcessRef, Protocol, Signal, Snapshot, Socket, SocketState,
    };
    use portview_core::keymap::{Registry, new_registry};
    use portview_core::ports::{CancelToken, MonitorError, MonitorService};

    use super::model::Model;
    use super::update::{Effect, Message};

    pub const KIB: u64 = 1024;
    pub const MIB: u64 = 1024 * KIB;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct KillCall {
        pub target: ProcessRef,
        pub signal: Signal,
    }

    struct FakeState {
        snapshot: Snapshot,
        snapshot_err: Option<MonitorError>,
        kill_err: Option<MonitorError>,
        snapshots: usize,
        kills: Vec<KillCall>,
        block_snapshot: bool,
        block_kill: bool,
    }

    pub struct FakeMonitor {
        state: Mutex<FakeState>,
        wake: Condvar,
    }

    impl FakeMonitor {
        pub fn new(snapshot: Snapshot) -> Self {
            Self {
                state: Mutex::new(FakeState {
                    snapshot,
                    snapshot_err: None,
                    kill_err: None,
                    snapshots: 0,
                    kills: Vec::new(),
                    block_snapshot: false,
                    block_kill: false,
                }),
                wake: Condvar::new(),
            }
        }

        pub fn set_snapshot(&self, snapshot: Snapshot) {
            let mut state = self.state.lock().expect("fake monitor lock");
            state.snapshot = snapshot;
        }

        pub fn set_snapshot_err(&self, error: Option<MonitorError>) {
            let mut state = self.state.lock().expect("fake monitor lock");
            state.snapshot_err = error;
        }

        pub fn set_kill_err(&self, error: Option<MonitorError>) {
            let mut state = self.state.lock().expect("fake monitor lock");
            state.kill_err = error;
        }

        pub fn set_block_snapshot(&self, block: bool) {
            let mut state = self.state.lock().expect("fake monitor lock");
            state.block_snapshot = block;
            self.wake.notify_all();
        }

        pub fn set_block_kill(&self, block: bool) {
            let mut state = self.state.lock().expect("fake monitor lock");
            state.block_kill = block;
            self.wake.notify_all();
        }

        pub fn snapshot_calls(&self) -> usize {
            self.state.lock().expect("fake monitor lock").snapshots
        }

        pub fn kill_calls(&self) -> Vec<KillCall> {
            self.state.lock().expect("fake monitor lock").kills.clone()
        }

        pub fn reset(&self) {
            let mut state = self.state.lock().expect("fake monitor lock");
            state.snapshots = 0;
            state.kills.clear();
        }
    }

    impl MonitorService for FakeMonitor {
        fn snapshot(&self, cancel: &CancelToken) -> Result<Snapshot, MonitorError> {
            if cancel.is_cancelled() {
                return Err(MonitorError::Cancelled);
            }
            let mut state = self.state.lock().expect("fake monitor lock");
            state.snapshots += 1;
            while state.block_snapshot && !cancel.is_cancelled() {
                let (guard, _) = self
                    .wake
                    .wait_timeout(state, Duration::from_millis(1))
                    .expect("fake monitor wait");
                state = guard;
            }
            if cancel.is_cancelled() {
                return Err(MonitorError::Cancelled);
            }
            if let Some(error) = state.snapshot_err.clone() {
                return Err(error);
            }
            Ok(state.snapshot.clone())
        }

        fn kill(
            &self,
            cancel: &CancelToken,
            target: ProcessRef,
            signal: Signal,
        ) -> Result<(), MonitorError> {
            if cancel.is_cancelled() {
                return Err(MonitorError::Cancelled);
            }
            let mut state = self.state.lock().expect("fake monitor lock");
            state.kills.push(KillCall { target, signal });
            while state.block_kill && !cancel.is_cancelled() {
                let (guard, _) = self
                    .wake
                    .wait_timeout(state, Duration::from_millis(1))
                    .expect("fake monitor wait");
                state = guard;
            }
            if cancel.is_cancelled() {
                return Err(MonitorError::Cancelled);
            }
            if let Some(error) = state.kill_err.clone() {
                return Err(error);
            }
            Ok(())
        }
    }

    pub fn as_service(monitor: &Arc<FakeMonitor>) -> Option<Arc<dyn MonitorService>> {
        Some(monitor.clone())
    }

    pub fn empty_registry() -> Registry {
        new_registry(Vec::new()).expect("empty registry")
    }

    pub fn sample_snapshot() -> Snapshot {
        let endpoint = |addr: &str, port: u16| Endpoint {
            addr: addr.to_string(),
            port,
        };
        Snapshot {
            taken_at: SystemTime::UNIX_EPOCH,
            processes: vec![
                Process {
                    pid: 100,
                    name: "nginx".into(),
                    user: "www-data".into(),
                    rss: 12 * MIB,
                    start_ticks: 500,
                    ..Process::default()
                },
                Process {
                    pid: 200,
                    name: "postgres".into(),
                    user: "postgres".into(),
                    rss: 256 * MIB,
                    start_ticks: 600,
                    ..Process::default()
                },
                Process {
                    pid: 300,
                    name: "node".into(),
                    user: "dev".into(),
                    rss: 90 * KIB,
                    start_ticks: 700,
                    ..Process::default()
                },
            ],
            sockets: vec![
                Socket {
                    protocol: Protocol::Tcp,
                    local: endpoint("0.0.0.0", 80),
                    state: SocketState::Listen,
                    inode: 11,
                    pid: 100,
                    ..Socket::default()
                },
                Socket {
                    protocol: Protocol::Tcp,
                    local: endpoint("127.0.0.1", 5432),
                    state: SocketState::Listen,
                    inode: 22,
                    pid: 200,
                    ..Socket::default()
                },
                Socket {
                    protocol: Protocol::Tcp,
                    local: endpoint("127.0.0.1", 5432),
                    remote: endpoint("127.0.0.1", 55000),
                    state: SocketState::Established,
                    inode: 33,
                    pid: 200,
                    ..Socket::default()
                },
                Socket {
                    protocol: Protocol::Tcp,
                    local: endpoint("127.0.0.1", 3001),
                    state: SocketState::Listen,
                    inode: 44,
                    pid: 300,
                    ..Socket::default()
                },
                Socket {
                    protocol: Protocol::Tcp,
                    local: endpoint("127.0.0.1", 3000),
                    state: SocketState::Listen,
                    inode: 45,
                    pid: 300,
                    ..Socket::default()
                },
                Socket {
                    protocol: Protocol::Udp,
                    local: endpoint("0.0.0.0", 5353),
                    state: SocketState::Listen,
                    inode: 55,
                    uid: 991,
                    ..Socket::default()
                },
            ],
            truncated: false,
        }
    }

    pub fn many_sockets(count: usize) -> Snapshot {
        let mut sockets = Vec::with_capacity(count);
        for index in 0..count {
            sockets.push(Socket {
                protocol: Protocol::Tcp,
                local: Endpoint {
                    addr: "127.0.0.1".into(),
                    port: 1000 + index as u16,
                },
                state: SocketState::Listen,
                inode: (index + 1) as u64,
                pid: 100,
                ..Socket::default()
            });
        }
        Snapshot {
            taken_at: SystemTime::UNIX_EPOCH,
            processes: vec![Process {
                pid: 100,
                name: "nginx".into(),
                rss: MIB,
                start_ticks: 500,
                ..Process::default()
            }],
            sockets,
            truncated: false,
        }
    }

    pub fn two_ports() -> Snapshot {
        Snapshot {
            taken_at: SystemTime::UNIX_EPOCH,
            processes: vec![
                Process {
                    pid: 100,
                    name: "nginx".into(),
                    rss: 12 * MIB,
                    start_ticks: 5,
                    ..Process::default()
                },
                Process {
                    pid: 200,
                    name: "node".into(),
                    rss: 20 * MIB,
                    start_ticks: 6,
                    ..Process::default()
                },
            ],
            sockets: vec![
                Socket {
                    protocol: Protocol::Tcp,
                    local: Endpoint {
                        addr: "0.0.0.0".into(),
                        port: 80,
                    },
                    state: SocketState::Listen,
                    inode: 1,
                    pid: 100,
                    ..Socket::default()
                },
                Socket {
                    protocol: Protocol::Tcp,
                    local: Endpoint {
                        addr: "127.0.0.1".into(),
                        port: 3000,
                    },
                    state: SocketState::Listen,
                    inode: 2,
                    pid: 200,
                    ..Socket::default()
                },
            ],
            truncated: false,
        }
    }

    pub fn run_task<T>(task: Task<T>) -> Vec<T> {
        use iced::futures::StreamExt;
        let Some(stream) = iced_test::runtime::task::into_stream(task) else {
            return Vec::new();
        };
        iced::futures::executor::block_on(async move {
            let mut stream = stream;
            let mut output = Vec::new();
            while let Some(action) = stream.next().await {
                if let iced_test::runtime::Action::Output(value) = action {
                    output.push(value);
                }
            }
            output
        })
    }

    pub fn execute_effects(table: &Model, effects: Vec<Effect>) -> Vec<Message> {
        let mut messages = Vec::new();
        for effect in effects {
            let task = crate::app::tasks::table_effect_task(
                table.monitor(),
                &effect,
                table.snapshot_timeout(),
                table.action_timeout(),
            );
            messages.extend(run_task(task));
        }
        messages
    }

    pub fn feed(table: &mut Model, message: Message) {
        let mut queue = VecDeque::new();
        queue.push_back(message);
        while let Some(msg) = queue.pop_front() {
            let effects = table.update(msg);
            for message in execute_effects(table, effects) {
                queue.push_back(message);
            }
        }
    }

    pub fn feed_key(table: &mut Model, key: &str) {
        feed(table, Message::Key(key.to_string()));
    }

    pub fn feed_snapshot(table: &mut Model, seq: u64, result: Result<Snapshot, MonitorError>) {
        feed(
            table,
            Message::Snapshot(super::SnapshotOutcome {
                seq,
                result,
                timed_out: false,
            }),
        );
    }
}
