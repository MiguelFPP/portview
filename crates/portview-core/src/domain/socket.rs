use std::fmt;

/// Familia de transporte de un socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Protocol {
    #[default]
    Tcp,
    Tcp6,
    Udp,
    Udp6,
}

impl Protocol {
    pub fn is_udp(self) -> bool {
        matches!(self, Protocol::Udp | Protocol::Udp6)
    }
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Protocol::Tcp => "tcp",
            Protocol::Tcp6 => "tcp6",
            Protocol::Udp => "udp",
            Protocol::Udp6 => "udp6",
        })
    }
}

/// Estado del socket en el kernel; UDP 07 se reporta como `Listen`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SocketState {
    #[default]
    Unknown = 0,
    Established = 1,
    SynSent = 2,
    SynRecv = 3,
    FinWait1 = 4,
    FinWait2 = 5,
    TimeWait = 6,
    Close = 7,
    CloseWait = 8,
    LastAck = 9,
    Listen = 10,
    Closing = 11,
    NewSynRecv = 12,
}

impl fmt::Display for SocketState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SocketState::Unknown => "unknown",
            SocketState::Established => "established",
            SocketState::SynSent => "syn_sent",
            SocketState::SynRecv => "syn_recv",
            SocketState::FinWait1 => "fin_wait1",
            SocketState::FinWait2 => "fin_wait2",
            SocketState::TimeWait => "time_wait",
            SocketState::Close => "close",
            SocketState::CloseWait => "close_wait",
            SocketState::LastAck => "last_ack",
            SocketState::Listen => "listen",
            SocketState::Closing => "closing",
            SocketState::NewSynRecv => "new_syn_recv",
        })
    }
}

/// Dirección y puerto de un extremo del socket.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Endpoint {
    pub addr: String,
    pub port: u16,
}

impl Endpoint {
    pub fn is_wildcard(&self) -> bool {
        matches!(self.addr.as_str(), "" | "0.0.0.0" | "::")
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_wildcard() {
            write!(f, "*:{}", self.port)
        } else if self.addr.contains(':') {
            write!(f, "[{}]:{}", self.addr, self.port)
        } else {
            write!(f, "{}:{}", self.addr, self.port)
        }
    }
}

/// Una fila de `/proc/net`: un extremo de transporte del kernel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Socket {
    pub protocol: Protocol,
    pub local: Endpoint,
    pub remote: Endpoint,
    pub state: SocketState,
    pub uid: u32,
    pub inode: u64,
    /// Cero cuando no se pudo resolver el dueño.
    pub pid: i32,
}

impl Socket {
    /// Identidad estable que conserva la selección entre refrescos.
    pub fn id(&self) -> String {
        if self.inode != 0 {
            format!("{}:{}", self.protocol, self.inode)
        } else {
            format!(
                "{}:{}:{}:{}",
                self.protocol, self.local, self.remote, self.state
            )
        }
    }

    pub fn is_listening(&self) -> bool {
        self.state == SocketState::Listen
    }

    pub fn has_peer(&self) -> bool {
        self.remote.port != 0 && !self.remote.is_wildcard()
    }

    pub fn attributed(&self) -> bool {
        self.pid > 0
    }

    pub fn in_scope(&self, scope: Scope) -> bool {
        match scope {
            Scope::Listen => self.is_listening(),
            Scope::Connected => !self.is_listening() && self.has_peer(),
            Scope::All => true,
        }
    }
}

/// Filtro de actividad de la lista de sockets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    All,
    Listen,
    Connected,
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Scope::All => "all",
            Scope::Listen => "listen",
            Scope::Connected => "connected",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_string() {
        let cases = [
            (Protocol::Tcp, "tcp"),
            (Protocol::Tcp6, "tcp6"),
            (Protocol::Udp, "udp"),
            (Protocol::Udp6, "udp6"),
        ];
        for (protocol, want) in cases {
            assert_eq!(protocol.to_string(), want, "Protocol({protocol:?})");
        }
    }

    #[test]
    fn protocol_is_udp() {
        assert!(Protocol::Udp.is_udp() && Protocol::Udp6.is_udp());
        assert!(!Protocol::Tcp.is_udp() && !Protocol::Tcp6.is_udp());
    }

    #[test]
    fn socket_state_string() {
        let cases = [
            (SocketState::Unknown, "unknown"),
            (SocketState::Established, "established"),
            (SocketState::SynSent, "syn_sent"),
            (SocketState::SynRecv, "syn_recv"),
            (SocketState::FinWait1, "fin_wait1"),
            (SocketState::FinWait2, "fin_wait2"),
            (SocketState::TimeWait, "time_wait"),
            (SocketState::Close, "close"),
            (SocketState::CloseWait, "close_wait"),
            (SocketState::LastAck, "last_ack"),
            (SocketState::Listen, "listen"),
            (SocketState::Closing, "closing"),
            (SocketState::NewSynRecv, "new_syn_recv"),
        ];
        for (state, want) in cases {
            assert_eq!(state.to_string(), want, "SocketState({state:?})");
        }
    }

    #[test]
    fn endpoint_string() {
        let cases = [
            (
                Endpoint {
                    addr: "127.0.0.1".into(),
                    port: 3000,
                },
                "127.0.0.1:3000",
            ),
            (
                Endpoint {
                    addr: "0.0.0.0".into(),
                    port: 8080,
                },
                "*:8080",
            ),
            (
                Endpoint {
                    addr: "::".into(),
                    port: 5432,
                },
                "*:5432",
            ),
            (Endpoint::default(), "*:0"),
            (
                Endpoint {
                    addr: "::1".into(),
                    port: 8000,
                },
                "[::1]:8000",
            ),
        ];
        for (endpoint, want) in cases {
            assert_eq!(endpoint.to_string(), want, "Endpoint({endpoint:?})");
        }
    }

    #[test]
    fn endpoint_is_wildcard() {
        let wildcards = [
            Endpoint {
                addr: String::new(),
                port: 0,
            },
            Endpoint {
                addr: "0.0.0.0".into(),
                port: 0,
            },
            Endpoint {
                addr: "::".into(),
                port: 0,
            },
        ];
        for endpoint in wildcards {
            assert!(endpoint.is_wildcard(), "{endpoint:?} must be a wildcard");
        }
        let specific = [
            Endpoint {
                addr: "127.0.0.1".into(),
                port: 0,
            },
            Endpoint {
                addr: "::1".into(),
                port: 0,
            },
        ];
        for endpoint in specific {
            assert!(!endpoint.is_wildcard(), "{endpoint:?} must not be wildcard");
        }
    }

    #[test]
    fn socket_id_prefers_inode() {
        let socket = Socket {
            protocol: Protocol::Tcp,
            inode: 42,
            ..Default::default()
        };
        assert_eq!(socket.id(), "tcp:42");

        // Sin inodo el socket conserva una identidad estable entre refrescos.
        let anonymous = Socket {
            protocol: Protocol::Udp6,
            local: Endpoint {
                addr: "::".into(),
                port: 5353,
            },
            remote: Endpoint {
                addr: "::1".into(),
                port: 6000,
            },
            state: SocketState::Established,
            ..Default::default()
        };
        assert_eq!(anonymous.id(), "udp6:*:5353:[::1]:6000:established");
    }

    #[test]
    fn socket_in_scope() {
        let listen = Socket {
            state: SocketState::Listen,
            pid: 10,
            ..Default::default()
        };
        let established = Socket {
            state: SocketState::Established,
            remote: Endpoint {
                addr: "10.0.0.1".into(),
                port: 443,
            },
            ..Default::default()
        };
        let bound_udp = Socket {
            protocol: Protocol::Udp,
            state: SocketState::Listen,
            ..Default::default()
        };

        let cases = [
            ("listen in listen", &listen, Scope::Listen, true),
            ("listen in connected", &listen, Scope::Connected, false),
            ("established in listen", &established, Scope::Listen, false),
            (
                "established in connected",
                &established,
                Scope::Connected,
                true,
            ),
            ("udp bound in listen", &bound_udp, Scope::Listen, true),
            ("all matches listen", &listen, Scope::All, true),
            ("all matches established", &established, Scope::All, true),
        ];
        for (name, socket, scope, want) in cases {
            assert_eq!(socket.in_scope(scope), want, "{name}: in_scope({scope})");
        }
    }

    #[test]
    fn socket_attributed() {
        assert!(!Socket::default().attributed());
        let attributed = Socket {
            pid: 7,
            ..Default::default()
        };
        assert!(attributed.attributed());
    }
}
