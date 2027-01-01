//! Tareas y efectos Iced: trabajo bloqueante con watchdog y mapeo de errores.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use iced::futures::channel::oneshot;
use iced::task::Task;
use portview_core::config::ConfigError;
use portview_core::domain::{Error, ProcessRef, Signal};
use portview_core::ports::{CancelToken, MonitorError, MonitorService};

use crate::app::{Message, SaveSplit};
use crate::components::porttable::{
    ActionOutcome, Effect, Message as TableMessage, SnapshotOutcome,
};

/// Ejecuta `work` en un hilo nuevo y devuelve su resultado por `Task::perform`.
pub fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Task<Option<T>> {
    let (sender, receiver) = oneshot::channel();
    let _ = std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    Task::perform(async move { receiver.await.ok() }, |value| value)
}

fn run_with_watchdog<T>(
    timeout: Duration,
    work: impl FnOnce(&CancelToken) -> Result<T, MonitorError>,
) -> (Result<T, MonitorError>, bool) {
    let cancel = CancelToken::new();
    let watchdog_cancel = cancel.clone();
    let timed_out = Arc::new(AtomicBool::new(false));
    let flag = timed_out.clone();
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    let _ = std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = done_rx.recv_timeout(timeout) {
            flag.store(true, Ordering::SeqCst);
            watchdog_cancel.cancel();
        }
    });

    let result = work(&cancel);
    let _ = done_tx.send(());
    let timed_out =
        timed_out.load(Ordering::SeqCst) && matches!(&result, Err(MonitorError::Cancelled));
    (result, timed_out)
}

pub fn table_effect_task(
    monitor: Option<Arc<dyn MonitorService>>,
    effect: &Effect,
    snapshot_timeout: Duration,
    action_timeout: Duration,
) -> Task<TableMessage> {
    match effect {
        Effect::LoadSnapshot { seq } => load_snapshot_task(monitor, *seq, snapshot_timeout),
        Effect::Kill {
            seq,
            target,
            name,
            signal,
        } => kill_task(
            monitor,
            *seq,
            *target,
            name.clone(),
            *signal,
            action_timeout,
        ),
    }
}

pub fn load_snapshot_task(
    monitor: Option<Arc<dyn MonitorService>>,
    seq: u64,
    timeout: Duration,
) -> Task<TableMessage> {
    let Some(monitor) = monitor else {
        return Task::done(TableMessage::Snapshot(SnapshotOutcome {
            seq,
            result: Err(MonitorError::Domain(Error::Unavailable)),
            timed_out: false,
        }));
    };
    blocking(move || {
        let (result, timed_out) = run_with_watchdog(timeout, |cancel| monitor.snapshot(cancel));
        SnapshotOutcome {
            seq,
            result,
            timed_out,
        }
    })
    .map(move |value| {
        TableMessage::Snapshot(value.unwrap_or(SnapshotOutcome {
            seq,
            result: Err(MonitorError::Cancelled),
            timed_out: false,
        }))
    })
}

pub fn kill_task(
    monitor: Option<Arc<dyn MonitorService>>,
    seq: u64,
    target: ProcessRef,
    name: String,
    signal: Signal,
    timeout: Duration,
) -> Task<TableMessage> {
    let Some(monitor) = monitor else {
        return Task::done(TableMessage::Action(ActionOutcome {
            seq,
            pid: target.pid,
            name,
            signal,
            result: Err(MonitorError::Domain(Error::Unavailable)),
            timed_out: false,
        }));
    };
    let fallback_name = name.clone();
    blocking(move || {
        let (result, timed_out) =
            run_with_watchdog(timeout, |cancel| monitor.kill(cancel, target, signal));
        ActionOutcome {
            seq,
            pid: target.pid,
            name,
            signal,
            result,
            timed_out,
        }
    })
    .map(move |value| {
        TableMessage::Action(value.unwrap_or(ActionOutcome {
            seq,
            pid: target.pid,
            name: fallback_name.clone(),
            signal,
            result: Err(MonitorError::Cancelled),
            timed_out: false,
        }))
    })
}

pub fn save_split_task(save: SaveSplit, width: i64, collapsed: bool) -> Task<Message> {
    blocking(move || save(width, collapsed)).map(move |value| {
        Message::LayoutSaved(value.unwrap_or_else(|| {
            Err(ConfigError::File(
                "no se pudo guardar la configuración".to_string(),
            ))
        }))
    })
}

pub fn toast_expire_task(seq: u64) -> Task<Message> {
    let (sender, receiver) = oneshot::channel();
    let _ = std::thread::spawn(move || {
        let (_keep, rx) = std::sync::mpsc::channel::<()>();
        let _ = rx.recv_timeout(crate::app::TOAST_TTL);
        let _ = sender.send(());
    });
    Task::perform(
        async move {
            let _ = receiver.await;
        },
        move |()| Message::ToastExpired(seq),
    )
}
