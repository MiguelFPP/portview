//! Stub no Linux del adaptador `procfs`.
//!
//! Se compila siempre para que `UnsupportedService` sea importable en cualquier
//! plataforma; `cfg(not(target_os = "linux"))` lo selecciona como `Service` y
//! `new` del módulo `procfs`.

use crate::domain::{ProcessRef, Signal, Snapshot};
use crate::ports::{CancelToken, MonitorError, MonitorService};

#[derive(Debug, Clone, Copy, Default)]
pub struct UnsupportedService;

#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn new(_root: &str) -> Result<UnsupportedService, MonitorError> {
    Ok(UnsupportedService)
}

impl MonitorService for UnsupportedService {
    fn snapshot(&self, _cancel: &CancelToken) -> Result<Snapshot, MonitorError> {
        Err(MonitorError::Unsupported {
            platform: std::env::consts::OS,
        })
    }

    fn kill(
        &self,
        _cancel: &CancelToken,
        _target: ProcessRef,
        _signal: Signal,
    ) -> Result<(), MonitorError> {
        Err(MonitorError::Unsupported {
            platform: std::env::consts::OS,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Error;

    fn unsupported_error() -> MonitorError {
        MonitorError::Unsupported {
            platform: std::env::consts::OS,
        }
    }

    #[test]
    fn new_is_always_ok() {
        assert!(new("").is_ok());
        assert!(new("/ruta/inexistente/portview-procfs").is_ok());
    }

    #[test]
    fn snapshot_reports_unsupported_with_platform() {
        let service = UnsupportedService;
        let fresh = CancelToken::new();
        let canceled = CancelToken::new();
        canceled.cancel();

        for token in [&fresh, &canceled] {
            let error = service.snapshot(token).expect_err("snapshot no soportado");
            assert_eq!(error, unsupported_error());
            assert_eq!(error.domain(), Some(Error::Unsupported));
            assert!(error.to_string().contains(std::env::consts::OS));
        }
    }

    #[test]
    fn kill_reports_unsupported_with_platform() {
        let service = UnsupportedService;
        let fresh = CancelToken::new();
        let canceled = CancelToken::new();
        canceled.cancel();
        let target = ProcessRef {
            pid: 4242,
            start_ticks: 500,
        };

        for token in [&fresh, &canceled] {
            let error = service
                .kill(token, target, Signal::Kill)
                .expect_err("kill no soportado");
            assert_eq!(error, unsupported_error());
            assert_eq!(error.domain(), Some(Error::Unsupported));
            assert!(error.to_string().contains(std::env::consts::OS));
        }
    }

    #[test]
    fn unsupported_service_implements_monitor_service() {
        fn assert_service<T: MonitorService + Send + Sync>() {}
        assert_service::<UnsupportedService>();

        let service = new("").expect("new");
        let dynamic: &dyn MonitorService = &service;
        let error = dynamic
            .snapshot(&CancelToken::new())
            .expect_err("snapshot no soportado");
        assert_eq!(error.domain(), Some(Error::Unsupported));
    }
}
