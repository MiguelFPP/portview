//! Tests de seguridad de 0.1.9: modal, guardas, saneamiento y revalidación.

use std::fs;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use iced::{Settings, Size};
use iced_test::simulator::Simulator;
use portview_core::config::Config;
use portview_core::domain::{Endpoint, Error, Process, Protocol, Snapshot, Socket, SocketState};
use portview_core::ports::MonitorError;
use portview_core::textsafe::sanitize;

use crate::app::{App, Effect, KeyInput, Message, ModalFocus};
use crate::cli::{self, CliOutcome};
use crate::components::porttable;
use crate::components::porttable::test_support::{FakeMonitor, as_service, two_ports};
use crate::components::porttable::{NOTICE_NO_PROCESS, NOTICE_PROTECTED, NOTICE_UNVERIFIED};
use crate::view;

use crate::test_support::{app_with, apply_messages, apply_snapshot, run_effects, temp_dir};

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

fn one_port_snapshot(pid: i32, start_ticks: u64, inode: u64, port: u16) -> Snapshot {
    Snapshot {
        taken_at: UNIX_EPOCH,
        processes: vec![Process {
            pid,
            name: "nginx".into(),
            start_ticks,
            ..Process::default()
        }],
        sockets: vec![Socket {
            protocol: Protocol::Tcp,
            local: Endpoint {
                addr: "127.0.0.1".into(),
                port,
            },
            state: SocketState::Listen,
            inode,
            pid,
            ..Socket::default()
        }],
        truncated: false,
    }
}

fn has_kill_effect(effects: &[Effect]) -> bool {
    effects
        .iter()
        .any(|effect| matches!(effect, Effect::Table(porttable::Effect::Kill { .. })))
}

fn assert_changed_rejected(app: &mut App, effects: &[Effect], monitor: &FakeMonitor) {
    assert!(!app.modal_visible());
    assert!(!has_kill_effect(effects), "{effects:?}");
    assert_eq!(
        app.table().action_error_text().as_deref(),
        Some("el proceso cambió; refresca la tabla")
    );
    assert!(
        app.table()
            .footer_text()
            .contains("error: el proceso cambió; refresca la tabla"),
        "{}",
        app.table().footer_text()
    );
    assert_eq!(app.toast(), "aviso: el proceso cambió; refresca la tabla");
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ToastExpire { .. })),
        "{effects:?}"
    );
    assert!(monitor.kill_calls().is_empty());
    assert!(!app.table().writing());
}

fn assert_sanitized_stderr(text: &str) {
    assert!(text.starts_with("portview: "), "{text:?}");
    for banned in ['\u{1b}', '\u{7}', '\u{202e}', '\u{2028}', '\u{2029}'] {
        assert!(
            !text.contains(banned),
            "secuencia sin sanear {banned:?}: {text:?}"
        );
    }
    let body = text.trim_end_matches('\n');
    assert!(
        body.chars().all(|ch| !ch.is_control()),
        "control sin sanear: {text:?}"
    );
    assert!(!body.contains('\n'), "salida multilínea: {text:?}");
}

#[test]
fn security_modal_sanitizes_process_name_and_socket_text() {
    let malicious_name = "\x1b]0;owned\x07node\u{202e}\t--x";
    let socket_addr = "127.0.0.1\x1b[2J\u{202e}";
    let snapshot = Snapshot {
        taken_at: UNIX_EPOCH,
        processes: vec![Process {
            pid: 100,
            name: malicious_name.into(),
            start_ticks: 500,
            ..Process::default()
        }],
        sockets: vec![Socket {
            protocol: Protocol::Tcp,
            local: Endpoint {
                addr: socket_addr.into(),
                port: 8080,
            },
            state: SocketState::Listen,
            inode: 1,
            pid: 100,
            ..Socket::default()
        }],
        truncated: false,
    };
    let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
    let mut app = loaded(&monitor, snapshot);
    let effects = app.update(key("x"));
    assert!(effects.is_empty());
    assert!(app.modal_visible());

    let prompt = app.pending_signal().expect("modal").prompt.clone();
    let want_name = sanitize(malicious_name).trim().to_string();
    assert_eq!(prompt.name, want_name);
    assert_eq!(prompt.name, sanitize(&prompt.name));
    assert!(!prompt.name.chars().any(char::is_control));
    assert!(!prompt.name.contains('\u{202e}'));
    assert!(!prompt.socket_text.chars().any(char::is_control));
    assert!(!prompt.socket_text.contains('\u{202e}'));
    assert_eq!(prompt.socket_text, sanitize(&prompt.socket_text));
    assert!(prompt.socket_text.contains("127.0.0.1"));
    assert!(prompt.socket_text.contains("8080"));
    assert!(prompt.socket_text.starts_with("tcp"));

    let mut ui = sim(&app);
    let process_text = format!("{} (pid 100)", prompt.name);
    assert!(ui.find(process_text.as_str()).is_ok());
    assert!(ui.find(prompt.socket_text.as_str()).is_ok());
    assert!(ui.find(view::MODAL_WARNING).is_ok());
}

#[test]
fn security_modal_blocks_background_keys_and_mouse_except_ctrl_c() {
    let monitor = Arc::new(FakeMonitor::new(two_ports()));
    let mut app = loaded(&monitor, two_ports());
    let _ = app.update(key("x"));
    assert!(app.modal_visible());
    assert_eq!(app.modal_focus(), ModalFocus::Cancel);
    let focus = app.focus();
    let tab = app.tab();
    let cursor = app.table().cursor();
    let split_width = app.split_width();

    for value in [
        "q",
        "?",
        ",",
        "x",
        "t",
        "2",
        "/",
        "f2",
        "shift+right",
        "pgdown",
        "1",
    ] {
        let effects = app.update(key(value));
        assert!(effects.is_empty(), "{value}: {effects:?}");
        assert!(app.modal_visible(), "{value} cerró el modal");
        assert_eq!(app.tab(), tab, "{value}");
        assert_eq!(app.focus(), focus, "{value}");
        assert_eq!(app.table().cursor(), cursor, "{value}");
        assert_eq!(app.split_width(), split_width, "{value}");
        assert!(!app.help_visible() && !app.config_visible(), "{value}");
        assert!(!app.table().captures_input(), "{value}");
    }

    let effects = app.update(Message::Mouse(crate::app::MouseInput::press(0, 1)));
    assert!(effects.is_empty());
    assert_eq!(app.tab(), tab);
    let effects = app.update(Message::Mouse(crate::app::MouseInput::press(2, 3)));
    assert!(effects.is_empty());
    assert_eq!(app.table().cursor(), cursor);
    let effects = app.update(Message::Wheel(crate::app::WheelInput {
        x: 2,
        y: 3,
        direction: crate::components::WheelDirection::Down,
    }));
    assert!(effects.is_empty());
    assert_eq!(app.table().cursor(), cursor);
    assert!(app.modal_visible());

    let mut ui = sim(&app);
    ui.click("2 Conectadas").expect("click tras el modal");
    let messages: Vec<Message> = ui.into_messages().collect();
    let effects = apply_messages(&mut app, messages);
    assert!(!has_kill_effect(&effects));
    assert_eq!(app.tab(), tab);
    assert!(app.modal_visible());

    let effects = app.update(key("ctrl+c"));
    assert!(matches!(effects.as_slice(), [Effect::Quit]));
    assert!(app.modal_visible());
}

#[test]
fn security_unverified_process_does_not_open_modal_or_signal() {
    let snapshot = one_port_snapshot(100, 0, 1, 8080);
    let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
    let mut app = loaded(&monitor, snapshot);
    for value in ["x", "t"] {
        let effects = app.update(key(value));
        assert!(effects.is_empty());
        assert!(!app.modal_visible());
        assert_eq!(app.table().notice(), NOTICE_UNVERIFIED);
    }
    let mut ui = sim(&app);
    ui.click("SIGKILL").expect("click SIGKILL");
    let messages: Vec<Message> = ui.into_messages().collect();
    let effects = apply_messages(&mut app, messages);
    assert!(effects.is_empty());
    assert!(!app.modal_visible());
    assert_eq!(app.table().notice(), NOTICE_UNVERIFIED);
    assert!(monitor.kill_calls().is_empty());
    assert!(!app.table().writing());
}

#[test]
fn security_protected_process_does_not_open_modal_or_signal() {
    for pid in [1, std::process::id() as i32] {
        let snapshot = one_port_snapshot(pid, 500, 7, 9090);
        let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
        let mut app = loaded(&monitor, snapshot);
        for value in ["x", "t"] {
            let effects = app.update(key(value));
            assert!(effects.is_empty(), "pid {pid}, tecla {value}");
            assert!(!app.modal_visible());
            assert_eq!(app.table().notice(), NOTICE_PROTECTED);
        }
        let mut ui = sim(&app);
        ui.click("SIGTERM").expect("click SIGTERM");
        let messages: Vec<Message> = ui.into_messages().collect();
        let _ = apply_messages(&mut app, messages);
        assert!(!app.modal_visible());
        assert_eq!(app.table().notice(), NOTICE_PROTECTED);
        assert!(monitor.kill_calls().is_empty());
    }
}

#[test]
fn security_unattributed_socket_does_not_open_modal_or_signal() {
    let snapshot = Snapshot {
        taken_at: UNIX_EPOCH,
        processes: Vec::new(),
        sockets: vec![Socket {
            protocol: Protocol::Tcp,
            local: Endpoint {
                addr: "0.0.0.0".into(),
                port: 8080,
            },
            state: SocketState::Listen,
            inode: 11,
            pid: 0,
            ..Socket::default()
        }],
        truncated: false,
    };
    let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
    let mut app = loaded(&monitor, snapshot);
    for value in ["x", "t"] {
        let effects = app.update(key(value));
        assert!(effects.is_empty());
        assert!(!app.modal_visible());
        assert_eq!(app.table().notice(), NOTICE_NO_PROCESS);
    }
    let mut ui = sim(&app);
    ui.click("SIGKILL").expect("click SIGKILL");
    let messages: Vec<Message> = ui.into_messages().collect();
    let _ = apply_messages(&mut app, messages);
    assert!(!app.modal_visible());
    assert_eq!(app.table().notice(), NOTICE_NO_PROCESS);
    assert!(monitor.kill_calls().is_empty());
    assert!(!app.table().writing());
}

#[test]
fn security_confirm_revalidates_identity_and_rejects_changed_target() {
    let base = one_port_snapshot(100, 500, 1, 80);

    // Proceso reciclado: mismo PID, otros ticks de arranque.
    let monitor = Arc::new(FakeMonitor::new(base.clone()));
    let mut app = loaded(&monitor, base.clone());
    let _ = app.update(key("x"));
    assert!(app.modal_visible());
    let recycled = one_port_snapshot(100, 999, 1, 80);
    apply_snapshot(&mut app, recycled);
    assert!(app.modal_visible());
    let effects = app.update(Message::ModalConfirm);
    assert_changed_rejected(&mut app, &effects, &monitor);

    // Socket distinto: cambia la identidad del socket seleccionado.
    let monitor = Arc::new(FakeMonitor::new(base.clone()));
    let mut app = loaded(&monitor, base.clone());
    let _ = app.update(key("x"));
    let changed = one_port_snapshot(100, 500, 2, 90);
    apply_snapshot(&mut app, changed);
    assert!(app.modal_visible());
    let effects = app.update(Message::ModalConfirm);
    assert_changed_rejected(&mut app, &effects, &monitor);

    // Sin selección: el proceso desaparece del snapshot.
    let monitor = Arc::new(FakeMonitor::new(base.clone()));
    let mut app = loaded(&monitor, base);
    let _ = app.update(key("x"));
    let empty = Snapshot {
        taken_at: UNIX_EPOCH,
        processes: Vec::new(),
        sockets: Vec::new(),
        truncated: false,
    };
    apply_snapshot(&mut app, empty);
    assert!(app.modal_visible());
    let effects = app.update(Message::ModalConfirm);
    assert_changed_rejected(&mut app, &effects, &monitor);
}

#[test]
fn security_recycled_process_error_is_reported_and_sanitized() {
    let snapshot = one_port_snapshot(100, 500, 1, 80);

    let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
    monitor.set_kill_err(Some(MonitorError::Domain(Error::ProcessChanged)));
    let mut app = loaded(&monitor, snapshot.clone());
    let _ = app.update(key("x"));
    let effects = app.update(Message::ModalConfirm);
    let messages = run_effects(&app, effects);
    let _ = apply_messages(&mut app, messages);
    assert!(matches!(
        app.table().action_err(),
        Some(MonitorError::Domain(Error::ProcessChanged))
    ));
    assert_eq!(
        app.table().action_error_text().as_deref(),
        Some("el proceso cambió; refresca la tabla")
    );
    assert!(
        app.table()
            .footer_text()
            .contains("error: el proceso cambió; refresca la tabla"),
        "{}",
        app.table().footer_text()
    );
    assert_eq!(app.toast(), "aviso: el proceso cambió; refresca la tabla");
    assert!(!app.modal_visible());
    assert!(!app.table().writing());

    let poison = "\x1b]0;owned\x07denied\u{202e}\nsegunda línea";
    let monitor = Arc::new(FakeMonitor::new(snapshot));
    monitor.set_kill_err(Some(MonitorError::Signal {
        pid: 100,
        errno: 13,
        detail: poison.into(),
    }));
    let mut app = loaded(&monitor, one_port_snapshot(100, 500, 1, 80));
    let _ = app.update(key("x"));
    let effects = app.update(Message::ModalConfirm);
    let messages = run_effects(&app, effects);
    let _ = apply_messages(&mut app, messages);
    let text = app.table().current_error_text().expect("error saneado");
    assert!(text.starts_with("procfs: Kill: pid 100:"), "{text}");
    assert!(text.contains("denied"), "{text}");
    assert!(text.chars().count() <= 160);
    for banned in ['\x1b', '\x07', '\u{202e}', '\n'] {
        assert!(!text.contains(banned), "sin sanear {banned:?}: {text:?}");
    }
    assert!(
        app.table()
            .footer_text()
            .contains(&format!("error: {text}")),
        "{}",
        app.table().footer_text()
    );
    assert_eq!(app.toast(), view::toast_message(&text));
    assert!(!app.toast().chars().any(char::is_control));
    let mut ui = sim(&app);
    assert!(ui.find(app.toast()).is_ok());
}

#[test]
fn security_cli_stderr_and_config_errors_are_sanitized() {
    let dir = temp_dir();

    let missing = dir.join("cfg-\u{1b}]0;owned\u{7}\u{202e}\u{2028}missing.json");
    let missing_text = missing.to_string_lossy().into_owned();
    let args = vec!["--config".to_string(), missing_text];
    let mut out = Vec::new();
    let mut err = Vec::new();
    let outcome = cli::dispatch(&args, None, &mut out, &mut err);
    assert!(matches!(outcome, CliOutcome::Exit(1)));
    assert!(out.is_empty());
    let stderr = String::from_utf8(err).expect("stderr utf-8");
    assert_sanitized_stderr(&stderr);

    let invalid = dir.join("invalid.json");
    fs::write(&invalid, "{\"theme\":").expect("config inválida");
    let args = vec![
        "--config".to_string(),
        invalid.to_string_lossy().into_owned(),
    ];
    let mut out = Vec::new();
    let mut err = Vec::new();
    let outcome = cli::dispatch(&args, None, &mut out, &mut err);
    assert!(matches!(outcome, CliOutcome::Exit(1)));
    assert!(out.is_empty());
    let stderr = String::from_utf8(err).expect("stderr utf-8");
    assert_sanitized_stderr(&stderr);
    assert!(stderr.starts_with("portview: el archivo de configuración no es válido:"));

    let bad_override = dir.join("bad-override.json");
    fs::write(
        &bad_override,
        "{\"keys\":{\"\\u001b]0;owned\\u0007\\u202ebad\":[\"q\"]}}",
    )
    .expect("config override inválida");
    let args = vec![
        "--config".to_string(),
        bad_override.to_string_lossy().into_owned(),
    ];
    let mut out = Vec::new();
    let mut err = Vec::new();
    let outcome = cli::dispatch(&args, None, &mut out, &mut err);
    assert!(matches!(outcome, CliOutcome::Exit(1)));
    assert!(out.is_empty());
    let stderr = String::from_utf8(err).expect("stderr utf-8");
    assert_sanitized_stderr(&stderr);
    assert!(stderr.starts_with("portview: aplicar atajos:"), "{stderr}");

    let valid = dir.join("valid.json");
    fs::write(&valid, "{}").expect("config válida");
    let args = vec![
        "--print-config".to_string(),
        "--config".to_string(),
        valid.to_string_lossy().into_owned(),
        "--theme".to_string(),
        "\u{1b}]0;owned\u{7}\u{202e}".to_string(),
    ];
    let mut out = Vec::new();
    let mut err = Vec::new();
    let outcome = cli::dispatch(&args, None, &mut out, &mut err);
    assert!(matches!(outcome, CliOutcome::Exit(1)));
    assert!(out.is_empty());
    let stderr = String::from_utf8(err).expect("stderr utf-8");
    assert_sanitized_stderr(&stderr);
    assert!(stderr.contains("tema desconocido"), "{stderr}");
    assert!(stderr.contains("tokyonight-night"), "{stderr}");
}

#[test]
fn security_detail_metadata_is_neutralized_in_app() {
    let snapshot = Snapshot {
        taken_at: UNIX_EPOCH,
        processes: vec![Process {
            pid: 100,
            name: "\x1b]52;c;SGVtbw==\x07node".into(),
            user: "oda\x1b[2J".into(),
            cmdline: "node\x1b]0;owned\x07server.js\u{202e}\u{2028}arg".into(),
            start_ticks: 500,
            ..Process::default()
        }],
        sockets: vec![Socket {
            protocol: Protocol::Tcp,
            local: Endpoint {
                addr: "127.0.0.1\x1b[31m".into(),
                port: 8080,
            },
            state: SocketState::Listen,
            inode: 1,
            pid: 100,
            ..Socket::default()
        }],
        truncated: false,
    };
    let monitor = Arc::new(FakeMonitor::new(snapshot.clone()));
    let mut app = loaded(&monitor, snapshot);
    let joined = app.detail().lines().join("\n");
    for banned in ['\x1b', '\x07', '\u{202e}', '\u{2028}', '\u{2029}'] {
        assert!(!joined.contains(banned), "secuencia sin sanear {banned:?}");
    }
    assert!(
        joined
            .lines()
            .all(|line| !line.chars().any(char::is_control)),
        "{joined}"
    );
    assert!(joined.contains("node"), "{joined}");
    assert!(joined.contains("server.js"), "{joined}");
    assert!(joined.contains("oda"), "{joined}");
    assert!(joined.contains("127.0.0.1"), "{joined}");
    for line in app.detail().lines() {
        assert_eq!(line, &sanitize(line), "línea sin sanear: {line:?}");
    }

    let row = porttable::view::row_line(app.table(), 0);
    for banned in ['\x1b', '\x07', '\u{202e}', '\u{2028}', '\u{2029}'] {
        assert!(!row.contains(banned), "fila sin sanear {banned:?}: {row:?}");
    }
    assert!(
        !row.chars().any(char::is_control),
        "fila con controles: {row:?}"
    );
    assert_eq!(row, sanitize(&row), "fila sin sanear: {row:?}");
    assert!(row.contains("]52;c;S"), "{row:?}");
    assert!(row.contains("[31m"), "{row:?}");
    assert!(row.contains("8080"), "{row:?}");

    let name_line = app
        .detail()
        .lines()
        .iter()
        .find(|line| line.contains("nombre:"))
        .cloned()
        .expect("línea nombre");
    let mut ui = sim(&app);
    assert!(ui.find(view::DETAIL_TITLE).is_ok());
    assert!(ui.find(name_line.as_str()).is_ok());

    let _ = app.update(key("tab"));
    assert_eq!(app.focus(), crate::view::Focus::Inspector);
    let _ = app.update(key("x"));
    assert!(!app.modal_visible());
}

#[test]
fn security_error_summaries_cover_contract() {
    let cases = [
        (
            MonitorError::Domain(Error::Unavailable),
            false,
            "monitor no disponible",
        ),
        (
            MonitorError::Domain(Error::Unsupported),
            false,
            "sistema no soportado",
        ),
        (
            MonitorError::Unsupported { platform: "macos" },
            false,
            "sistema no soportado",
        ),
        (
            MonitorError::Domain(Error::PermissionDenied),
            false,
            "permiso denegado sobre los procesos del sistema",
        ),
        (
            MonitorError::Domain(Error::NotFound),
            false,
            "no encontrado",
        ),
        (
            MonitorError::Domain(Error::InvalidArgument),
            false,
            "argumento inválido",
        ),
        (
            MonitorError::Domain(Error::ProcessProtected),
            false,
            "proceso protegido",
        ),
        (
            MonitorError::Domain(Error::ProcessChanged),
            false,
            "el proceso cambió; refresca la tabla",
        ),
        (
            MonitorError::Domain(Error::TooLarge),
            false,
            "demasiados elementos",
        ),
        (MonitorError::Cancelled, true, "tiempo agotado"),
        (MonitorError::Cancelled, false, "cancelado"),
    ];

    for (error, timed_out, want) in cases {
        assert_eq!(
            porttable::describe_error(&error, timed_out),
            want,
            "{error:?} timed_out={timed_out}"
        );
    }

    let detail = format!(
        "\x1b[2J\x07\u{2028}\u{2029}\u{202e}{}\nsegunda línea",
        "áéíóú".repeat(40)
    );
    let signal = MonitorError::Signal {
        pid: 4242,
        errno: 22,
        detail,
    };
    let summary = porttable::summarize(&signal.to_string());
    assert!(!summary.contains('\n'), "{summary:?}");
    assert!(!summary.chars().any(char::is_control), "{summary:?}");
    assert!(
        !summary.contains('\u{2028}') && !summary.contains('\u{2029}'),
        "{summary:?}"
    );
    assert_eq!(summary, sanitize(&summary), "{summary:?}");
    assert_eq!(
        summary.chars().count(),
        porttable::MAX_ERROR_CELLS,
        "{summary:?}"
    );
    assert!(summary.ends_with('…'), "{summary:?}");
    assert_eq!(porttable::describe_error(&signal, false), summary);
}
