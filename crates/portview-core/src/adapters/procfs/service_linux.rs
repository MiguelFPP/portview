//! Servicio de monitor sobre un montaje de `/proc` en Linux.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::processes::{
    UserCache, owner_pids, read_boot_time, read_owners, read_process, wrap_root_error,
};
use super::read_capped;
use super::sockets::{MAX_NET_TABLE_BYTES, parse_net_file};
use crate::domain::limits::MAX_SOCKETS;
use crate::domain::{Error, Process, Protocol, Snapshot, Socket};
use crate::ports::{CancelToken, MonitorError};

/// Montaje que se lee cuando `new` recibe una raíz vacía.
pub(super) const DEFAULT_ROOT: &str = "/proc";

/// Orden de lectura de las tablas del kernel, que el snapshot conserva.
const NET_TABLES: [(&str, Protocol); 4] = [
    ("tcp", Protocol::Tcp),
    ("tcp6", Protocol::Tcp6),
    ("udp", Protocol::Udp),
    ("udp6", Protocol::Udp6),
];

/// Adaptador del puerto de monitor sobre un montaje de `/proc`.
pub struct Service {
    root: PathBuf,
    users: UserCache,
}

/// Valida la raíz y devuelve el adaptador; una raíz vacía significa `/proc`.
pub fn new(root: &str) -> Result<Service, MonitorError> {
    let dir = root.trim();
    let dir = if dir.is_empty() { DEFAULT_ROOT } else { dir };

    let metadata = fs::metadata(dir).map_err(|error| wrap_root_error(Path::new(dir), error))?;
    if !metadata.is_dir() {
        return Err(MonitorError::Domain(Error::InvalidArgument));
    }

    Ok(Service {
        root: PathBuf::from(dir),
        users: UserCache::new(),
    })
}

impl Service {
    /// Lee los sockets del montaje y los metadatos de los procesos que los poseen.
    pub fn snapshot(&self, cancel: &CancelToken) -> Result<Snapshot, MonitorError> {
        cancel.check()?;

        let (mut sockets, mut truncated) = self.read_sockets(cancel)?;

        let (owners, owners_truncated) = read_owners(&self.root, cancel)?;
        if owners_truncated {
            truncated = true;
        }

        for socket in &mut sockets {
            if socket.inode == 0 {
                continue;
            }
            if let Some(pid) = owners.get(&socket.inode) {
                socket.pid = *pid;
            }
        }

        let processes = self.read_processes(&owner_pids(&sockets), cancel)?;

        Ok(Snapshot {
            taken_at: SystemTime::now(),
            sockets,
            processes,
            truncated,
        })
    }

    /// Decodifica las cuatro tablas del kernel en orden, tolerando las ausentes.
    fn read_sockets(&self, cancel: &CancelToken) -> Result<(Vec<Socket>, bool), MonitorError> {
        let mut sockets = Vec::with_capacity(256);
        let mut truncated = false;
        let mut readable = false;

        for (name, protocol) in NET_TABLES {
            cancel.check()?;

            let path = self.root.join("net").join(name);
            let (data, cut, result) = read_capped(&path, MAX_NET_TABLE_BYTES);
            if result.is_err() {
                // Un kernel sin esta familia simplemente no tiene la tabla.
                continue;
            }

            readable = true;
            if cut {
                truncated = true;
            }

            let limit = MAX_SOCKETS.saturating_sub(sockets.len());
            let (rows, dropped) = parse_net_file(&data, protocol, limit);
            sockets.extend(rows);

            if dropped {
                truncated = true;
                break;
            }
        }

        if !readable {
            return Err(MonitorError::Domain(Error::Unavailable));
        }

        Ok((sockets, truncated))
    }

    /// Lee los metadatos de los PIDs dueños, que llegan ascendentes.
    fn read_processes(
        &self,
        pids: &[i32],
        cancel: &CancelToken,
    ) -> Result<Vec<Process>, MonitorError> {
        if pids.is_empty() {
            return Ok(Vec::new());
        }

        let boot = read_boot_time(&self.root);
        let mut processes = Vec::with_capacity(pids.len());

        for &pid in pids {
            cancel.check()?;
            processes.push(read_process(&self.root, pid, boot, &self.users));
        }

        Ok(processes)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::adapters::procfs::test_support::{
        link_fixture, net_header, net_row, stat_file, status_file, write_fixture,
    };
    use crate::domain::Endpoint;
    use crate::domain::socket::SocketState;

    const BTIME_SECONDS: u64 = 1_700_000_000;
    const PID_OWNER: i32 = 4242;
    const PID_LISTENER: i32 = 4343;
    const UID_OWNER: u32 = 0;
    const UID_MISSING: u32 = 4_000_000_001;

    /// Montaje falso con dos dueños y un socket sin atribuir.
    fn build_fixture() -> tempfile::TempDir {
        let fixture = tempfile::tempdir().expect("tempdir");
        let root = fixture.path();

        write_fixture(
            root,
            "stat",
            &format!("cpu  1 2 3 4\nbtime {BTIME_SECONDS}\nprocesses 900\n"),
        );

        write_fixture(
            root,
            "net/tcp",
            &format!(
                "{}{}{}{}{}",
                net_header(),
                net_row("00000000:1F90", "00000000:0000", "0A", UID_OWNER, 300001),
                net_row("0100007F:C350", "0100007F:1F91", "01", UID_OWNER, 300002),
                net_row("00000000:2328", "00000000:0000", "0A", UID_MISSING, 300003),
                "   esta fila esta rota\n",
            ),
        );
        write_fixture(
            root,
            "net/tcp6",
            &format!(
                "{}{}",
                net_header(),
                net_row(
                    "00000000000000000000000001000000:0050",
                    "00000000000000000000000000000000:0000",
                    "0A",
                    UID_OWNER,
                    300004,
                ),
            ),
        );
        write_fixture(
            root,
            "net/udp",
            &format!(
                "{}{}",
                net_header(),
                net_row("00000000:14E9", "00000000:0000", "07", UID_OWNER, 300005)
            ),
        );
        write_fixture(root, "net/udp6", net_header());

        let owner_dir = format!("{PID_OWNER}");
        write_fixture(
            root,
            &format!("{owner_dir}/status"),
            &status_file(PID_OWNER, "odd ) name", 1, UID_OWNER, 12864, 4),
        );
        write_fixture(root, &format!("{owner_dir}/cmdline"), "sleeper\0--daemon\0");
        write_fixture(
            root,
            &format!("{owner_dir}/stat"),
            &stat_file(PID_OWNER, "odd ) name", 500),
        );
        link_fixture(root, &format!("{owner_dir}/fd/3"), "socket:[300001]");
        link_fixture(root, &format!("{owner_dir}/fd/4"), "/dev/null");
        link_fixture(root, &format!("{owner_dir}/fd/5"), "pipe:[42]");
        link_fixture(root, &format!("{owner_dir}/fd/9"), "socket:[300004]");

        let listener_dir = format!("{PID_LISTENER}");
        write_fixture(
            root,
            &format!("{listener_dir}/status"),
            &status_file(PID_LISTENER, "listener", PID_OWNER, UID_MISSING, 2048, 2),
        );
        write_fixture(root, &format!("{listener_dir}/cmdline"), "");
        link_fixture(root, &format!("{listener_dir}/fd/3"), "socket:[300002]");
        link_fixture(root, &format!("{listener_dir}/fd/4"), "socket:[300005]");

        fixture
    }

    fn service_with_fake_users(root: &str) -> Service {
        let mut service = new(root).expect("new");
        service.users = UserCache::with_lookup(Box::new(|id: &str| {
            if id == "0" {
                Some("root".to_string())
            } else {
                None
            }
        }));
        service
    }

    #[test]
    fn new_uses_proc_when_root_is_empty() {
        let service = new("").expect("new vacío");
        assert_eq!(service.root, Path::new(DEFAULT_ROOT));

        let spaced = new("   ").expect("new con espacios");
        assert_eq!(spaced.root, Path::new(DEFAULT_ROOT));
    }

    #[test]
    fn new_rejects_bad_roots() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("procfs-no-existe");

        let result = new(missing.to_str().expect("ruta utf-8"));
        assert_eq!(result.err(), Some(MonitorError::Domain(Error::NotFound)));

        let file_dir = tempfile::tempdir().expect("tempdir");
        let file = write_fixture(file_dir.path(), "stat", "btime 1700000000\n");
        let result = new(file.to_str().expect("ruta utf-8"));
        assert_eq!(
            result.err(),
            Some(MonitorError::Domain(Error::InvalidArgument))
        );
    }

    #[test]
    fn snapshot_reads_fixture() {
        let fixture = build_fixture();
        let service = service_with_fake_users(fixture.path().to_str().expect("ruta utf-8"));

        let snapshot = service.snapshot(&CancelToken::new()).expect("snapshot");

        assert!(!snapshot.truncated);
        assert!(snapshot.taken_at.duration_since(UNIX_EPOCH).is_ok());

        let want_inodes = [300001, 300002, 300003, 300004, 300005];
        let want_protocols = [
            Protocol::Tcp,
            Protocol::Tcp,
            Protocol::Tcp,
            Protocol::Tcp6,
            Protocol::Udp,
        ];
        let want_states = [
            SocketState::Listen,
            SocketState::Established,
            SocketState::Listen,
            SocketState::Listen,
            SocketState::Listen,
        ];
        let want_pids = [PID_OWNER, PID_LISTENER, 0, PID_OWNER, PID_LISTENER];

        assert_eq!(snapshot.sockets.len(), want_inodes.len());

        for (index, socket) in snapshot.sockets.iter().enumerate() {
            assert_eq!(socket.inode, want_inodes[index], "Sockets[{index}].inode");
            assert_eq!(
                socket.protocol, want_protocols[index],
                "Sockets[{index}].protocol"
            );
            assert_eq!(socket.state, want_states[index], "Sockets[{index}].state");
            assert_eq!(socket.pid, want_pids[index], "Sockets[{index}].pid");
        }

        assert_eq!(
            snapshot.sockets[0].local,
            Endpoint {
                addr: "0.0.0.0".into(),
                port: 8080,
            }
        );
        assert_eq!(
            snapshot.sockets[1].remote,
            Endpoint {
                addr: "127.0.0.1".into(),
                port: 8081,
            }
        );
        assert_eq!(
            snapshot.sockets[3].local,
            Endpoint {
                addr: "::1".into(),
                port: 80,
            }
        );

        assert!(!snapshot.sockets[2].attributed());
        assert_eq!(snapshot.sockets[2].uid, UID_MISSING);

        assert_eq!(snapshot.processes.len(), 2);
        assert_eq!(snapshot.processes[0].pid, PID_OWNER);
        assert_eq!(snapshot.processes[1].pid, PID_LISTENER);

        let owner = snapshot.process(PID_OWNER).expect("Process(pidOwner)");
        assert_eq!(owner.name, "odd ) name");
        assert_eq!(owner.ppid, 1);
        assert_eq!(owner.cmdline, "sleeper --daemon");
        assert_eq!(owner.user, "root");
        assert_eq!(owner.rss, 12864 * 1024);
        assert_eq!(owner.threads, 4);
        assert_eq!(
            owner.started_at,
            Some(UNIX_EPOCH + Duration::from_secs(BTIME_SECONDS + 5))
        );
        assert_eq!(owner.start_ticks, 500);

        let listener = snapshot
            .process(PID_LISTENER)
            .expect("Process(pidListener)");
        assert_eq!(listener.name, "listener");
        assert_eq!(listener.ppid, PID_OWNER);
        assert_eq!(listener.cmdline, "");
        assert_eq!(listener.user, UID_MISSING.to_string());
        assert_eq!(listener.rss, 2048 * 1024);
        assert_eq!(listener.threads, 2);
        assert!(listener.started_at.is_none());
        assert_eq!(listener.start_ticks, 0);

        let owned = snapshot.sockets_of(PID_OWNER);
        assert_eq!(owned.len(), 2);
        assert_eq!(owned[0].inode, 300001);
        assert_eq!(owned[1].inode, 300004);

        assert!(snapshot.sockets_of(0).is_empty());
        assert!(snapshot.sockets_of(-1).is_empty());

        let counts = snapshot.counts();
        assert_eq!(counts.ports, 5);
        assert_eq!(counts.listening, 4);
        assert_eq!(counts.connected, 1);
        assert_eq!(counts.processes, 2);
        assert_eq!(counts.rss, (12864 + 2048) * 1024);
    }

    #[test]
    fn snapshot_tolerates_missing_tables() {
        let fixture = tempfile::tempdir().expect("tempdir");
        write_fixture(
            fixture.path(),
            "net/tcp",
            &format!(
                "{}{}",
                net_header(),
                net_row("00000000:0016", "00000000:0000", "0A", UID_OWNER, 77)
            ),
        );
        let service = service_with_fake_users(fixture.path().to_str().expect("ruta utf-8"));

        let snapshot = service.snapshot(&CancelToken::new()).expect("snapshot");

        assert_eq!(snapshot.sockets.len(), 1);
        assert_eq!(snapshot.sockets[0].state, SocketState::Listen);
        assert_eq!(snapshot.sockets[0].pid, 0);
        assert!(snapshot.processes.is_empty());
        assert!(!snapshot.truncated);
    }

    #[test]
    fn snapshot_without_tables() {
        let fixture = tempfile::tempdir().expect("tempdir");
        let service = service_with_fake_users(fixture.path().to_str().expect("ruta utf-8"));

        let result = service.snapshot(&CancelToken::new());
        assert_eq!(result.err(), Some(MonitorError::Domain(Error::Unavailable)));
    }

    #[test]
    fn snapshot_bounds_sockets() {
        let mut data = String::from(net_header());
        for index in 0..=MAX_SOCKETS as u64 {
            data.push_str(&net_row(
                "00000000:1F90",
                "00000000:0000",
                "0A",
                UID_OWNER,
                300_000 + index,
            ));
        }

        let fixture = tempfile::tempdir().expect("tempdir");
        write_fixture(fixture.path(), "net/tcp", &data);
        let service = service_with_fake_users(fixture.path().to_str().expect("ruta utf-8"));

        let snapshot = service.snapshot(&CancelToken::new()).expect("snapshot");

        assert_eq!(snapshot.sockets.len(), MAX_SOCKETS);
        assert!(snapshot.truncated);
    }

    #[test]
    fn snapshot_rejects_canceled_context() {
        let fixture = tempfile::tempdir().expect("tempdir");
        let service = new(fixture.path().to_str().expect("ruta utf-8")).expect("new");

        let cancel = CancelToken::new();
        cancel.cancel();

        let error = service
            .snapshot(&cancel)
            .expect_err("snapshot con cancelación");
        assert_eq!(error, MonitorError::Cancelled);
    }
}
