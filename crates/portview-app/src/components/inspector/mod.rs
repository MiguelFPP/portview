//! Inspector read-only del socket seleccionado: modelo y vista.

pub mod model;
pub mod view;

pub use model::{Message, Model};
pub use view::{human_bytes, started_label, uptime_label};

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use portview_core::domain::{Endpoint, Process, Protocol, Socket, SocketState};
    use portview_core::keymap::Registry;

    use super::model::{MAX_CMDLINE_LINES, Model};
    use super::view;
    use crate::components::WheelDirection;
    use crate::components::porttable::test_support::empty_registry;
    use crate::theme::Tokens;

    const TEST_WIDTH: usize = 80;
    const TEST_HEIGHT: usize = 24;
    const TEST_RSS: u64 = 126_248_550;

    fn test_socket() -> Socket {
        Socket {
            protocol: Protocol::Tcp,
            local: Endpoint {
                addr: "127.0.0.1".into(),
                port: 3000,
            },
            state: SocketState::Listen,
            uid: 1000,
            inode: 123456,
            pid: 4242,
            ..Socket::default()
        }
    }

    fn test_process() -> Process {
        Process {
            pid: 4242,
            ppid: 1000,
            name: "node".into(),
            cmdline: "node server.js --port 3000 --verbose --watch".into(),
            user: "oda".into(),
            rss: TEST_RSS,
            threads: 12,
            started_at: Some(
                SystemTime::now()
                    .checked_sub(Duration::from_secs(2 * 3600 + 180))
                    .expect("started_at"),
            ),
            start_ticks: 1,
        }
    }

    fn test_siblings() -> Vec<Socket> {
        vec![
            Socket {
                protocol: Protocol::Tcp,
                local: Endpoint {
                    addr: "0.0.0.0".into(),
                    port: 3000,
                },
                state: SocketState::Listen,
                inode: 123456,
                pid: 4242,
                ..Socket::default()
            },
            Socket {
                protocol: Protocol::Udp,
                local: Endpoint {
                    addr: "0.0.0.0".into(),
                    port: 5353,
                },
                state: SocketState::Listen,
                inode: 123457,
                pid: 4242,
                ..Socket::default()
            },
            Socket {
                protocol: Protocol::Tcp,
                local: Endpoint {
                    addr: "127.0.0.1".into(),
                    port: 8080,
                },
                state: SocketState::Established,
                inode: 123458,
                pid: 4242,
                ..Socket::default()
            },
        ]
    }

    fn long_siblings() -> Vec<Socket> {
        let mut siblings = test_siblings();
        for port in 3001..=3009u16 {
            siblings.push(Socket {
                protocol: Protocol::Tcp,
                local: Endpoint {
                    addr: "127.0.0.1".into(),
                    port,
                },
                state: SocketState::Listen,
                inode: 123500 + u64::from(port),
                pid: 4242,
                ..Socket::default()
            });
        }
        siblings
    }

    fn new_selected(width: usize, height: usize) -> Model {
        let mut model = Model::new(Registry::default());
        model.set_bounds(0, 0, width, height);
        model.set_selection(test_socket(), test_process(), test_siblings(), true);
        model
    }

    fn new_long(keys: Registry) -> Model {
        let mut model = Model::new(keys);
        model.set_bounds(0, 0, 40, 10);
        model.set_selection(test_socket(), test_process(), long_siblings(), true);
        model
    }

    fn plain(model: &Model) -> String {
        view::plain_lines(model).join("\n")
    }

    fn assert_layout(model: &Model, width: usize, height: usize) {
        let lines = view::plain_lines(model);
        assert_eq!(lines.len(), height, "line count");
        for (index, line) in lines.iter().enumerate() {
            assert_eq!(
                line.chars().count(),
                width,
                "line {index} width in {width}x{height}"
            );
        }
    }

    #[test]
    fn view_attributed() {
        let model = new_selected(TEST_WIDTH, TEST_HEIGHT);
        let text = plain(&model);
        for fragment in [
            "detalle · socket",
            "proto: tcp",
            "local: 127.0.0.1:3000",
            "remoto: -",
            "estado: listen",
            "uid: 1000 · inode: 123456",
            "nombre: node (pid 4242)",
            "usuario: oda · ppid: 1000",
            "rss: 120.4 MiB · hilos: 12",
            "cmdline: node server.js --port 3000 --verbose --watch",
            "puertos del proceso (3)",
            "▸ tcp *:3000 listen",
            "udp *:5353 listen",
            "tcp 127.0.0.1:8080 established",
            "100%",
        ] {
            assert!(text.contains(fragment), "missing {fragment:?}:\n{text}");
        }
        let started = view::plain_lines(&model)
            .into_iter()
            .find(|line| line.contains("inicio: "))
            .expect("started line");
        assert!(started.contains('(') && started.trim_end().ends_with(')'));
        assert_eq!(text.matches('▸').count(), 1);

        let first = text.find("*:3000").expect("first port");
        let second = text.find("*:5353").expect("second port");
        let third = text.find("127.0.0.1:8080").expect("third port");
        assert!(first < second && second < third);
        assert_layout(&model, TEST_WIDTH, TEST_HEIGHT);

        let mut ui = iced_test::simulator::Simulator::with_size(
            iced::Settings::default(),
            iced::Size::new(1280.0, 800.0),
            view::view(&model, &Tokens::default(), false),
        );
        assert!(ui.find("detalle · socket").is_ok());
        assert!(ui.find("selecciona un puerto").is_err());
    }

    #[test]
    fn view_layout() {
        let cases = [
            ("narrow", 24, 10),
            ("half", 40, 10),
            ("wide", 80, 24),
            ("wide-short", 40, 24),
            ("collapsed", 12, 6),
            ("no-width", 0, 5),
            ("one-row", 40, 1),
            ("two-rows", 40, 2),
        ];
        for (name, width, height) in cases {
            let model = new_selected(width, height);
            assert_layout(&model, width, height);
            let _ = name;
        }
    }

    #[test]
    fn view_unattributed() {
        let mut model = Model::new(Registry::default());
        model.set_bounds(0, 0, 60, 24);
        let mut socket = test_socket();
        socket.pid = 0;
        model.set_selection(socket, Process::default(), Vec::new(), true);
        let text = plain(&model);
        assert!(text.contains("sin proceso identificable"));
        assert!(text.contains("uid 1000 · ejecuta como root para ver todos los procesos"));
        assert!(!text.contains("puertos del proceso"));
        assert_layout(&model, 60, 24);
    }

    #[test]
    fn view_empty() {
        let mut model = Model::new(Registry::default());
        model.set_selection(Socket::default(), Process::default(), Vec::new(), false);
        for (width, height) in [(24, 10), (80, 24)] {
            model.set_bounds(0, 0, width, height);
            let text = plain(&model);
            assert!(text.contains("selecciona un puerto"));
            assert!(!text.contains("sin proceso identificable"));
            assert_layout(&model, width, height);
        }
        let mut ui = iced_test::simulator::Simulator::with_size(
            iced::Settings::default(),
            iced::Size::new(1280.0, 800.0),
            view::view(&model, &Tokens::default(), false),
        );
        assert!(ui.find("selecciona un puerto").is_ok());
    }

    #[test]
    fn set_selection_keeps_and_resets_scroll() {
        let socket = test_socket();
        let process = test_process();
        let siblings = long_siblings();

        let mut model = Model::new(Registry::default());
        model.set_bounds(0, 0, 40, 10);
        model.set_selection(socket.clone(), process.clone(), siblings.clone(), true);
        for _ in 0..5 {
            model.handle_key("down");
        }
        let offset = model.offset();
        assert!(offset > 0, "the long content did not scroll");

        let before = model.lines().as_ptr();
        model.set_selection(socket.clone(), process.clone(), siblings.clone(), true);
        assert_eq!(model.offset(), offset);
        assert!(std::ptr::eq(model.lines().as_ptr(), before));

        let mut changed = process.clone();
        changed.rss = 2048 * 1024;
        model.set_selection(socket.clone(), changed, siblings.clone(), true);
        assert_eq!(model.offset(), offset);

        let mut other = socket;
        other.inode = 999999;
        other.local.port = 4000;
        model.set_selection(other, process, siblings, true);
        assert_eq!(model.offset(), 0);
    }

    #[test]
    fn update_scrolls_the_viewport() {
        let mut model = new_long(Registry::default());
        model.handle_key("down");
        assert_eq!(model.offset(), 1);
        model.handle_key("pgdown");
        assert!(model.offset() > 1);
        model.handle_key("end");
        assert!(model.at_bottom());
        model.handle_key("home");
        assert_eq!(model.offset(), 0);
        model.handle_key("pgup");
        assert_eq!(model.offset(), 0);
        let before = model.offset();
        model.handle_key("z");
        assert_eq!(model.offset(), before);
    }

    #[test]
    fn mouse_wheel_scrolls() {
        let mut model = new_long(Registry::default());
        model.handle_wheel(WheelDirection::Down);
        assert!(model.offset() > 0);
    }

    #[test]
    fn window_size_is_ignored() {
        let mut model = new_selected(TEST_WIDTH, TEST_HEIGHT);
        let size = iced::Size::new(10.0, 5.0);
        model.update(super::Message::WindowResized(size));
        model.window_size(size);
        assert_eq!(model.width(), TEST_WIDTH);
        assert_eq!(model.height(), TEST_HEIGHT);
        assert_layout(&model, TEST_WIDTH, TEST_HEIGHT);
    }

    #[test]
    fn new_falls_back_to_defaults() {
        let mut model = new_long(empty_registry());
        model.handle_key("down");
        assert_eq!(model.offset(), 1);
    }

    #[test]
    fn custom_binding_scrolls() {
        let mut overrides: BTreeMap<String, Vec<String>> = BTreeMap::new();
        overrides.insert("inspector_down".to_string(), vec!["n".to_string()]);
        let keys = Registry::default().apply(&overrides).expect("apply");
        let mut model = new_long(keys);
        model.handle_key("n");
        assert_eq!(model.offset(), 1);
    }

    #[test]
    fn cmdline_wrapping() {
        let mut process = test_process();
        process.cmdline = "node\t/usr/local/bin/server.js --port 3000 --watch --verbose --cluster 4 \
            --inspect=127.0.0.1:9229 --max-old-space-size=4096 --trace-warnings \
            --enable-source-maps --experimental-loader ./loader.mjs --experimental-vm-modules\x00\x1b[31m"
            .into();
        let mut model = Model::new(Registry::default());
        model.set_bounds(0, 0, 40, 24);
        model.set_selection(test_socket(), process, test_siblings(), true);
        assert!(!model.lines().is_empty());

        let pad = " ".repeat("  cmdline: ".len());
        let mut rows: Vec<String> = Vec::new();
        for line in model.lines() {
            assert!(
                line.chars().count() <= 40,
                "content line too wide: {line:?}"
            );
            if line.starts_with("  cmdline: ") || line.starts_with(&pad) {
                rows.push(line.clone());
            }
        }
        assert_eq!(rows.len(), MAX_CMDLINE_LINES, "rows = {rows:?}");
        assert!(rows[0].starts_with("  cmdline: "));
        for row in &rows {
            assert!(
                !row.chars().any(char::is_control),
                "control rune in {row:?}"
            );
        }
        for row in &rows[1..] {
            assert!(row.starts_with(&pad), "continuation misaligned: {row:?}");
        }
        assert!(rows.last().is_some_and(|last| last.ends_with('…')));
    }

    #[test]
    fn human_bytes() {
        let cases = [
            (0u64, "0 B"),
            (999, "999 B"),
            (1024, "1.0 KiB"),
            (1536, "1.5 KiB"),
            (TEST_RSS, "120.4 MiB"),
            (2 * 1024 * 1024 * 1024, "2.0 GiB"),
        ];
        for (size, want) in cases {
            assert_eq!(view::human_bytes(size), want, "human_bytes({size})");
        }
    }

    #[test]
    fn uptime_label() {
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let cases = [
            (now - Duration::from_secs(2 * 24 * 3600 + 3 * 3600), "2d 3h"),
            (now - Duration::from_secs(5 * 3600 + 7 * 60), "5h 7m"),
            (now - Duration::from_secs(12 * 60), "12m"),
            (now + Duration::from_secs(3600), "0m"),
        ];
        for (started, want) in cases {
            assert_eq!(view::uptime_label(started, now), want);
        }
        assert_eq!(view::started_label(None, now), "-");
        assert_eq!(view::started_label(Some(UNIX_EPOCH), now), "-");
    }

    #[test]
    fn view_neutralizes_process_metadata() {
        let mut process = test_process();
        process.name = "\x1b]52;c;SGVtbw==\x07node".into();
        process.user = "oda\x1b[2J".into();
        process.cmdline = "node\x1b]0;owned\x07server.js".into();
        let mut model = Model::new(Registry::default());
        model.set_bounds(0, 0, TEST_WIDTH, TEST_HEIGHT);
        model.set_selection(test_socket(), process, test_siblings(), true);
        let text = plain(&model);
        for sequence in ["\x1b]52", "\x1b[2J", "\x1b]0", "\x07"] {
            assert!(!text.contains(sequence), "leaked {sequence:?}");
        }
        assert!(text.contains("node"));
    }
}
