#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Primer byte: protocolo (0 tcp, 1 tcp6, 2 udp, 3 udp6); el resto es la tabla.
    let (protocol, table) = match data.split_first() {
        Some((protocol, rest)) => (*protocol, rest),
        None => (0, data),
    };
    let sockets = portview_core::fuzz::fuzz_parse_net(table, protocol);
    assert!(sockets <= 64, "parse_net_file returned {sockets} sockets");
});
