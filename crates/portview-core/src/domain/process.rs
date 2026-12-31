use std::fmt;
use std::time::SystemTime;

/// Un proceso que posee al menos un socket del snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Process {
    pub pid: i32,
    pub ppid: i32,
    pub name: String,
    pub cmdline: String,
    pub user: String,
    pub rss: u64,
    pub threads: u32,
    pub started_at: Option<SystemTime>,
    /// Tiempo de arranque del kernel en ticks; se revalida antes de señalar.
    pub start_ticks: u64,
}

/// Identifica una instancia concreta de proceso (PID + ticks de arranque).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessRef {
    pub pid: i32,
    pub start_ticks: u64,
}

impl Process {
    pub fn process_ref(&self) -> ProcessRef {
        ProcessRef {
            pid: self.pid,
            start_ticks: self.start_ticks,
        }
    }

    /// Nombre del proceso o `pid <PID>` si no hay nombre.
    pub fn label(&self) -> String {
        if self.name.is_empty() {
            format!("pid {}", self.pid)
        } else {
            self.name.clone()
        }
    }
}

/// Señal que el monitor puede enviar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Signal {
    #[default]
    Kill,
    Term,
}

impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Signal::Kill => "KILL",
            Signal::Term => "TERM",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_label() {
        let named = Process {
            name: "node".into(),
            ..Default::default()
        };
        assert_eq!(named.label(), "node");
        let unnamed = Process {
            pid: 9,
            ..Default::default()
        };
        assert_eq!(unnamed.label(), "pid 9");
    }

    #[test]
    fn signal_string() {
        assert_eq!(Signal::Kill.to_string(), "KILL");
        assert_eq!(Signal::Term.to_string(), "TERM");
    }

    #[test]
    fn process_ref() {
        let process = Process {
            pid: 42,
            start_ticks: 1234,
            ..Default::default()
        };
        assert_eq!(
            process.process_ref(),
            ProcessRef {
                pid: 42,
                start_ticks: 1234
            }
        );
    }
}
