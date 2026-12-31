use std::time::SystemTime;

use super::process::Process;
use super::socket::Socket;

/// Una lectura coherente de los sockets y los procesos que los poseen.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub taken_at: SystemTime,
    pub sockets: Vec<Socket>,
    pub processes: Vec<Process>,
    pub truncated: bool,
}

impl Snapshot {
    /// Primer proceso con ese PID.
    pub fn process(&self, pid: i32) -> Option<&Process> {
        self.processes.iter().find(|process| process.pid == pid)
    }

    /// Sockets de `pid` en el orden del snapshot; vacío si `pid <= 0`.
    pub fn sockets_of(&self, pid: i32) -> Vec<&Socket> {
        if pid <= 0 {
            return Vec::new();
        }
        self.sockets
            .iter()
            .filter(|socket| socket.pid == pid)
            .collect()
    }

    /// Totales de la barra de estado, independientes del scope activo.
    pub fn counts(&self) -> Counts {
        let mut counts = Counts {
            ports: self.sockets.len(),
            processes: self.processes.len(),
            ..Default::default()
        };
        for socket in &self.sockets {
            if socket.is_listening() {
                counts.listening += 1;
            } else if socket.has_peer() {
                counts.connected += 1;
            }
        }
        counts.rss = self.processes.iter().map(|process| process.rss).sum();
        counts
    }
}

/// Totales que muestra la barra de estado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub ports: usize,
    pub listening: usize,
    pub connected: usize,
    pub processes: usize,
    pub rss: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::socket::{Endpoint, SocketState};

    #[test]
    fn snapshot_process() {
        let snapshot = Snapshot {
            taken_at: SystemTime::UNIX_EPOCH,
            sockets: Vec::new(),
            processes: vec![
                Process {
                    pid: 1,
                    name: "init".into(),
                    ..Default::default()
                },
                Process {
                    pid: 42,
                    name: "node".into(),
                    ..Default::default()
                },
            ],
            truncated: false,
        };

        let process = snapshot.process(42).expect("Process(42)");
        assert_eq!(process.name, "node");
        assert!(snapshot.process(7).is_none());
    }

    #[test]
    fn snapshot_sockets_of() {
        let socket = |pid, port| Socket {
            pid,
            local: Endpoint {
                addr: String::new(),
                port,
            },
            ..Default::default()
        };
        let snapshot = Snapshot {
            taken_at: SystemTime::UNIX_EPOCH,
            sockets: vec![
                socket(42, 3000),
                socket(7, 8000),
                socket(42, 8080),
                socket(0, 5432),
            ],
            processes: Vec::new(),
            truncated: false,
        };

        let sockets = snapshot.sockets_of(42);
        assert_eq!(sockets.len(), 2, "SocketsOf(42)");
        assert_eq!(sockets[0].local.port, 3000);
        assert_eq!(sockets[1].local.port, 8080);
        assert!(snapshot.sockets_of(0).is_empty());
    }

    #[test]
    fn snapshot_counts() {
        let snapshot = Snapshot {
            taken_at: SystemTime::UNIX_EPOCH,
            sockets: vec![
                Socket {
                    state: SocketState::Listen,
                    ..Default::default()
                },
                Socket {
                    state: SocketState::Listen,
                    ..Default::default()
                },
                Socket {
                    state: SocketState::Established,
                    remote: Endpoint {
                        addr: "10.0.0.1".into(),
                        port: 443,
                    },
                    ..Default::default()
                },
                Socket {
                    state: SocketState::TimeWait,
                    ..Default::default()
                },
                Socket {
                    state: SocketState::Established,
                    remote: Endpoint {
                        addr: "10.0.0.2".into(),
                        port: 80,
                    },
                    ..Default::default()
                },
            ],
            processes: vec![
                Process {
                    pid: 1,
                    rss: 1024,
                    ..Default::default()
                },
                Process {
                    pid: 2,
                    rss: 2048,
                    ..Default::default()
                },
            ],
            truncated: false,
        };

        let counts = snapshot.counts();
        assert_eq!(counts.ports, 5);
        assert_eq!(counts.listening, 2);
        assert_eq!(counts.connected, 2);
        assert_eq!(counts.processes, 2);
        assert_eq!(counts.rss, 3072);
    }
}
