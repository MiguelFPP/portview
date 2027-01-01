//! Wrappers públicos mínimos para los harnesses de `cargo-fuzz` en `fuzz/`.
//!
//! No forman parte de la API estable de la aplicación: ejercitan los parsers
//! internos con bytes arbitrarios y devuelven solo tipos primitivos, `String`
//! o `bool`. Las entradas se acotan a los mismos topes que usa el adaptador y
//! ninguna función entra en pánico con datos arbitrarios.

use std::path::Path;

use crate::adapters::procfs::processes::{
    MAX_STAT_BYTES, MAX_STATUS_BYTES, parse_boot_time, parse_cmdline, parse_start_time,
    parse_status,
};
use crate::adapters::procfs::sockets::{MAX_NET_TABLE_BYTES, parse_net_file};
use crate::config::file::{MAX_CONFIG_BYTES, decode_file};
use crate::domain::Protocol;
use crate::domain::limits::MAX_CMDLINE_BYTES;

const MAX_FUZZ_SOCKETS: usize = 64;

fn capped(data: &[u8], limit: usize) -> &[u8] {
    &data[..data.len().min(limit)]
}

/// Decodifica una tabla `/proc/net` con el protocolo seleccionado por
/// `protocol_index` (`0` tcp, `1` tcp6, `2` udp, `3` udp6) y devuelve cuántos
/// sockets válidos encontró (máximo 64).
pub fn fuzz_parse_net(data: &[u8], protocol_index: u8) -> usize {
    let protocol = match protocol_index % 4 {
        0 => Protocol::Tcp,
        1 => Protocol::Tcp6,
        2 => Protocol::Udp,
        _ => Protocol::Udp6,
    };
    parse_net_file(
        capped(data, MAX_NET_TABLE_BYTES),
        protocol,
        MAX_FUZZ_SOCKETS,
    )
    .0
    .len()
}

/// Decodifica `/proc/<pid>/status` y devuelve
/// `(name, ppid, uid, has_uid, rss, threads)`.
pub fn fuzz_parse_status(data: &[u8]) -> (String, i32, u32, bool, u64, u32) {
    let stats = parse_status(capped(data, MAX_STATUS_BYTES));
    (
        stats.name,
        stats.ppid,
        stats.uid,
        stats.has_uid,
        stats.rss,
        stats.threads,
    )
}

/// Decodifica `/proc/<pid>/cmdline` y devuelve los argumentos unidos por espacios.
pub fn fuzz_parse_cmdline(data: &[u8]) -> String {
    parse_cmdline(capped(data, MAX_CMDLINE_BYTES))
}

/// Indica si `/proc/<pid>/stat` contiene un campo 22 (`starttime`) válido.
pub fn fuzz_parse_start_time(data: &[u8]) -> bool {
    parse_start_time(capped(data, MAX_STAT_BYTES)).is_some()
}

/// Indica si `/proc/stat` contiene una línea `btime <segundos>` válida.
pub fn fuzz_parse_boot_time(data: &[u8]) -> bool {
    parse_boot_time(capped(data, MAX_STAT_BYTES)).is_some()
}

/// Indica si `data` es un objeto JSON de configuración válido según
/// `decode_file` (claves conocidas, sin datos extra).
pub fn fuzz_decode_config(data: &[u8]) -> bool {
    decode_file(capped(data, MAX_CONFIG_BYTES), Path::new("fuzz")).is_ok()
}
