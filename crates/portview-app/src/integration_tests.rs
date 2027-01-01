//! Tests de integración de 0.1.9: composition root, CLI, modal y overlays.

use std::collections::BTreeMap;
use std::fs;
use std::sync::Arc;
use std::time::SystemTime;

use iced::{Settings, Size};
use iced_test::simulator::Simulator;
use portview_core::config::Config;
use portview_core::domain::{Error, ProcessRef, Protocol, Signal, Snapshot, SocketState};
use portview_core::ports::{CancelToken, MonitorError};

use crate::app::{App, Effect, KeyInput, Message, ModalFocus};
use crate::cli::{self, CliOutcome};
use crate::components::porttable;
use crate::components::porttable::test_support::{FakeMonitor, as_service, two_ports};
use crate::theme;
use crate::view;

use crate::test_support::{
    app_with, apply_messages, apply_snapshot, launch_context, run_effects, temp_dir,
};

fn key(value: &str) -> Message {
    Message::Key(KeyInput::new(value))
}

fn sim(app: &App) -> Simulator<'static, Message> {
    Simulator::with_size(Settings::default(), Size::new(1280.0, 800.0), app.view())
}

fn loaded(monitor: &Arc<FakeMonitor>, snapshot: Snapshot) -> App {
    let mut app = app_with(as_service(monitor), Config::default());
    apply_snapshot(&mut app, snapshot);
    app
}

#[test]
fn integration_boot_shows_loading_and_start_effect() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    let app = app_with(as_service(&monitor), Config::default());
    assert!(app.loading());
    let effects = app.init();
    assert_eq!(
        effects,
        vec![Effect::Table(porttable::Effect::LoadSnapshot { seq: 0 })]
    );
    assert!(
        !iced_test::runtime::futures::subscription::into_recipes(app.subscription()).is_empty()
    );

    let mut ui = sim(&app);
    assert!(ui.find(view::TITLE_LABEL).is_ok());
    assert!(ui.find("cargando…").is_ok());
    assert_eq!(monitor.snapshot_calls(), 0);

    let messages = run_effects(&app, effects);
    assert!(
        matches!(messages.as_slice(), [Message::Snapshot(_)]),
        "{messages:?}"
    );
    assert_eq!(monitor.snapshot_calls(), 1);
}

#[test]
fn integration_snapshot_populates_rows_and_detail_selection() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    let mut app = app_with(as_service(&monitor), Config::default());
    let effects = app.init();
    let messages = run_effects(&app, effects);
    let _ = apply_messages(&mut app, messages);

    assert_eq!(monitor.snapshot_calls(), 1);
    assert_eq!(app.table().rows().len(), 2);
    assert!(!app.loading());
    let (socket, process, _, ok) = app.table().selection();
    assert!(ok);
    assert_eq!(socket.inode, 1);
    assert_eq!(process.pid, 100);
    assert_eq!(app.detail().socket().inode, 1);
    assert!(
        app.detail()
            .lines()
            .iter()
            .any(|line| line.contains("nombre: nginx (pid 100)")),
        "{:?}",
        app.detail().lines()
    );

    let summary = app.status_summary();
    assert!(summary.contains("puertos: 2"), "{summary}");
    let row = porttable::view::row_line(app.table(), 0);
    let mut ui = sim(&app);
    assert!(ui.find(view::TITLE_LABEL).is_ok());
    assert!(ui.find("detalle · socket").is_ok());
    assert!(ui.find(row.as_str()).is_ok());
    assert!(ui.find(summary.as_str()).is_ok());
}

#[test]
fn integration_unavailable_monitor_shows_actionable_state() {
    let dir = temp_dir();
    let missing = dir.join("missing-proc");
    let monitor = crate::composition::open_monitor(&missing.to_string_lossy());
    assert!(monitor.is_none());

    let mut app = app_with(monitor, Config::default());
    let effects = app.init();
    let messages = run_effects(&app, effects);
    let _ = apply_messages(&mut app, messages);

    assert!(matches!(
        app.table().load_err(),
        Some(MonitorError::Domain(Error::Unavailable))
    ));
    assert_eq!(app.table().rows().len(), 0);
    let state = app.table().state_text().expect("estado accionable");
    assert!(state.contains("monitor no disponible"), "{state}");
    assert!(
        state.contains("revisa el acceso a los procesos del sistema"),
        "{state}"
    );
    let mut ui = sim(&app);
    assert!(ui.find(state.as_str()).is_ok());
}

#[test]
fn integration_modal_kill_cancel_never_signals() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    let mut app = loaded(&monitor, two_ports());

    let effects = app.update(key("x"));
    assert!(effects.is_empty());
    assert!(app.modal_visible());
    assert_eq!(app.modal_focus(), ModalFocus::Cancel);
    let prompt = app.pending_signal().expect("modal").prompt.clone();
    assert_eq!(prompt.signal, Signal::Kill);
    assert_eq!(prompt.pid, 100);
    assert_eq!(
        prompt.target,
        ProcessRef {
            pid: 100,
            start_ticks: 5
        }
    );
    assert_eq!(prompt.name, "nginx");

    let mut ui = sim(&app);
    for want in [
        view::MODAL_TITLE,
        "SIGKILL",
        "nginx (pid 100)",
        view::MODAL_WARNING,
        "cancelar",
        "confirmar SIGKILL",
    ] {
        assert!(ui.find(want).is_ok(), "falta {want:?}");
    }
    assert!(ui.find(prompt.socket_text.as_str()).is_ok());

    let effects = app.update(key("esc"));
    assert!(effects.is_empty());
    assert!(!app.modal_visible());

    let effects = app.update(key("x"));
    assert!(effects.is_empty());
    assert!(app.modal_visible());
    let mut ui = sim(&app);
    ui.click("cancelar").expect("click cancelar");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::ModalCancel)),
        "{messages:?}"
    );
    let effects = apply_messages(&mut app, messages);
    assert!(effects.is_empty());
    assert!(!app.modal_visible());
    assert!(monitor.kill_calls().is_empty());
    assert!(!app.table().writing());
}

#[test]
fn integration_modal_confirm_kill_sends_process_ref_and_reloads() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    let mut app = loaded(&monitor, two_ports());
    let _ = app.update(key("x"));
    let prompt = app.pending_signal().expect("modal").prompt.clone();

    let mut ui = sim(&app);
    ui.click("confirmar SIGKILL").expect("click confirmar");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::ModalConfirm)),
        "{messages:?}"
    );
    let effects = apply_messages(&mut app, messages);
    assert!(!app.modal_visible());
    let kill_effect = effects
        .iter()
        .find(|effect| matches!(effect, Effect::Table(porttable::Effect::Kill { .. })))
        .cloned()
        .expect("efecto Kill");
    match &kill_effect {
        Effect::Table(porttable::Effect::Kill {
            target,
            name,
            signal,
            ..
        }) => {
            assert_eq!(*target, prompt.target);
            assert_eq!(target.pid, 100);
            assert_eq!(target.start_ticks, 5);
            assert_eq!(name, "nginx");
            assert_eq!(*signal, Signal::Kill);
        }
        other => panic!("efecto inesperado: {other:?}"),
    }
    assert!(app.table().writing());

    monitor.reset();
    let messages = run_effects(&app, vec![kill_effect]);
    assert!(
        matches!(messages.as_slice(), [Message::Action(_)]),
        "{messages:?}"
    );
    let effects = apply_messages(&mut app, messages);
    let calls = monitor.kill_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].target, prompt.target);
    assert_eq!(calls[0].signal, Signal::Kill);
    assert_eq!(app.table().notice(), "kill -9 enviado a nginx (pid 100)");
    assert!(!app.table().writing());
    let reloads: Vec<Effect> = effects
        .into_iter()
        .filter(|effect| {
            matches!(
                effect,
                Effect::Table(porttable::Effect::LoadSnapshot { .. })
            )
        })
        .collect();
    assert_eq!(reloads.len(), 1, "{reloads:?}");
    let messages = run_effects(&app, reloads);
    let _ = apply_messages(&mut app, messages);
    assert_eq!(monitor.snapshot_calls(), 1);
    assert_eq!(app.table().rows().len(), 2);
    assert_eq!(app.table().notice(), "kill -9 enviado a nginx (pid 100)");
}

#[test]
fn integration_modal_confirm_term_reports_failure_and_toast() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    monitor.set_kill_err(Some(MonitorError::Domain(Error::PermissionDenied)));
    let mut app = loaded(&monitor, two_ports());
    let effects = app.update(key("t"));
    assert!(effects.is_empty());
    let prompt = app.pending_signal().expect("modal").prompt.clone();
    assert_eq!(prompt.signal, Signal::Term);
    let mut ui = sim(&app);
    assert!(ui.find("SIGTERM").is_ok());
    assert!(ui.find("confirmar SIGTERM").is_ok());

    let effects = app.update(key("tab"));
    assert!(effects.is_empty());
    assert_eq!(app.modal_focus(), ModalFocus::Confirm);
    let effects = app.update(key("enter"));
    assert!(!app.modal_visible());
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Table(porttable::Effect::Kill { .. }))),
        "{effects:?}"
    );
    let messages = run_effects(&app, effects);
    assert!(
        matches!(messages.as_slice(), [Message::Action(_)]),
        "{messages:?}"
    );
    let effects = apply_messages(&mut app, messages);

    assert!(matches!(
        app.table().action_err(),
        Some(MonitorError::Domain(Error::PermissionDenied))
    ));
    assert_eq!(
        app.table().action_error_text().as_deref(),
        Some("permiso denegado sobre los procesos del sistema")
    );
    assert!(
        app.table()
            .footer_text()
            .contains("error: permiso denegado sobre los procesos del sistema"),
        "{}",
        app.table().footer_text()
    );
    assert_eq!(
        app.toast(),
        "aviso: permiso denegado sobre los procesos del sistema"
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ToastExpire { .. })),
        "{effects:?}"
    );
    let calls = monitor.kill_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].signal, Signal::Term);
    assert!(!app.table().writing());

    let mut ui = sim(&app);
    assert!(ui.find(app.toast()).is_ok());
}

#[test]
fn integration_modal_contextual_buttons_open_same_modal() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    let mut app = loaded(&monitor, two_ports());

    let mut ui = sim(&app);
    ui.click("SIGKILL").expect("click SIGKILL");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::SignalRequest(Signal::Kill))),
        "{messages:?}"
    );
    let effects = apply_messages(&mut app, messages);
    assert!(effects.is_empty());
    assert!(app.modal_visible());
    let prompt = app.pending_signal().expect("modal").prompt.clone();
    assert_eq!(prompt.signal, Signal::Kill);
    assert_eq!(
        prompt.target,
        ProcessRef {
            pid: 100,
            start_ticks: 5
        }
    );
    assert!(!app.table().writing());

    let mut ui = sim(&app);
    ui.click("cancelar").expect("click cancelar");
    let messages: Vec<Message> = ui.into_messages().collect();
    let effects = apply_messages(&mut app, messages);
    assert!(effects.is_empty());
    assert!(!app.modal_visible());

    let mut ui = sim(&app);
    ui.click("SIGTERM").expect("click SIGTERM");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, Message::SignalRequest(Signal::Term))),
        "{messages:?}"
    );
    let _ = apply_messages(&mut app, messages);
    assert!(app.modal_visible());
    assert_eq!(
        app.pending_signal().expect("modal").prompt.signal,
        Signal::Term
    );
    assert!(monitor.kill_calls().is_empty());

    let empty = Snapshot {
        taken_at: SystemTime::UNIX_EPOCH,
        processes: Vec::new(),
        sockets: Vec::new(),
        truncated: false,
    };
    let empty_monitor = Arc::new(FakeMonitor::new(empty.clone()));
    let empty_app = loaded(&empty_monitor, empty);
    let mut ui = sim(&empty_app);
    ui.click("SIGKILL").expect("click botón deshabilitado");
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        !messages
            .iter()
            .any(|message| matches!(message, Message::SignalRequest(_))),
        "{messages:?}"
    );
    assert!(!empty_app.modal_visible());
}

#[test]
fn integration_modal_keyboard_focus_starts_on_cancel() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    let mut app = loaded(&monitor, two_ports());

    let _ = app.update(key("x"));
    assert!(app.modal_visible());
    assert_eq!(app.modal_focus(), ModalFocus::Cancel);
    let effects = app.update(Message::ModalFocusNext);
    assert!(effects.is_empty());
    assert_eq!(app.modal_focus(), ModalFocus::Confirm);
    let effects = app.update(Message::ModalFocusPrev);
    assert!(effects.is_empty());
    assert_eq!(app.modal_focus(), ModalFocus::Cancel);

    let effects = app.update(key("tab"));
    assert!(effects.is_empty());
    assert_eq!(app.modal_focus(), ModalFocus::Confirm);
    let _ = app.update(key("shift+tab"));
    assert_eq!(app.modal_focus(), ModalFocus::Cancel);
    let _ = app.update(key("right"));
    assert_eq!(app.modal_focus(), ModalFocus::Confirm);
    let _ = app.update(key("left"));
    assert_eq!(app.modal_focus(), ModalFocus::Cancel);

    let effects = app.update(key("enter"));
    assert!(effects.is_empty());
    assert!(!app.modal_visible());
    assert!(monitor.kill_calls().is_empty());

    let _ = app.update(key("x"));
    let _ = app.update(key("tab"));
    assert_eq!(app.modal_focus(), ModalFocus::Confirm);
    let effects = app.update(key("enter"));
    assert!(!app.modal_visible());
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Table(porttable::Effect::Kill {
                signal: Signal::Kill,
                ..
            })
        )),
        "{effects:?}"
    );
    assert!(monitor.kill_calls().is_empty());
}

#[test]
fn integration_overlays_help_config_and_toast_block_and_render() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    let mut config = Config {
        theme: "dracula".into(),
        ..Config::default()
    };
    let mut overrides = BTreeMap::new();
    overrides.insert("help".to_string(), vec!["h".to_string()]);
    config.keys = Some(overrides);
    let mut app = app_with(as_service(&monitor), config);
    apply_snapshot(&mut app, two_ports());

    let _ = app.update(key("h"));
    assert!(app.help_visible());
    let mut ui = sim(&app);
    assert!(ui.find("portview · atajos").is_ok());
    ui.click("2 Conectadas").expect("click tras la ayuda");
    let messages: Vec<Message> = ui.into_messages().collect();
    let _ = apply_messages(&mut app, messages);
    assert!(app.help_visible());
    assert_eq!(app.tab(), view::Tab::Listen);
    let effects = app.update(key("x"));
    assert!(effects.is_empty());
    assert!(!app.modal_visible());
    let _ = app.update(key("esc"));
    assert!(!app.help_visible());

    let _ = app.update(key(","));
    assert!(app.config_visible());
    let mut ui = sim(&app);
    assert!(ui.find("configuración").is_ok());
    assert!(ui.find("  help: h").is_ok());
    ui.click("2 Conectadas").expect("click tras config");
    let messages: Vec<Message> = ui.into_messages().collect();
    let _ = apply_messages(&mut app, messages);
    assert!(app.config_visible());
    assert_eq!(app.tab(), view::Tab::Listen);
    let _ = app.update(key("esc"));
    assert!(!app.config_visible());

    let effects = app.notify("hola");
    let seq = match effects.as_slice() {
        [Effect::ToastExpire { seq }] => *seq,
        other => panic!("efectos inesperados: {other:?}"),
    };
    let mut ui = sim(&app);
    assert!(ui.find("aviso: hola").is_ok());
    let _ = app.update(Message::ToastExpired(seq));
    assert!(app.toast().is_empty());
    let mut ui = sim(&app);
    assert!(ui.find("aviso: hola").is_err());

    let _ = app.update(key("x"));
    assert!(app.modal_visible());
    let _ = app.notify("debajo");
    let mut ui = sim(&app);
    assert!(ui.find(view::MODAL_TITLE).is_ok());
    assert!(ui.find("aviso: debajo").is_ok());
    assert!(ui.find("cancelar").is_ok());
}

#[test]
fn integration_configured_theme_is_applied() {
    let dir = temp_dir();
    let path = dir.join("config.json");
    fs::write(&path, "{}").expect("config temporal");
    let path_text = path.to_string_lossy().into_owned();
    let args = vec![
        "--config".to_string(),
        path_text,
        "--theme".to_string(),
        "dracula".to_string(),
    ];
    let mut out = Vec::new();
    let mut err = Vec::new();
    let outcome = cli::dispatch(&args, None, &mut out, &mut err);
    let CliOutcome::Launch(context) = outcome else {
        panic!("se esperaba Launch: {out:?} {err:?}");
    };
    assert!(out.is_empty() && err.is_empty());
    assert_eq!(context.theme.name, "dracula");

    let app = crate::composition::build_app(context, None);
    assert_eq!(app.theme().name, "dracula");
    let t = app.theme();
    let iced = theme::iced_theme(t);
    assert_eq!(iced.to_string(), "Dracula");
    let palette = iced.palette();
    assert_eq!(palette.background, t.canvas);
    assert_eq!(palette.text, t.foreground);
    assert_eq!(palette.primary, t.accent);
    assert_eq!(palette.success, t.green);
    assert_eq!(palette.warning, t.accent);
    assert_eq!(palette.danger, t.red);

    for entry in theme::themes() {
        let iced = theme::iced_theme(*entry);
        assert_eq!(iced.to_string(), entry.description);
        let palette = iced.palette();
        assert_eq!(palette.background, entry.canvas);
        assert_eq!(palette.text, entry.foreground);
        assert_eq!(palette.primary, entry.accent);
        assert_eq!(palette.success, entry.green);
        assert_eq!(palette.warning, entry.accent);
        assert_eq!(palette.danger, entry.red);
    }
    let mut ui = sim(&app);
    assert!(ui.find(view::TITLE_LABEL).is_ok());
}

#[test]
fn integration_layout_persists_through_composition_callback() {
    let dir = temp_dir();
    let path = dir.join("nested").join("config.json");
    let config = Config {
        save_path: Some(path.clone()),
        ..Config::default()
    };
    let mut app = app_with(None, config);
    let effects = app.update(key("f2"));
    assert_eq!(
        effects,
        vec![Effect::SaveSplit {
            width: 0,
            collapsed: true
        }]
    );
    let messages = run_effects(&app, effects);
    assert!(
        matches!(messages.as_slice(), [Message::LayoutSaved(Ok(()))]),
        "{messages:?}"
    );
    let effects = apply_messages(&mut app, messages);
    assert!(effects.is_empty());
    assert!(app.toast().is_empty());
    let body = fs::read_to_string(&path).expect("config guardada");
    assert!(body.contains("\"split_width\": 0"), "{body}");
    assert!(body.contains("\"split_collapsed\": true"), "{body}");
    assert!(body.ends_with('\n'));

    let effects = app.update(key("f2"));
    let messages = run_effects(&app, effects);
    let _ = apply_messages(&mut app, messages);
    let effects = app.update(key("shift+right"));
    assert_eq!(
        effects,
        vec![Effect::SaveSplit {
            width: 51,
            collapsed: false
        }]
    );
    let messages = run_effects(&app, effects);
    let _ = apply_messages(&mut app, messages);
    let body = fs::read_to_string(&path).expect("config actualizada");
    assert!(body.contains("\"split_width\": 51"), "{body}");
    assert!(body.contains("\"split_collapsed\": false"), "{body}");

    let deps = crate::composition::build_deps(launch_context(Config::default()), None);
    assert!(deps.save_split.is_none());
    assert_eq!(deps.version, "0.1.0");
    assert!(!deps.keys.all().is_empty());
    assert!(deps.monitor.is_none());
}

#[test]
fn integration_open_monitor_from_fixture_root_reads_fixture() {
    let dir = temp_dir();
    let root = dir.path();
    fs::create_dir_all(root.join("net")).expect("carpeta net");
    fs::write(
        root.join("net/tcp"),
        "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 02:00000E20 00000000 1000        0 4242 2 0000000000000000 20 4 30 10 -1\n",
    )
    .expect("tabla tcp");

    let root_text = root.to_string_lossy().into_owned();
    let monitor = crate::composition::open_monitor(&root_text).expect("monitor fixture");
    let snapshot = monitor
        .snapshot(&CancelToken::new())
        .expect("snapshot fixture");
    assert!(!snapshot.truncated);
    assert_eq!(snapshot.sockets.len(), 1);
    let socket = &snapshot.sockets[0];
    assert_eq!(socket.inode, 4242);
    assert_eq!(socket.protocol, Protocol::Tcp);
    assert_eq!(socket.state, SocketState::Listen);
    assert_eq!(socket.local.addr, "127.0.0.1");
    assert_eq!(socket.local.port, 8080);
    assert_eq!(socket.pid, 0);
    assert!(snapshot.processes.is_empty());

    let missing = root.join("missing");
    assert!(crate::composition::open_monitor(&missing.to_string_lossy()).is_none());
}
