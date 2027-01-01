//! Lógica pura de CLI: salidas tempranas, errores y contexto de arranque.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write;

use portview_core::config::{self, Config, ConfigError};
use portview_core::keymap::Registry;
use portview_core::textsafe::sanitize;

use crate::theme;

/// Contexto validado para arrancar la GUI.
#[derive(Debug, Clone)]
pub struct LaunchContext {
    pub config: Config,
    pub keys: Registry,
    pub theme: theme::Theme,
}

/// Resultado de `dispatch`: salir con código o lanzar la GUI.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // LaunchContext es el caso normal y la API pedida no lo boxea.
pub enum CliOutcome {
    Exit(i32),
    Launch(LaunchContext),
}

/// Línea de versión del binario, sin sufijo de commit inyectado.
pub fn version_line() -> String {
    format!("portview {}", env!("CARGO_PKG_VERSION"))
}

/// Catálogo de temas con el formato de columnas de `tui-port`.
pub fn print_themes() -> String {
    let default = theme::default_theme().name;
    let mut out = String::new();
    for entry in theme::themes() {
        let suffix = if entry.name == default {
            " (default)"
        } else {
            ""
        };
        let _ = writeln!(out, "{:<20} {}{}", entry.name, entry.description, suffix);
    }
    out
}

/// Tabla TSV de atajos por defecto, sin aplicar overrides.
pub fn print_keys() -> String {
    let keys = Registry::default();
    let mut out = String::from("accion\tscope\tteclas\ttipo\n");
    for binding in keys.all() {
        let kind = if binding.configurable {
            "configurable"
        } else {
            "fija"
        };
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}",
            binding.action.as_str(),
            binding.scope.as_str(),
            keys.label(binding.action),
            kind
        );
    }
    out
}

/// JSON resuelto de `--print-config`, validando el tema pero sin aplicar paleta.
pub fn print_config(cfg: &Config) -> Result<String, ConfigError> {
    let entry = resolve_theme(&cfg.theme).map_err(|err| ConfigError::Argument(err.to_string()))?;
    config::print_config_json(cfg, entry.name)
}

/// Ejecuta el flujo de CLI de `cmd/tui-port/main.go` adaptado a `portview`.
pub fn dispatch(
    args: &[String],
    getenv: Option<&dyn Fn(&str) -> String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> CliOutcome {
    let cfg = match config::parse(args, getenv) {
        Ok(cfg) => cfg,
        Err(ConfigError::Help) => return finish(write_line(out, config::USAGE), err),
        Err(error) => return fail(err, error),
    };

    if cfg.show_version {
        return finish(write_line(out, &version_line()), err);
    }
    if cfg.list_themes {
        return finish(write_text(out, &print_themes()), err);
    }
    if cfg.list_keys {
        return finish(write_text(out, &print_keys()), err);
    }
    if cfg.init_config {
        let Some(path) = cfg.config_path.as_ref() else {
            return fail(
                err,
                ConfigError::File(
                    "no se pudo resolver la ruta de destino; usa --config".to_string(),
                ),
            );
        };
        if let Err(error) = config::write_default(path, cfg.force) {
            return fail(err, error);
        }
        let path_text = sanitize(&path.to_string_lossy());
        return finish(write_line(out, &path_text), err);
    }
    if cfg.print_config {
        return match print_config(&cfg) {
            Ok(text) => finish(write_text(out, &text), err),
            Err(error) => fail(err, error),
        };
    }

    let empty = BTreeMap::new();
    let keys = match Registry::default().apply(cfg.keys.as_ref().unwrap_or(&empty)) {
        Ok(keys) => keys,
        Err(error) => return fail(err, format!("aplicar atajos: {error}")),
    };
    let theme = match resolve_theme(&cfg.theme) {
        Ok(theme) => theme,
        Err(error) => return fail(err, error),
    };
    CliOutcome::Launch(LaunchContext {
        config: cfg,
        keys,
        theme,
    })
}

fn resolve_theme(name: &str) -> Result<theme::Theme, theme::ThemeError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Ok(theme::default_theme());
    }
    theme::theme_by_name(trimmed).ok_or_else(|| theme::unknown_theme_error(trimmed))
}

fn write_text(out: &mut dyn Write, text: &str) -> std::io::Result<()> {
    out.write_all(text.as_bytes())
}

fn write_line(out: &mut dyn Write, text: &str) -> std::io::Result<()> {
    writeln!(out, "{text}")
}

fn finish(result: std::io::Result<()>, err: &mut dyn Write) -> CliOutcome {
    match result {
        Ok(()) => CliOutcome::Exit(0),
        Err(error) => fail(err, format!("no se pudo escribir la salida: {error}")),
    }
}

fn fail(err: &mut dyn Write, message: impl std::fmt::Display) -> CliOutcome {
    let _ = writeln!(err, "portview: {}", sanitize(&message.to_string()));
    CliOutcome::Exit(1)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use portview_core::keymap::{Action, Scope as KeyScope};

    use super::*;
    use crate::test_support::temp_dir;

    fn run(args: &[&str]) -> (CliOutcome, String, String) {
        let owned: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let outcome = dispatch(&owned, None, &mut out, &mut err);
        (
            outcome,
            String::from_utf8(out).expect("stdout utf-8"),
            String::from_utf8(err).expect("stderr utf-8"),
        )
    }

    fn write_config(dir: &Path, name: &str, body: &str) -> String {
        let path = dir.join(name);
        fs::write(&path, body).expect("escribir config");
        path.to_string_lossy().into_owned()
    }

    fn exit_code(outcome: CliOutcome) -> i32 {
        match outcome {
            CliOutcome::Exit(code) => code,
            CliOutcome::Launch(_) => panic!("se esperaba Exit"),
        }
    }

    #[test]
    fn version_line() {
        assert_eq!(super::version_line(), "portview 0.1.0");
    }

    #[test]
    fn print_themes() {
        let text = super::print_themes();
        let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
        assert_eq!(lines.len(), crate::theme::themes().len());
        for name in crate::theme::theme_names() {
            assert!(text.contains(name), "falta {name}: {text}");
        }
        let flagged: Vec<&&str> = lines
            .iter()
            .filter(|line| line.contains("(default)"))
            .collect();
        assert_eq!(flagged.len(), 1, "{text}");
        assert!(flagged[0].starts_with(&format!("{} ", crate::theme::default_theme().name)));
        assert!(text.contains("tokyonight-night     Tokyo Night (default)"));
    }

    #[test]
    fn print_keys() {
        let text = super::print_keys();
        let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
        assert_eq!(lines[0], "accion\tscope\tteclas\ttipo");
        for want in [
            "quit\troot\tq / ctrl+c\tconfigurable",
            "ports_kill\tports\tx\tconfigurable",
            "filter_apply\tfilter\tenter\tfija",
        ] {
            assert!(lines.contains(&want), "falta {want:?}:\n{text}");
        }
    }

    #[test]
    fn print_config() {
        let mut keys = BTreeMap::new();
        keys.insert("help".to_string(), vec!["h".to_string()]);
        let cfg = Config {
            config_path: Some(std::path::PathBuf::from("/tmp/config.json")),
            theme: "dracula".into(),
            split_width: 44,
            split_collapsed: true,
            keys: Some(keys),
            ..Config::default()
        };

        let text = super::print_config(&cfg).expect("print_config");
        let want = "{\n  \"config_path\": \"/tmp/config.json\",\n  \"theme\": \"dracula\",\n  \"split_width\": 44,\n  \"split_collapsed\": true,\n  \"keys\": {\n    \"help\": [\n      \"h\"\n    ]\n  }\n}\n";
        assert_eq!(text, want);
    }

    #[test]
    fn print_config_defaults() {
        let text = super::print_config(&Config::default()).expect("print_config");
        assert!(text.contains("\"config_path\": \"\""), "{text}");
        assert!(text.contains("\"theme\": \"tokyonight-night\""), "{text}");
        assert!(text.contains("\"keys\": {}"), "{text}");
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn print_config_rejects_unknown_theme() {
        let err = super::print_config(&Config {
            theme: "nope".into(),
            ..Config::default()
        })
        .expect_err("tema desconocido");
        let message = err.to_string();
        assert!(message.contains("tema desconocido \"nope\""), "{message}");
        for name in crate::theme::theme_names() {
            assert!(message.contains(name), "falta {name}: {message}");
        }
    }

    #[test]
    fn help_writes_usage_and_exits_zero() {
        for flag in ["--help", "-h"] {
            let (outcome, out, err) = run(&[flag]);
            assert_eq!(exit_code(outcome), 0, "{flag}");
            assert_eq!(out, format!("{}\n", config::USAGE), "{flag}");
            assert!(err.is_empty(), "{flag}: {err}");
        }
    }

    #[test]
    fn version_and_catalog_flags_skip_config() {
        let dir = temp_dir();
        let missing = dir.path().join("missing.json");
        let missing_text = missing.to_string_lossy().into_owned();

        let (outcome, out, err) = run(&[
            "--version",
            "--config",
            missing_text.as_str(),
            "--theme",
            "nope",
            "extra",
        ]);
        assert_eq!(exit_code(outcome), 0);
        assert_eq!(out, "portview 0.1.0\n");
        assert!(err.is_empty());

        let (outcome, out, err) = run(&["--list-themes", "--config", missing_text.as_str()]);
        assert_eq!(exit_code(outcome), 0);
        assert_eq!(out, super::print_themes());
        assert!(err.is_empty());

        let (outcome, out, err) = run(&["--list-keys", "--config", missing_text.as_str()]);
        assert_eq!(exit_code(outcome), 0);
        assert_eq!(out, super::print_keys());
        assert!(err.is_empty());
    }

    #[test]
    fn init_config_writes_template_and_force() {
        let dir = temp_dir();
        let path = dir.path().join("nested").join("config.json");
        let path_text = path.to_string_lossy().into_owned();

        let (outcome, out, err) = run(&["--init-config", "--config", &path_text]);
        assert_eq!(exit_code(outcome), 0);
        assert_eq!(out, format!("{path_text}\n"));
        assert!(err.is_empty());
        assert_eq!(
            fs::read_to_string(&path).expect("config"),
            config::BASE_FILE
        );

        let (outcome, out, err) = run(&["--init-config", "--config", &path_text]);
        assert_eq!(exit_code(outcome), 1);
        assert!(out.is_empty());
        assert!(err.starts_with("portview: "), "{err}");
        assert!(err.contains("ya existe"), "{err}");
        assert_eq!(
            fs::read_to_string(&path).expect("config"),
            config::BASE_FILE
        );

        fs::write(&path, "{\"theme\":\"dracula\"}\n").expect("sobrescribir");
        let (outcome, out, err) = run(&["--init-config", "--force", "--config", &path_text]);
        assert_eq!(exit_code(outcome), 0);
        assert_eq!(out, format!("{path_text}\n"));
        assert!(err.is_empty());
        assert_eq!(
            fs::read_to_string(&path).expect("config"),
            config::BASE_FILE
        );
    }

    #[test]
    fn print_config_resolves_theme_and_defaults() {
        let dir = temp_dir();
        let path_text = write_config(dir.path(), "config.json", "{}");

        let (outcome, out, err) = run(&["--print-config", "--config", &path_text]);
        assert_eq!(exit_code(outcome), 0);
        assert!(err.is_empty());
        assert!(out.contains("\"theme\": \"tokyonight-night\""), "{out}");
        assert!(out.contains("\"keys\": {}"), "{out}");

        let (outcome, out, err) = run(&[
            "--print-config",
            "--config",
            &path_text,
            "--theme",
            "dracula",
        ]);
        assert_eq!(exit_code(outcome), 0);
        assert!(err.is_empty());
        assert!(out.contains("\"theme\": \"dracula\""), "{out}");
    }

    #[test]
    fn dispatch_applies_overrides_and_rejects_invalid_override() {
        let dir = temp_dir();
        let good = write_config(dir.path(), "good.json", "{\"keys\":{\"help\":[\"h\"]}}");
        let (outcome, out, err) = run(&["--config", &good]);
        let CliOutcome::Launch(context) = outcome else {
            panic!("se esperaba Launch: {out:?} {err:?}");
        };
        assert!(out.is_empty() && err.is_empty());
        assert_eq!(
            context.keys.match_key(KeyScope::Root, "h"),
            Some(Action::Help)
        );
        assert_eq!(context.keys.match_key(KeyScope::Root, "?"), None);

        let bad = write_config(dir.path(), "bad.json", "{\"keys\":{\"help\":[\"ctrl+c\"]}}");
        let (outcome, out, err) = run(&["--config", &bad]);
        assert_eq!(exit_code(outcome), 1);
        assert!(out.is_empty());
        assert!(err.starts_with("portview: aplicar atajos: "), "{err}");
        assert!(err.contains("reservada"), "{err}");
    }

    #[test]
    fn dispatch_returns_launch_context_for_gui() {
        let dir = temp_dir();
        let path_text = write_config(
            dir.path(),
            "config.json",
            "{\"theme\":\"dracula\",\"split_width\":44,\"split_collapsed\":true,\"keys\":{\"help\":[\"h\"]}}",
        );
        let (outcome, out, err) = run(&["--config", &path_text]);
        let CliOutcome::Launch(context) = outcome else {
            panic!("se esperaba Launch: {out:?} {err:?}");
        };
        assert!(out.is_empty() && err.is_empty());
        assert_eq!(context.config.theme, "dracula");
        assert_eq!(context.config.split_width, 44);
        assert!(context.config.split_collapsed);
        assert_eq!(
            context.config.config_path,
            Some(std::path::PathBuf::from(&path_text))
        );
        assert_eq!(
            context.config.save_path,
            Some(std::path::PathBuf::from(&path_text))
        );
        assert_eq!(context.theme.name, "dracula");
        assert_eq!(
            context.keys.match_key(KeyScope::Root, "h"),
            Some(Action::Help)
        );

        let empty = write_config(dir.path(), "empty.json", "{}");
        let (outcome, _, _) = run(&["--config", &empty]);
        let CliOutcome::Launch(context) = outcome else {
            panic!("se esperaba Launch");
        };
        assert_eq!(context.theme.name, "tokyonight-night");
    }

    #[test]
    fn dispatch_errors_are_sanitized_and_exit_one() {
        let dir = temp_dir();
        let missing = dir.path().join("\u{1b}]0;owned\u{7}\u{202e}missing.json");
        let missing_text = missing.to_string_lossy().into_owned();

        let (outcome, out, err) = run(&["--config", &missing_text]);
        assert_eq!(exit_code(outcome), 1);
        assert!(out.is_empty());
        assert!(err.starts_with("portview: "), "{err:?}");
        for sequence in ['\u{1b}', '\u{7}', '\u{202e}'] {
            assert!(!err.contains(sequence), "secuencia sin sanear: {err:?}");
        }

        let config = write_config(dir.path(), "theme.json", "{\"theme\":\"nope\"}");
        let (outcome, out, err) = run(&["--config", &config]);
        assert_eq!(exit_code(outcome), 1);
        assert!(out.is_empty());
        assert!(
            err.starts_with("portview: tema desconocido \"nope\""),
            "{err}"
        );
        for name in theme::theme_names() {
            assert!(err.contains(name), "falta {name}: {err}");
        }

        let (outcome, out, err) = run(&["--nope\u{1b}[2J"]);
        assert_eq!(exit_code(outcome), 1);
        assert!(out.is_empty());
        assert!(err.starts_with("portview: "), "{err:?}");
        assert!(!err.contains('\u{1b}'), "{err:?}");
    }
}
