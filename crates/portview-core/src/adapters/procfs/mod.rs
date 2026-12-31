//! Adaptador `procfs`: decodifica tablas `/proc/net` y procesos del host.

pub mod processes;
pub mod sockets;

mod stub;
pub use stub::UnsupportedService;

#[cfg(target_os = "linux")]
pub mod service_linux;

#[cfg(target_os = "linux")]
pub use service_linux::{Service, new};

#[cfg(not(target_os = "linux"))]
pub use stub::{UnsupportedService as Service, new};

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Lee como máximo `limit` bytes de `path` sin abrir el archivo si `limit == 0`.
/// El booleano indica si el archivo era más largo que el límite.
pub(crate) fn read_capped(path: &Path, limit: usize) -> (Vec<u8>, bool, io::Result<()>) {
    if limit == 0 {
        return (Vec::new(), false, Ok(()));
    }

    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) => return (Vec::new(), false, Err(err)),
    };

    let mut data = Vec::new();
    if let Err(err) = file
        .take(limit.saturating_add(1) as u64)
        .read_to_end(&mut data)
    {
        return (Vec::new(), false, Err(err));
    }

    if data.len() > limit {
        data.truncate(limit);
        (data, true, Ok(()))
    } else {
        (data, false, Ok(()))
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::fs;
    use std::path::{Path, PathBuf};

    pub(crate) fn net_header() -> &'static str {
        "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n"
    }

    pub(crate) fn net_row(local: &str, remote: &str, state: &str, uid: u32, inode: u64) -> String {
        format!(
            "   0: {local} {remote} {state} 00000000:00000000 02:00000E20 00000000 {uid}        0 {inode} 2 0000000000000000 20 4 30 10 -1\n"
        )
    }

    pub(crate) fn write_fixture(root: &Path, rel: &str, contents: &str) -> PathBuf {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("crear directorio de fixture");
        }
        fs::write(&path, contents).expect("escribir fixture");
        path
    }

    pub(crate) fn link_fixture(root: &Path, rel: &str, target: &str) -> PathBuf {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("crear directorio de fixture");
        }
        std::os::unix::fs::symlink(target, &path).expect("crear enlace de fixture");
        path
    }

    pub(crate) fn status_file(
        pid: i32,
        name: &str,
        ppid: i32,
        uid: u32,
        rss_kib: u64,
        threads: u32,
    ) -> String {
        format!(
            "Name:\t{name}\nState:\tS (sleeping)\nTgid:\t{pid}\nPid:\t{pid}\nPPid:\t{ppid}\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\nVmRSS:\t   {rss_kib} kB\nThreads:\t{threads}\n"
        )
    }

    pub(crate) fn stat_file(pid: i32, comm: &str, start_ticks: u64) -> String {
        let fields = [
            "S", "1", "4242", "4242", "0", "-1", "4194304", "0", "0", "0", "0", "0", "0", "0",
            "20", "0", "1", "0", "0",
        ];
        format!("{pid} ({comm}) {} {start_ticks}\n", fields.join(" "))
    }
}

#[cfg(test)]
mod read_capped_tests {
    use super::read_capped;
    use super::test_support::write_fixture;

    #[test]
    fn read_capped_truncates_and_flags_cut() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = write_fixture(dir.path(), "table", "0123456789");

        let (data, cut, result) = read_capped(&path, 4);
        assert!(result.is_ok());
        assert_eq!(data, b"0123");
        assert!(cut);

        let (data, cut, result) = read_capped(&path, 10);
        assert!(result.is_ok());
        assert_eq!(data, b"0123456789");
        assert!(!cut);
    }

    #[test]
    fn read_capped_propagates_open_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("missing");

        let (data, cut, result) = read_capped(&missing, 4);
        assert!(result.is_err());
        assert!(data.is_empty());
        assert!(!cut);
    }

    #[test]
    fn read_capped_zero_limit_skips_open() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("missing");

        let (data, cut, result) = read_capped(&missing, 0);
        assert!(result.is_ok());
        assert!(data.is_empty());
        assert!(!cut);
    }
}
