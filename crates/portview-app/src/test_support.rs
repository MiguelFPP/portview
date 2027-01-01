//! Utilidades de tests compartidas: directorios temporales y helpers de `App`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use portview_core::config::Config;
use portview_core::domain::Snapshot;
use portview_core::keymap::Registry;
use portview_core::ports::MonitorService;

use crate::app::{App, Effect, Message};
use crate::cli::LaunchContext;
use crate::components::porttable::SnapshotOutcome;
use crate::components::porttable::test_support::run_task;
use crate::composition;
use crate::theme;

static NEXT: AtomicU64 = AtomicU64::new(0);

pub struct TempDir {
    path: PathBuf,
}

pub fn temp_dir() -> TempDir {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "portview-test-{}-{nonce}-{seq}",
        std::process::id()
    ));
    fs::create_dir_all(&path).expect("crear directorio temporal de test");
    TempDir { path }
}

impl TempDir {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn join(&self, rel: &str) -> PathBuf {
        self.path.join(rel)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn launch_context(config: Config) -> LaunchContext {
    let overrides: BTreeMap<String, Vec<String>> = config.keys.clone().unwrap_or_default();
    let keys = Registry::default()
        .apply(&overrides)
        .expect("aplicar overrides de test");
    let resolved = theme::theme_by_name(&config.theme).unwrap_or_else(theme::default_theme);
    LaunchContext {
        config,
        keys,
        theme: resolved,
    }
}

pub fn app_with(monitor: Option<Arc<dyn MonitorService>>, config: Config) -> App {
    composition::build_app(launch_context(config), monitor)
}

pub fn apply_snapshot(app: &mut App, snapshot: Snapshot) {
    let effects = app.update(Message::Snapshot(SnapshotOutcome {
        seq: 0,
        result: Ok(snapshot),
        timed_out: false,
    }));
    assert!(
        effects.is_empty(),
        "snapshot no debe emitir efectos: {effects:?}"
    );
}

pub fn run_effects(app: &App, effects: Vec<Effect>) -> Vec<Message> {
    let mut messages = Vec::new();
    for effect in effects {
        if matches!(effect, Effect::ToastExpire { .. }) {
            continue;
        }
        messages.extend(run_task(app.task_for_effect(effect)));
    }
    messages
}

pub fn apply_messages(app: &mut App, messages: Vec<Message>) -> Vec<Effect> {
    let mut effects = Vec::new();
    for message in messages {
        effects.extend(app.update(message));
    }
    effects
}
