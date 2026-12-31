//! Decodificación de las tablas `/proc/net/{tcp,tcp6,udp,udp6}`.

// 0.1.3 conectará estas funciones con el servicio Linux.
#![allow(dead_code)]

use std::net::{Ipv4Addr, Ipv6Addr};

use crate::domain::{Endpoint, Protocol, Socket, SocketState};

/// Columnas mínimas de una fila de `/proc/net`.
pub(super) const NET_LINE_FIELDS: usize = 10;
pub(super) const MAX_NET_TABLE_BYTES: usize = 4 * 1024 * 1024;
/// Estados UDP documentados por el kernel: conectado (01) y ligado (07).
pub(super) const UDP_CONNECTED: u8 = 0x01;
pub(super) const UDP_BOUND: u8 = 0x07;

/// Decodifica una tabla `/proc/net` saltando la cabecera y las filas malformadas.
/// Conserva como máximo `limit` sockets y avisa si descartó filas por el tope.
pub(super) fn parse_net_file(data: &[u8], protocol: Protocol, limit: usize) -> (Vec<Socket>, bool) {
    let mut sockets = Vec::new();

    for raw in data.split(|&byte| byte == b'\n').skip(1) {
        let line = String::from_utf8_lossy(raw);
        let fields: Vec<&str> = line.split_whitespace().collect();
        let Some(socket) = parse_net_line(&fields, protocol) else {
            continue;
        };

        if sockets.len() >= limit {
            return (sockets, true);
        }
        sockets.push(socket);
    }

    (sockets, false)
}

/// Convierte una fila de tabla en un socket; `None` para filas indecodificables.
pub(super) fn parse_net_line(fields: &[&str], protocol: Protocol) -> Option<Socket> {
    if fields.len() < NET_LINE_FIELDS {
        return None;
    }

    let local = decode_endpoint(fields[1], protocol)?;
    let remote = decode_endpoint(fields[2], protocol)?;
    let code = u8::from_str_radix(fields[3], 16).ok()?;
    let uid = fields[7].parse::<u32>().ok()?;
    let inode = fields[9].parse::<u64>().ok()?;

    Some(Socket {
        protocol,
        local,
        remote,
        state: state_of(protocol, code),
        uid,
        inode,
        pid: 0,
    })
}

/// Decodifica `HHHHHHHH:PPPP`, la forma hex de dirección y puerto del kernel.
pub(super) fn decode_endpoint(raw: &str, protocol: Protocol) -> Option<Endpoint> {
    let (host, port_text) = raw.split_once(':')?;
    let port = u16::from_str_radix(port_text, 16).ok()?;
    let addr = decode_address(host, protocol)?;
    Some(Endpoint { addr, port })
}

/// Deshace el byte order del kernel: IPv4 invierte 4 bytes y cada palabra de 4 bytes de IPv6.
pub(super) fn decode_address(host: &str, protocol: Protocol) -> Option<String> {
    let mut bytes = decode_hex(host)?;

    match protocol {
        Protocol::Tcp6 | Protocol::Udp6 => {
            if bytes.len() != 16 {
                return None;
            }
            for word in bytes.as_chunks_mut::<4>().0 {
                word.reverse();
            }
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&bytes);
            let addr = Ipv6Addr::from(octets);
            Some(match addr.to_ipv4_mapped() {
                Some(v4) => v4.to_string(),
                None => addr.to_string(),
            })
        }
        Protocol::Tcp | Protocol::Udp => {
            if bytes.len() != 4 {
                return None;
            }
            bytes.reverse();
            let octets = [bytes[0], bytes[1], bytes[2], bytes[3]];
            Some(Ipv4Addr::from(octets).to_string())
        }
    }
}

/// Mapea el código de estado del kernel al estado del dominio; UDP reutiliza dos códigos.
pub(super) fn state_of(protocol: Protocol, code: u8) -> SocketState {
    if protocol.is_udp() {
        match code {
            UDP_BOUND => return SocketState::Listen,
            UDP_CONNECTED => return SocketState::Established,
            _ => {}
        }
    }

    match code {
        0x01 => SocketState::Established,
        0x02 => SocketState::SynSent,
        0x03 => SocketState::SynRecv,
        0x04 => SocketState::FinWait1,
        0x05 => SocketState::FinWait2,
        0x06 => SocketState::TimeWait,
        0x07 => SocketState::Close,
        0x08 => SocketState::CloseWait,
        0x09 => SocketState::LastAck,
        0x0A => SocketState::Listen,
        0x0B => SocketState::Closing,
        0x0C => SocketState::NewSynRecv,
        _ => SocketState::Unknown,
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_hex(raw: &str) -> Option<Vec<u8>> {
    let bytes = raw.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let high = hex_nibble(pair[0])?;
        let low = hex_nibble(pair[1])?;
        out.push((high << 4) | low);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::decode_endpoint as decode_endpoint_impl;
    use super::parse_net_file as parse_net_file_impl;
    use super::parse_net_line as parse_net_line_impl;
    use super::state_of as state_of_impl;
    use super::*;
    use crate::adapters::procfs::test_support::{net_header, net_row};
    use crate::domain::limits::MAX_SOCKETS;

    #[test]
    fn decode_endpoint() {
        let cases = [
            (
                "ipv4 wildcard",
                "00000000:0050",
                Protocol::Tcp,
                Endpoint {
                    addr: "0.0.0.0".into(),
                    port: 80,
                },
            ),
            (
                "ipv4 loopback",
                "0100007F:0016",
                Protocol::Tcp,
                Endpoint {
                    addr: "127.0.0.1".into(),
                    port: 22,
                },
            ),
            (
                "ipv4 udp",
                "0100007F:1F90",
                Protocol::Udp,
                Endpoint {
                    addr: "127.0.0.1".into(),
                    port: 8080,
                },
            ),
            (
                "ipv6 wildcard",
                "00000000000000000000000000000000:0050",
                Protocol::Tcp6,
                Endpoint {
                    addr: "::".into(),
                    port: 80,
                },
            ),
            (
                "ipv6 loopback",
                "00000000000000000000000001000000:0016",
                Protocol::Tcp6,
                Endpoint {
                    addr: "::1".into(),
                    port: 22,
                },
            ),
            (
                "ipv6 global",
                "B80D0120000000000000000001000000:14E9",
                Protocol::Udp6,
                Endpoint {
                    addr: "2001:db8::1".into(),
                    port: 5353,
                },
            ),
            (
                "ipv6 mapped renders as ipv4",
                "0000000000000000FFFF000004030201:0050",
                Protocol::Tcp6,
                Endpoint {
                    addr: "1.2.3.4".into(),
                    port: 80,
                },
            ),
        ];

        for (name, raw, protocol, want) in cases {
            let got = decode_endpoint_impl(raw, protocol);
            assert_eq!(got, Some(want), "decode_endpoint({raw:?}) [{name}]");
        }
    }

    #[test]
    fn decode_endpoint_rejects_malformed() {
        let cases = [
            ("empty", "", Protocol::Tcp),
            ("no port", "0100007F", Protocol::Tcp),
            ("empty port", "0100007F:", Protocol::Tcp),
            ("port not hex", "0100007F:XYZW", Protocol::Tcp),
            ("port overflow", "0100007F:10000", Protocol::Tcp),
            ("address not hex", "ZZZZZZZZ:0016", Protocol::Tcp),
            ("address too short", "01007F:0016", Protocol::Tcp),
            (
                "ipv6 address in a v4 table",
                "00000000000000000000000000000000:0050",
                Protocol::Tcp,
            ),
            (
                "ipv4 address in a v6 table",
                "0100007F:0016",
                Protocol::Tcp6,
            ),
        ];

        for (name, raw, protocol) in cases {
            assert!(
                decode_endpoint_impl(raw, protocol).is_none(),
                "decode_endpoint({raw:?}) [{name}] must be None"
            );
        }
    }

    #[test]
    fn state_of() {
        let cases = [
            (0x01, Protocol::Tcp, SocketState::Established),
            (0x02, Protocol::Tcp, SocketState::SynSent),
            (0x03, Protocol::Tcp, SocketState::SynRecv),
            (0x04, Protocol::Tcp, SocketState::FinWait1),
            (0x05, Protocol::Tcp, SocketState::FinWait2),
            (0x06, Protocol::Tcp, SocketState::TimeWait),
            (0x07, Protocol::Tcp, SocketState::Close),
            (0x08, Protocol::Tcp, SocketState::CloseWait),
            (0x09, Protocol::Tcp, SocketState::LastAck),
            (0x0A, Protocol::Tcp6, SocketState::Listen),
            (0x0B, Protocol::Tcp, SocketState::Closing),
            (0x0C, Protocol::Tcp, SocketState::NewSynRecv),
            (0x00, Protocol::Tcp, SocketState::Unknown),
            (0x0D, Protocol::Tcp, SocketState::Unknown),
            (0xFF, Protocol::Tcp, SocketState::Unknown),
            (0x07, Protocol::Udp, SocketState::Listen),
            (0x07, Protocol::Udp6, SocketState::Listen),
            (0x01, Protocol::Udp, SocketState::Established),
            (0x06, Protocol::Udp, SocketState::TimeWait),
        ];

        for (code, protocol, want) in cases {
            assert_eq!(
                state_of_impl(protocol, code),
                want,
                "state_of({protocol}, {code:#04x})"
            );
        }
    }

    #[test]
    fn parse_net_line() {
        let line = "  17: 0100007F:1F90 0100007F:C350 01 00000000:00000000 02:00000E20 00000000  1000        0 1234567 2 0000000000000000 20 4 30 10 -1";
        let fields: Vec<&str> = line.split_whitespace().collect();

        let got = parse_net_line_impl(&fields, Protocol::Tcp).expect("parse_net_line()");
        let want = Socket {
            protocol: Protocol::Tcp,
            local: Endpoint {
                addr: "127.0.0.1".into(),
                port: 8080,
            },
            remote: Endpoint {
                addr: "127.0.0.1".into(),
                port: 50000,
            },
            state: SocketState::Established,
            uid: 1000,
            inode: 1234567,
            pid: 0,
        };
        assert_eq!(got, want);
        assert_eq!(got.pid, 0);
        assert!(
            !got.attributed(),
            "parse_net_line() atribuyó el socket a un pid"
        );
    }

    #[test]
    fn parse_net_line_rejects_short_rows() {
        let header = net_header().trim();
        let rows = [
            header,
            "",
            "   0: 00000000:0016 00000000:0000 0A 00000000:00000000",
            "   0: not-an-endpoint 00000000:0000 0A 00000000:00000000 00:00000000 00000000 0 0 1 2",
            "   0: 00000000:0016 00000000:0000 0A 00000000:00000000 00:00000000 00000000 0 0 not-an-inode",
        ];

        for row in rows {
            let fields: Vec<&str> = row.split_whitespace().collect();
            assert!(
                parse_net_line_impl(&fields, Protocol::Tcp).is_none(),
                "parse_net_line({row:?}) must be None"
            );
        }
    }

    #[test]
    fn parse_net_file() {
        let data = format!(
            "{}{}   this row is malformed\n{}",
            net_header(),
            net_row("00000000:1F90", "00000000:0000", "0A", 0, 300001),
            net_row("0100007F:C350", "0100007F:1F91", "01", 1000, 300002),
        );

        let (sockets, dropped) = parse_net_file_impl(data.as_bytes(), Protocol::Tcp, MAX_SOCKETS);
        assert!(!dropped, "parse_net_file() dropped");
        assert_eq!(sockets.len(), 2);
        assert_eq!((sockets[0].inode, sockets[1].inode), (300001, 300002));

        let (sockets, dropped) = parse_net_file_impl(data.as_bytes(), Protocol::Tcp, 1);
        assert!(dropped, "parse_net_file(limit 1) dropped");
        assert_eq!(sockets.len(), 1);
        assert_eq!(sockets[0].inode, 300001);

        let (sockets, dropped) = parse_net_file_impl(data.as_bytes(), Protocol::Tcp, 2);
        assert!(!dropped, "parse_net_file(limit 2) dropped");
        assert_eq!(sockets.len(), 2);
    }

    #[test]
    fn parse_net_file_empty() {
        for data in ["", net_header(), "\n", "basura"] {
            let (sockets, dropped) =
                parse_net_file_impl(data.as_bytes(), Protocol::Udp, MAX_SOCKETS);
            assert!(
                sockets.is_empty() && !dropped,
                "parse_net_file({data:?}) = {} sockets, dropped {dropped}",
                sockets.len()
            );
        }
    }

    #[test]
    fn parse_net_file_fuzz_seeds_respect_limit() {
        let seed = format!(
            "{}{}",
            net_header(),
            net_row("00000000:1F90", "00000000:0000", "0A", 0, 1)
        );
        let broken = format!("{}   fila rota\n", net_header());
        let seeds: [(&[u8], bool, i32); 3] = [
            (seed.as_bytes(), false, 64),
            (broken.as_bytes(), true, 0),
            (b"", false, -1),
        ];

        for (data, ipv6, limit) in seeds {
            let limit = limit.clamp(0, 1024) as usize;
            let protocol = if ipv6 { Protocol::Tcp6 } else { Protocol::Tcp };
            let (sockets, _) = parse_net_file_impl(data, protocol, limit);
            assert!(
                sockets.len() <= limit,
                "parse_net_file() = {} sockets, limit {limit}",
                sockets.len()
            );
        }
    }
}
