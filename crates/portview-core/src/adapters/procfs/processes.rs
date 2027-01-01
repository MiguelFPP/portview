//! Dueños de sockets y metadatos de procesos bajo un montaje de `/proc`.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, DirEntry};
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::read_capped;
use crate::domain::limits::{
    MAX_CMDLINE_BYTES, MAX_FD_LINKS_PER_PROCESS, MAX_PROCESS_NAME_BYTES, MAX_PROCESSES,
    MAX_USER_LOOKUPS,
};
use crate::domain::{Error, Process, Socket};
use crate::ports::{CancelToken, MonitorError};

// Se consulta la cancelación cada tantas entradas del montaje.
const CTX_CHECK_EVERY: usize = 64;
pub(crate) const MAX_STATUS_BYTES: usize = 64 << 10;
pub(crate) const MAX_STAT_BYTES: usize = 8 << 10;
const SOCKET_LINK_PREFIX: &str = "socket:[";
const SOCKET_LINK_SUFFIX: &str = "]";
// Campo 22 de /proc/<pid>/stat una vez descartados el pid y el nombre.
const STAT_START_INDEX: usize = 19;
const CLOCK_TICKS: u64 = 100;

/// Convierte el destino de `/proc/<pid>/fd`, `socket:[<inode>]`, en su inodo.
fn socket_inode(target: &str) -> Option<u64> {
    let raw = target
        .strip_prefix(SOCKET_LINK_PREFIX)?
        .strip_suffix(SOCKET_LINK_SUFFIX)?;
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let inode = raw.parse::<u64>().ok()?;
    (inode != 0).then_some(inode)
}

/// Indica si el nombre de una entrada del montaje es un PID.
fn pid_of(name: &str) -> Option<i32> {
    if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let pid = name.parse::<i32>().ok()?;
    (pid > 0).then_some(pid)
}

/// Asocia cada inodo de socket con el primer PID que mantiene un descriptor suyo.
///
/// Una tabla de descriptores ilegible y un proceso que desaparece durante el
/// escaneo se ignoran: los sockets afectados quedan sin dueño.
pub(super) fn read_owners(
    root: &Path,
    cancel: &CancelToken,
) -> Result<(HashMap<u64, i32>, bool), MonitorError> {
    let read_dir = fs::read_dir(root).map_err(|error| wrap_root_error(root, error))?;
    let mut entries: Vec<DirEntry> = Vec::new();
    for entry in read_dir {
        entries.push(entry.map_err(|error| wrap_root_error(root, error))?);
    }
    entries.sort_by_key(|entry| entry.file_name());

    let mut owners = HashMap::with_capacity(64);
    let mut scanned = 0usize;

    for (seen, entry) in entries.into_iter().enumerate() {
        if seen.is_multiple_of(CTX_CHECK_EVERY) {
            cancel.check()?;
        }

        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if !is_dir {
            continue;
        }

        let name = entry.file_name();
        let Some(pid) = pid_of(&name.to_string_lossy()) else {
            continue;
        };

        if scanned >= MAX_PROCESSES {
            return Ok((owners, true));
        }
        scanned += 1;

        collect_inodes(&root.join(&name).join("fd"), pid, &mut owners);
    }

    Ok((owners, false))
}

/// Registra los descriptores de socket de un proceso; el primer dueño gana.
fn collect_inodes(fd_dir: &Path, pid: i32, owners: &mut HashMap<u64, i32>) {
    let Ok(read_dir) = fs::read_dir(fd_dir) else {
        return;
    };

    let mut entries: Vec<DirEntry> = Vec::new();
    for entry in read_dir {
        let Ok(entry) = entry else {
            return;
        };
        entries.push(entry);
    }
    entries.sort_by_key(|entry| entry.file_name());
    entries.truncate(MAX_FD_LINKS_PER_PROCESS);

    for entry in entries {
        let Ok(target) = fs::read_link(fd_dir.join(entry.file_name())) else {
            continue;
        };
        let Some(inode) = target.to_str().and_then(socket_inode) else {
            continue;
        };

        owners.entry(inode).or_insert(pid);
    }
}

/// Campos de `/proc/<pid>/status` que el snapshot conserva.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ProcessStats {
    pub(crate) name: String,
    pub(crate) ppid: i32,
    pub(crate) uid: u32,
    pub(crate) has_uid: bool,
    pub(crate) rss: u64,
    pub(crate) threads: u32,
}

/// Decodifica los campos de `status` que necesita el snapshot.
pub(crate) fn parse_status(data: &[u8]) -> ProcessStats {
    let mut stats = ProcessStats::default();
    let text = String::from_utf8_lossy(data);

    for line in text.split('\n') {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };

        let Some(first) = value.split_whitespace().next() else {
            continue;
        };

        match key {
            "Name" => stats.name = value.trim().to_string(),
            "PPid" => {
                if let Ok(ppid) = first.parse::<i32>() {
                    stats.ppid = ppid;
                }
            }
            "Uid" => {
                if let Ok(uid) = first.parse::<u32>() {
                    stats.uid = uid;
                    stats.has_uid = true;
                }
            }
            "VmRSS" => {
                if let Ok(kib) = first.parse::<u64>() {
                    stats.rss = kib.wrapping_mul(1024);
                }
            }
            "Threads" => {
                if let Ok(threads) = first.parse::<u32>() {
                    stats.threads = threads;
                }
            }
            _ => {}
        }
    }

    stats
}

/// Convierte el vector de argumentos separado por NUL en una línea.
pub(crate) fn parse_cmdline(data: &[u8]) -> String {
    let args: Vec<std::borrow::Cow<'_, str>> = data
        .split(|&byte| byte == 0)
        .filter(|arg| !arg.is_empty())
        .map(String::from_utf8_lossy)
        .collect();

    args.join(" ").trim().to_string()
}

/// Devuelve el campo 22 de `/proc/<pid>/stat` en ticks desde el arranque.
///
/// El nombre del proceso puede contener espacios y paréntesis, así que los
/// campos restantes empiezan después del último `)`.
pub(crate) fn parse_start_time(data: &[u8]) -> Option<u64> {
    let end = data.iter().rposition(|&byte| byte == b')')?;
    let tail = String::from_utf8_lossy(&data[end + 1..]);
    let field = tail.split_whitespace().nth(STAT_START_INDEX)?;

    field.parse::<u64>().ok()
}

/// Devuelve el `btime` del kernel en segundos Unix.
pub(crate) fn parse_boot_time(data: &[u8]) -> Option<i64> {
    let text = String::from_utf8_lossy(data);

    for line in text.split('\n') {
        let Some(value) = line.strip_prefix("btime ") else {
            continue;
        };

        return value.trim().parse::<i64>().ok();
    }

    None
}

/// Obtiene el arranque del kernel; `None` si `<root>/stat` no está disponible.
pub(super) fn read_boot_time(root: &Path) -> Option<SystemTime> {
    let (data, _, result) = read_capped(&root.join("stat"), MAX_STAT_BYTES);
    result.ok()?;

    let seconds = parse_boot_time(&data)?;
    let duration = Duration::from_secs(seconds.unsigned_abs());

    if seconds >= 0 {
        UNIX_EPOCH.checked_add(duration)
    } else {
        UNIX_EPOCH.checked_sub(duration)
    }
}

/// PIDs dueños de al menos un socket, ascendentes y sin duplicados.
pub(super) fn owner_pids(sockets: &[Socket]) -> Vec<i32> {
    let pids: BTreeSet<i32> = sockets
        .iter()
        .map(|socket| socket.pid)
        .filter(|&pid| pid > 0)
        .collect();

    pids.into_iter().collect()
}

/// Construye los metadatos de un PID. Un archivo ilegible deja sus campos vacíos
/// para que un proceso que sale entre el escaneo y la lectura conserve su fila.
pub(super) fn read_process(
    root: &Path,
    pid: i32,
    boot: Option<SystemTime>,
    users: &UserCache,
) -> Process {
    let dir = root.join(pid.to_string());
    let mut process = Process {
        pid,
        ..Default::default()
    };

    let mut stats = ProcessStats::default();
    let (status, _, status_result) = read_capped(&dir.join("status"), MAX_STATUS_BYTES);
    if status_result.is_ok() {
        stats = parse_status(&status);
    }

    process.name = clip(&stats.name, MAX_PROCESS_NAME_BYTES);
    process.ppid = stats.ppid;
    process.rss = stats.rss;
    process.threads = stats.threads;
    if stats.has_uid {
        process.user = users.name(stats.uid);
    }

    let (cmdline, _, cmdline_result) = read_capped(&dir.join("cmdline"), MAX_CMDLINE_BYTES);
    if cmdline_result.is_ok() {
        process.cmdline = parse_cmdline(&cmdline);
    }

    let (stat, _, stat_result) = read_capped(&dir.join("stat"), MAX_STAT_BYTES);
    if stat_result.is_ok()
        && let Some(ticks) = parse_start_time(&stat)
    {
        process.start_ticks = ticks;
        if let Some(boot) = boot {
            process.started_at = boot.checked_add(Duration::from_secs(ticks / CLOCK_TICKS));
        }
    }

    process
}

/// Recorta `s` a `limit` bytes sin dejar una runa partida.
fn clip(s: &str, limit: usize) -> String {
    if limit == 0 || s.len() <= limit {
        return s.to_string();
    }

    let mut end = limit;
    while !s.is_char_boundary(end) {
        end -= 1;
    }

    s[..end].to_string()
}

type UserLookup = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Resuelve UIDs a nombres de cuenta y memoriza aciertos y fallos para que un NSS
/// lento no frene cada refresco. El lookup es un campo para que los tests no
/// toquen la base de cuentas local.
pub(super) struct UserCache {
    lookup: Option<UserLookup>,
    entries: Mutex<HashMap<u32, String>>,
}

impl UserCache {
    /// Caché respaldada por la base de cuentas del sistema.
    #[cfg(target_os = "linux")]
    pub(super) fn new() -> Self {
        use nix::unistd::{Uid, User};

        let lookup: UserLookup = Box::new(|id| {
            let uid = id.parse::<u32>().ok()?;
            let account = User::from_uid(Uid::from_raw(uid)).ok().flatten()?;
            Some(account.name)
        });

        Self {
            lookup: Some(lookup),
            entries: Mutex::new(HashMap::with_capacity(16)),
        }
    }

    #[cfg(test)]
    pub(super) fn with_lookup(lookup: UserLookup) -> Self {
        Self {
            lookup: Some(lookup),
            entries: Mutex::new(HashMap::with_capacity(16)),
        }
    }

    #[cfg(test)]
    pub(super) fn without_lookup() -> Self {
        Self {
            lookup: None,
            entries: Mutex::new(HashMap::with_capacity(16)),
        }
    }

    /// Devuelve el nombre de `uid` o el UID numérico si el lookup falla o la caché
    /// ya está llena.
    pub(super) fn name(&self, uid: u32) -> String {
        let fallback = uid.to_string();
        let Some(lookup) = &self.lookup else {
            return fallback;
        };

        let (cached, full) = {
            let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
            (
                entries.get(&uid).cloned(),
                entries.len() >= MAX_USER_LOOKUPS,
            )
        };

        if let Some(name) = cached {
            return if name.is_empty() { fallback } else { name };
        }
        if full {
            return fallback;
        }

        // El lookup se hace sin retener el mutex: NSS puede bloquear.
        let name = lookup(&fallback).unwrap_or_default();

        {
            let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
            if entries.len() < MAX_USER_LOOKUPS {
                entries.insert(uid, name.clone());
            }
        }

        if name.is_empty() { fallback } else { name }
    }
}

/// Traduce el fallo al leer la raíz del montaje a los errores de dominio.
pub(super) fn wrap_root_error(_root: &Path, error: io::Error) -> MonitorError {
    let error = match error.kind() {
        io::ErrorKind::NotFound => Error::NotFound,
        io::ErrorKind::PermissionDenied => Error::PermissionDenied,
        _ => Error::Unavailable,
    };

    MonitorError::Domain(error)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::clip as clip_impl;
    use super::owner_pids as owner_pids_impl;
    use super::parse_boot_time as parse_boot_time_impl;
    use super::parse_cmdline as parse_cmdline_impl;
    use super::parse_start_time as parse_start_time_impl;
    use super::parse_status as parse_status_impl;
    use super::pid_of as pid_of_impl;
    use super::socket_inode as socket_inode_impl;
    use super::*;
    use crate::adapters::procfs::test_support::{stat_file, status_file, write_fixture};

    #[test]
    fn parse_status() {
        let stats =
            parse_status_impl(status_file(4242, "odd ) name", 7, 1000, 12864, 9).as_bytes());

        assert_eq!(stats.name, "odd ) name");
        assert_eq!(stats.ppid, 7);
        assert!(stats.has_uid, "has_uid");
        assert_eq!(stats.uid, 1000);
        assert_eq!(stats.rss, 12864 * 1024);
        assert_eq!(stats.threads, 9);
    }

    #[test]
    fn parse_status_without_fields() {
        for data in ["", "Name:\tinit\n", "Uid:\n", "VmRSS:\tnope kB\n", "basura"] {
            let stats = parse_status_impl(data.as_bytes());
            assert!(!stats.has_uid, "parse_status({data:?}) has_uid");
            assert_eq!(
                (stats.ppid, stats.rss, stats.threads),
                (0, 0, 0),
                "parse_status({data:?})"
            );
        }
    }

    #[test]
    fn parse_cmdline() {
        let tests = [
            ("", ""),
            ("\0", ""),
            ("nginx\0-g\0daemon off;\0", "nginx -g daemon off;"),
            ("a\0\0b\0", "a b"),
            ("solo", "solo"),
        ];

        for (data, want) in tests {
            assert_eq!(
                parse_cmdline_impl(data.as_bytes()),
                want,
                "parse_cmdline({data:?})"
            );
        }
    }

    #[test]
    fn parse_start_time() {
        let row = stat_file(4242, "odd ) name", 500);
        assert_eq!(parse_start_time_impl(row.as_bytes()), Some(500));

        let rows = [
            "",
            "garbage",
            "4242 (no closing paren",
            "4242 (short) S 1 2 3",
            "4242 (bad) S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 notanumber",
        ];

        for row in rows {
            assert_eq!(
                parse_start_time_impl(row.as_bytes()),
                None,
                "parse_start_time({row:?})"
            );
        }
    }

    #[test]
    fn parse_boot_time() {
        assert_eq!(
            parse_boot_time_impl(b"cpu  1 2 3\nbtime 1700000000\nprocesses 900\n"),
            Some(1_700_000_000)
        );

        for data in ["", "intr 0\n", "btime nope\n", " btime 1\n"] {
            assert_eq!(
                parse_boot_time_impl(data.as_bytes()),
                None,
                "parse_boot_time({data:?})"
            );
        }
    }

    #[test]
    fn socket_inode() {
        let tests = [
            ("socket:[1234567]", Some(1_234_567)),
            ("socket:[0]", None),
            ("socket:[]", None),
            ("socket:[12x]", None),
            ("pipe:[123]", None),
            ("/dev/null", None),
            ("", None),
        ];

        for (target, want) in tests {
            assert_eq!(socket_inode_impl(target), want, "socket_inode({target:?})");
        }
    }

    #[test]
    fn pid_of() {
        let tests = [
            ("1", Some(1)),
            ("4242", Some(4242)),
            ("0", None),
            ("", None),
            ("net", None),
            ("12a", None),
            ("1_000", None),
            (" 42", None),
            ("99999999999999999999", None),
        ];

        for (name, want) in tests {
            assert_eq!(pid_of_impl(name), want, "pid_of({name:?})");
        }
    }

    #[test]
    fn owner_pids() {
        let sockets = [
            Socket {
                pid: 4343,
                ..Default::default()
            },
            Socket::default(),
            Socket {
                pid: 4242,
                ..Default::default()
            },
            Socket {
                pid: 4343,
                ..Default::default()
            },
            Socket {
                pid: -1,
                ..Default::default()
            },
        ];

        assert_eq!(owner_pids_impl(&sockets), vec![4242, 4343]);
        assert!(owner_pids_impl(&[]).is_empty());
    }

    #[test]
    fn user_cache_caches_hits_and_misses() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let cache = UserCache::with_lookup(Box::new(move |id| {
            counter.fetch_add(1, Ordering::SeqCst);
            if id == "0" {
                Some("root".to_string())
            } else {
                None
            }
        }));

        assert_eq!(cache.name(0), "root");
        assert_eq!(cache.name(0), "root");
        assert_eq!(calls.load(Ordering::SeqCst), 1, "lookups de name(0)");

        assert_eq!(cache.name(4000), "4000");
        assert_eq!(cache.name(4000), "4000");
        assert_eq!(calls.load(Ordering::SeqCst), 2, "lookups de name(4000)");
    }

    #[test]
    fn user_cache_stops_at_the_limit() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let cache = UserCache::with_lookup(Box::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            None
        }));

        for uid in 1..=(MAX_USER_LOOKUPS as u32 + 10) {
            assert_eq!(cache.name(uid), uid.to_string(), "name({uid})");
        }

        assert_eq!(calls.load(Ordering::SeqCst), MAX_USER_LOOKUPS);

        let entries = cache.entries.lock().expect("mutex de entradas").len();
        assert_eq!(entries, MAX_USER_LOOKUPS);

        let before = calls.load(Ordering::SeqCst);
        assert_eq!(cache.name(900_000), "900000");
        assert_eq!(
            calls.load(Ordering::SeqCst),
            before,
            "una caché llena no consulta"
        );
    }

    #[test]
    fn user_cache_none_falls_back() {
        assert_eq!(UserCache::without_lookup().name(1000), "1000");
    }

    #[test]
    fn clip() {
        let tests = [
            ("", 8, ""),
            ("abc", 8, "abc"),
            ("abcdef", 3, "abc"),
            ("héllo", 2, "h"),
            ("héllo", 3, "hé"),
            ("abc", 0, "abc"),
        ];

        for (value, limit, want) in tests {
            assert_eq!(clip_impl(value, limit), want, "clip({value:?}, {limit})");
        }
    }

    #[test]
    fn read_process_without_files() {
        let root = tempfile::tempdir().expect("tempdir");
        let boot = Some(UNIX_EPOCH + Duration::from_secs(1_700_000_000));
        let process = read_process(root.path(), 4242, boot, &UserCache::without_lookup());

        assert_eq!(process.pid, 4242);
        assert_eq!(
            (
                process.name.as_str(),
                process.cmdline.as_str(),
                process.user.as_str()
            ),
            ("", "", "")
        );
        assert_eq!((process.rss, process.threads, process.ppid), (0, 0, 0));
        assert_eq!(process.start_ticks, 0);
        assert!(process.started_at.is_none());
    }

    #[test]
    fn read_process_without_boot_time() {
        let root = tempfile::tempdir().expect("tempdir");
        write_fixture(root.path(), "4242/stat", &stat_file(4242, "job", 500));

        let process = read_process(root.path(), 4242, None, &UserCache::without_lookup());

        assert!(process.started_at.is_none());
        assert_eq!(process.start_ticks, 500);
    }

    #[test]
    fn parse_status_fuzz_seeds() {
        let seeds: [&[u8]; 3] = [
            b"Name:\tnginx\nPPid:\t1\nUid:\t1000\t1000\t1000\t1000\nVmRSS:\t  1024 kB\nThreads:\t4\n",
            b"",
            b"Name:\x1b]52;c;SGVsbG8=\x07\n",
        ];

        for data in seeds {
            let _ = parse_status_impl(data);
        }
    }

    #[test]
    fn parse_cmdline_fuzz_seeds() {
        let seeds: [&[u8]; 3] = [b"sleep\x000--daemon\x00", b"", b"\x1b[2J\x00arg\x00"];

        for data in seeds {
            let _ = parse_cmdline_impl(data);
        }
    }

    #[test]
    fn parse_start_time_fuzz_seeds() {
        let open = format!("1 (x) S {}", "0 ".repeat(25));
        let odd = format!("1 (odd ) name) S {}", "7 ".repeat(25));
        let seeds: [&[u8]; 3] = [open.as_bytes(), b"", odd.as_bytes()];

        for data in seeds {
            let _ = parse_start_time_impl(data);
        }
    }

    #[test]
    fn parse_boot_time_fuzz_seeds() {
        let seeds: [&[u8]; 3] = [
            b"cpu 1 2 3 4\nbtime 1700000000\n",
            b"",
            b"btime no-es-numero\n",
        ];

        for data in seeds {
            let _ = parse_boot_time_impl(data);
        }
    }
}
