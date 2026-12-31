//! Límites duros que el adaptador aplica antes de devolver datos a la UI.

pub const MAX_SOCKETS: usize = 8192;
pub const MAX_PROCESSES: usize = 8192;
pub const MAX_FD_LINKS_PER_PROCESS: usize = 4096;
pub const MAX_CMDLINE_BYTES: usize = 4096;
pub const MAX_PROCESS_NAME_BYTES: usize = 256;
pub const MAX_USER_LOOKUPS: usize = 512;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_match_contract() {
        let limits = [
            ("MAX_SOCKETS", MAX_SOCKETS, 8192),
            ("MAX_PROCESSES", MAX_PROCESSES, 8192),
            ("MAX_FD_LINKS_PER_PROCESS", MAX_FD_LINKS_PER_PROCESS, 4096),
            ("MAX_CMDLINE_BYTES", MAX_CMDLINE_BYTES, 4096),
            ("MAX_PROCESS_NAME_BYTES", MAX_PROCESS_NAME_BYTES, 256),
            ("MAX_USER_LOOKUPS", MAX_USER_LOOKUPS, 512),
        ];
        for (name, got, want) in limits {
            assert_eq!(got, want, "{name}");
        }
    }
}
