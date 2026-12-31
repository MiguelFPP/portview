//! Puertos que la UI consume; los adaptadores los implementan.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::domain::{Error, ProcessRef, Signal, Snapshot};

/// Señal de cancelación cooperativa compartida entre clones.
#[derive(Clone, Debug, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn check(&self) -> Result<(), MonitorError> {
        if self.is_cancelled() {
            Err(MonitorError::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// Error de una operación del monitor: dominio, cancelación o fallo del adaptador.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MonitorError {
    #[error(transparent)]
    Domain(Error),
    #[error("cancelado")]
    Cancelled,
    #[error("sistema no soportado: {platform}")]
    Unsupported { platform: &'static str },
    #[error("procfs: Kill: pid {pid}: {detail}")]
    Signal {
        pid: i32,
        errno: i32,
        detail: String,
    },
}

impl From<Error> for MonitorError {
    fn from(error: Error) -> Self {
        MonitorError::Domain(error)
    }
}

impl MonitorError {
    pub fn domain(&self) -> Option<Error> {
        match self {
            MonitorError::Domain(error) => Some(*error),
            MonitorError::Unsupported { .. } => Some(Error::Unsupported),
            MonitorError::Cancelled | MonitorError::Signal { .. } => None,
        }
    }
}

pub trait MonitorService: Send + Sync {
    fn snapshot(&self, cancel: &CancelToken) -> Result<Snapshot, MonitorError>;
    fn kill(
        &self,
        cancel: &CancelToken,
        target: ProcessRef,
        signal: Signal,
    ) -> Result<(), MonitorError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Error;

    #[test]
    fn cancel_token_starts_active_and_shares_cancellation() {
        let token = CancelToken::new();
        assert!(!token.is_cancelled());
        assert_eq!(token.check(), Ok(()));

        let clone = token.clone();
        clone.cancel();
        assert!(token.is_cancelled());
        assert_eq!(token.check(), Err(MonitorError::Cancelled));
        assert_eq!(clone.check(), Err(MonitorError::Cancelled));

        token.cancel();
        assert!(clone.is_cancelled());
    }

    #[test]
    fn monitor_error_cancelled_displays_cancelado() {
        assert_eq!(MonitorError::Cancelled.to_string(), "cancelado");
    }

    #[test]
    fn monitor_error_from_domain_is_transparent() {
        let error = Error::PermissionDenied;
        let monitor = MonitorError::from(error);
        assert_eq!(monitor, MonitorError::Domain(error));
        assert_eq!(monitor.to_string(), error.to_string());
    }

    #[test]
    fn cancel_token_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<CancelToken>();
    }

    #[test]
    fn monitor_error_unsupported_keeps_platform_and_domain() {
        let error = MonitorError::Unsupported { platform: "macos" };
        assert_eq!(error.to_string(), "sistema no soportado: macos");
        assert_eq!(error.domain(), Some(Error::Unsupported));
    }

    #[test]
    fn monitor_error_signal_keeps_errno_and_context() {
        let error = MonitorError::Signal {
            pid: 4242,
            errno: 22,
            detail: "EINVAL: Invalid argument".into(),
        };
        assert_eq!(
            error.to_string(),
            "procfs: Kill: pid 4242: EINVAL: Invalid argument"
        );
        assert_eq!(error.domain(), None);

        match error {
            MonitorError::Signal { pid, errno, detail } => {
                assert_eq!(pid, 4242);
                assert_eq!(errno, 22);
                assert_eq!(detail, "EINVAL: Invalid argument");
            }
            other => panic!("variante inesperada: {other:?}"),
        }
    }

    #[test]
    fn monitor_error_domain_classifies_variants() {
        let errors = [
            Error::InvalidArgument,
            Error::NotFound,
            Error::PermissionDenied,
            Error::Unavailable,
            Error::Unsupported,
            Error::ProcessProtected,
            Error::ProcessChanged,
            Error::TooLarge,
        ];
        for error in errors {
            assert_eq!(MonitorError::from(error), MonitorError::Domain(error));
            assert_eq!(MonitorError::Domain(error).domain(), Some(error));
        }

        assert_eq!(
            MonitorError::Unsupported { platform: "linux" }.domain(),
            Some(Error::Unsupported)
        );
        assert_eq!(MonitorError::Cancelled.domain(), None);
        assert_eq!(
            MonitorError::Signal {
                pid: 4242,
                errno: 22,
                detail: "EINVAL: Invalid argument".into(),
            }
            .domain(),
            None
        );
    }
}
