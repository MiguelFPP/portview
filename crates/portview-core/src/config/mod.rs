//! Configuración de `portview`: flags, entorno y archivo JSON opcional.

pub(crate) mod file;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use directories::BaseDirs;

use crate::textsafe::sanitize;
use file::{FileConfig, load_file};

pub use file::{save_split, write_default};

/// Configuración validada de la TUI.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    pub show_version: bool,
    pub list_themes: bool,
    pub list_keys: bool,
    pub init_config: bool,
    pub force: bool,
    pub print_config: bool,
    pub config_path: Option<PathBuf>,
    pub theme: String,
    pub keys: Option<BTreeMap<String, Vec<String>>>,
    pub split_width: i64,
    pub split_collapsed: bool,
    pub save_path: Option<PathBuf>,
}

/// Errores de parseo y de archivos de configuración.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    #[error("ayuda solicitada")]
    Help,
    #[error("{0}")]
    Argument(String),
    #[error("no se pudo leer el archivo de configuración: {0}")]
    File(String),
    #[error("el archivo de configuración no es válido: {0}")]
    Format(String),
    #[error("el archivo de configuración ya existe; usa --force: {0}")]
    Exists(String),
}

/// Ayuda que muestran `-h` y `--help`.
pub const USAGE: &str = r#"usage: portview [flags]

flags:
  --version          print the version and exit
  --list-themes      lista los temas disponibles y sale
  --list-keys        lista las acciones y sus teclas por defecto y sale
  --config FILE      archivo de configuración JSON, default: $XDG_CONFIG_HOME/portview/config.json
  --theme NAME       tema de color, default: tokyonight-night
  --init-config      escribe un archivo de configuración base y sale
  --force            sobrescribe el archivo existente con --init-config
  --print-config     imprime la configuración resuelta y sale"#;

/// Plantilla que escribe `--init-config`, siempre con salto final.
pub const BASE_FILE: &str = r#"{
  "theme": "tokyonight-night",
  "split_width": 0,
  "split_collapsed": false,
  "keys": {}
}
"#;

#[derive(Default)]
struct Flags {
    show_version: bool,
    list_themes: bool,
    list_keys: bool,
    init_config: bool,
    force: bool,
    print_config: bool,
    config_path: String,
    theme: String,
}

impl Flags {
    fn from_env(getenv: Option<&dyn Fn(&str) -> String>) -> Self {
        let get = |name: &str| getenv.map_or_else(String::new, |f| f(name));
        Self {
            config_path: get("PORTVIEW_CONFIG").trim().to_string(),
            theme: get("PORTVIEW_THEME").trim().to_string(),
            ..Self::default()
        }
    }
}

/// Parsea `args` (sin el nombre del programa) y el entorno `getenv`.
pub fn parse(
    args: &[String],
    getenv: Option<&dyn Fn(&str) -> String>,
) -> Result<Config, ConfigError> {
    parse_with_default_path(args, getenv, default_config_path())
}

fn parse_with_default_path(
    args: &[String],
    getenv: Option<&dyn Fn(&str) -> String>,
    default_path: Option<PathBuf>,
) -> Result<Config, ConfigError> {
    let mut flags = Flags::from_env(getenv);
    let positionals = parse_flags(args, &mut flags)?;

    if flags.show_version {
        return Ok(Config {
            show_version: true,
            ..Config::default()
        });
    }

    // Los catálogos son estáticos: no dependen del archivo ni del resto de flags.
    if flags.list_themes || flags.list_keys {
        return Ok(Config {
            list_themes: flags.list_themes,
            list_keys: flags.list_keys,
            ..Config::default()
        });
    }

    if let Some(first) = positionals.first() {
        return Err(ConfigError::Argument(format!(
            "argumento no esperado {first:?}"
        )));
    }

    // --init-config no necesita archivo existente y gana sobre --print-config.
    if flags.init_config {
        let path = resolve_init_path(&flags.config_path, &default_path)?;
        return Ok(Config {
            init_config: true,
            force: flags.force,
            config_path: Some(path),
            ..Config::default()
        });
    }

    let mut cfg = load_config(&flags.config_path, &flags.theme, &default_path)?;
    cfg.print_config = flags.print_config;
    Ok(cfg)
}

fn parse_flags(args: &[String], flags: &mut Flags) -> Result<Vec<String>, ConfigError> {
    let mut positionals = Vec::new();
    let mut index = 0;

    while index < args.len() {
        let arg = &args[index];
        index += 1;

        let bytes = arg.as_bytes();
        if bytes.len() < 2 || bytes[0] != b'-' {
            positionals.push(arg.clone());
            positionals.extend_from_slice(&args[index..]);
            break;
        }

        let minuses = if bytes[1] == b'-' {
            if bytes.len() == 2 {
                positionals.extend_from_slice(&args[index..]);
                break;
            }
            2
        } else {
            1
        };

        let body = &arg[minuses..];
        if body.is_empty() || body.starts_with('-') || body.starts_with('=') {
            return Err(ConfigError::Argument(format!(
                "sintaxis de flag inválida: {arg}"
            )));
        }

        let (name, inline) = match body.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (body, None),
        };

        match name {
            "version" => flags.show_version = bool_value(name, inline)?,
            "list-themes" => flags.list_themes = bool_value(name, inline)?,
            "list-keys" => flags.list_keys = bool_value(name, inline)?,
            "init-config" => flags.init_config = bool_value(name, inline)?,
            "force" => flags.force = bool_value(name, inline)?,
            "print-config" => flags.print_config = bool_value(name, inline)?,
            "config" => {
                flags.config_path = string_value(name, inline, args, &mut index)?.to_string();
            }
            "theme" => {
                flags.theme = string_value(name, inline, args, &mut index)?.to_string();
            }
            "h" | "help" => return Err(ConfigError::Help),
            _ => return Err(ConfigError::Argument(format!("flag desconocido: -{name}"))),
        }
    }

    Ok(positionals)
}

fn bool_value(name: &str, inline: Option<&str>) -> Result<bool, ConfigError> {
    match inline {
        None => Ok(true),
        Some(value) => match value {
            "1" | "t" | "T" | "TRUE" | "true" | "True" => Ok(true),
            "0" | "f" | "F" | "FALSE" | "false" | "False" => Ok(false),
            _ => Err(ConfigError::Argument(format!(
                "valor booleano inválido {value:?} para -{name}"
            ))),
        },
    }
}

fn string_value<'a>(
    name: &str,
    inline: Option<&'a str>,
    args: &'a [String],
    index: &mut usize,
) -> Result<&'a str, ConfigError> {
    if let Some(value) = inline {
        return Ok(value);
    }
    if let Some(value) = args.get(*index) {
        *index += 1;
        return Ok(value);
    }
    Err(ConfigError::Argument(format!(
        "falta el argumento para -{name}"
    )))
}

// Resuelve la ruta y el tema: el tema del flag gana al del archivo y
// `config_path` solo marca que se cargó un archivo.
fn load_config(
    config_path: &str,
    theme: &str,
    default_path: &Option<PathBuf>,
) -> Result<Config, ConfigError> {
    let (path, explicit) = resolve_config_path(config_path, default_path);
    let (file_cfg, loaded) = match &path {
        Some(path) => load_file(path, explicit)?,
        None => (FileConfig::default(), false),
    };
    if file_cfg.split_width < 0 {
        return Err(ConfigError::Format(
            "split_width no puede ser negativo".to_string(),
        ));
    }

    let mut effective_theme = theme.trim().to_string();
    if effective_theme.is_empty() {
        effective_theme = file_cfg.theme.trim().to_string();
    }

    let keys = file_cfg.key_overrides();
    let mut cfg = Config {
        theme: effective_theme,
        keys,
        split_width: file_cfg.split_width,
        split_collapsed: file_cfg.split_collapsed,
        ..Config::default()
    };
    if loaded {
        cfg.config_path = path.clone();
    }
    cfg.save_path = path;
    Ok(cfg)
}

fn resolve_init_path(
    from_flag: &str,
    default_path: &Option<PathBuf>,
) -> Result<PathBuf, ConfigError> {
    match resolve_config_path(from_flag, default_path).0 {
        Some(path) => Ok(path),
        None => Err(ConfigError::File(
            "no se pudo resolver la ruta de destino; usa --config".to_string(),
        )),
    }
}

fn resolve_config_path(from_flag: &str, default_path: &Option<PathBuf>) -> (Option<PathBuf>, bool) {
    let trimmed = from_flag.trim();
    if !trimmed.is_empty() {
        return (Some(PathBuf::from(trimmed)), true);
    }
    match default_path {
        Some(path) if !is_blank_path(path) => (Some(path.clone()), false),
        _ => (None, false),
    }
}

/// Ruta XDG de la configuración, o `None` si no se puede resolver.
pub fn default_config_path() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| default_config_path_from(dirs.config_dir()))
}

/// Ruta de la configuración bajo `config_dir` (`config_dir/portview/config.json`).
pub fn default_config_path_from(config_dir: &Path) -> PathBuf {
    config_dir.join("portview").join("config.json")
}

/// Serializa la configuración resuelta como JSON indentado para `--print-config`.
pub fn print_config_json(cfg: &Config, resolved_theme: &str) -> Result<String, ConfigError> {
    #[derive(serde::Serialize)]
    struct PrintConfig {
        config_path: String,
        theme: String,
        split_width: i64,
        split_collapsed: bool,
        keys: BTreeMap<String, Vec<String>>,
    }

    let config_path = cfg
        .config_path
        .as_ref()
        .map(|path| sanitize(&path.to_string_lossy()))
        .unwrap_or_default();
    let keys = cfg
        .keys
        .as_ref()
        .map(|overrides| {
            overrides
                .iter()
                .map(|(action, keys)| {
                    (
                        sanitize(action),
                        keys.iter().map(|key| sanitize(key)).collect(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let payload = PrintConfig {
        config_path,
        theme: sanitize(resolved_theme),
        split_width: cfg.split_width.max(0),
        split_collapsed: cfg.split_collapsed,
        keys,
    };

    let mut out = serde_json::to_string_pretty(&payload)
        .map_err(|err| ConfigError::Format(format!("imprimir la configuración: {err}")))?;
    out.push('\n');
    Ok(out)
}

fn is_blank_path(path: &Path) -> bool {
    path.as_os_str().is_empty() || path.to_str().is_some_and(|text| text.trim().is_empty())
}

fn trimmed_path(path: &Path) -> PathBuf {
    match path.to_str() {
        Some(text) => PathBuf::from(text.trim()),
        None => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::file::MAX_CONFIG_BYTES;
    use super::*;

    fn write_config_file(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("crear directorio de config");
        }
        fs::write(path, body).expect("escribir config de prueba");
    }

    fn parse_args(
        args: &[&str],
        getenv: Option<&dyn Fn(&str) -> String>,
        default_path: Option<&Path>,
    ) -> Result<Config, ConfigError> {
        let owned: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
        parse_with_default_path(&owned, getenv, default_path.map(Path::to_path_buf))
    }

    #[test]
    fn parse_defaults() {
        let dir = tempfile::tempdir().expect("tempdir");
        let default_path = default_config_path_from(dir.path());

        let cfg = parse_args(&[], None, Some(&default_path)).expect("parse");

        assert!(!cfg.show_version && !cfg.list_themes && !cfg.list_keys);
        assert!(!cfg.init_config && !cfg.force && !cfg.print_config);
        assert!(cfg.theme.is_empty());
        assert!(cfg.keys.is_none());
        assert_eq!(cfg.split_width, 0);
        assert!(!cfg.split_collapsed);
        assert_eq!(cfg.config_path, None);
        assert_eq!(cfg.save_path, Some(default_path));
    }

    #[test]
    fn parse_environment_defaults() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(
            &path,
            r#"{"theme":"from-file","split_width":20,"split_collapsed":true}"#,
        );
        let path_text = path.to_string_lossy().into_owned();
        let getenv = |key: &str| match key {
            "PORTVIEW_CONFIG" => path_text.clone(),
            "PORTVIEW_THEME" => "from-env".to_string(),
            _ => String::new(),
        };

        let cfg = parse_args(&[], Some(&getenv), None).expect("parse");

        assert_eq!(cfg.theme, "from-env");
        assert_eq!(cfg.config_path, Some(path.clone()));
        assert_eq!(cfg.save_path, Some(path));
        assert_eq!(cfg.split_width, 20);
        assert!(cfg.split_collapsed);
    }

    #[test]
    fn parse_nil_getenv() {
        let dir = tempfile::tempdir().expect("tempdir");
        let default_path = default_config_path_from(dir.path());

        let cfg = parse_args(&[], None, Some(&default_path)).expect("parse");

        assert!(cfg.theme.is_empty());
        assert_eq!(cfg.config_path, None);
        assert_eq!(cfg.save_path, Some(default_path));
    }

    #[test]
    fn parse_flags_override_environment() {
        let dir = tempfile::tempdir().expect("tempdir");
        let env_path = dir.path().join("env.json");
        let flag_path = dir.path().join("flag.json");
        write_config_file(&env_path, r#"{"theme":"env-file"}"#);
        write_config_file(&flag_path, r#"{"theme":"flag-file"}"#);

        let env_text = env_path.to_string_lossy().into_owned();
        let getenv = |key: &str| match key {
            "PORTVIEW_CONFIG" => env_text.clone(),
            "PORTVIEW_THEME" => "env-theme".to_string(),
            _ => String::new(),
        };
        let flag_text = flag_path.to_string_lossy().into_owned();
        let args = ["--config", flag_text.as_str(), "--theme", "flag-theme"];

        let cfg = parse_args(&args, Some(&getenv), None).expect("parse");

        assert_eq!(cfg.config_path, Some(flag_path));
        assert_eq!(cfg.theme, "flag-theme");
    }

    #[test]
    fn parse_unknown_flag() {
        let cases: [&[&str]; 2] = [&["--nope"], &["--config"]];

        for args in cases {
            let err = parse_args(args, None, None).expect_err("flag desconocido");
            assert!(matches!(err, ConfigError::Argument(_)), "{args:?}");
        }
    }

    #[test]
    fn parse_unexpected_argument() {
        let cases: [(&str, &[&str]); 2] = [
            ("bare", &["extra"]),
            ("after init", &["--init-config", "extra"]),
        ];

        for (name, args) in cases {
            let err = parse_args(args, None, None).expect_err(name);
            match err {
                ConfigError::Argument(message) => {
                    assert!(
                        message.contains("argumento no esperado"),
                        "{name}: {message}"
                    );
                }
                other => panic!("{name}: {other:?}"),
            }
        }
    }

    #[test]
    fn parse_help() {
        for flag in ["-h", "--help", "-help"] {
            let err = parse_args(&[flag], None, None).expect_err(flag);
            assert_eq!(err, ConfigError::Help, "{flag}");
        }
    }

    #[test]
    fn parse_version_skips_validation() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("nope.json");
        let missing_text = missing.to_string_lossy().into_owned();
        let args = [
            "--version",
            "--config",
            missing_text.as_str(),
            "--theme",
            "ignored",
            "extra",
        ];

        let cfg = parse_args(&args, None, None).expect("parse");

        assert!(cfg.show_version);
        assert!(!cfg.list_themes && !cfg.list_keys && !cfg.init_config);
        assert!(!cfg.force && !cfg.print_config);
        assert_eq!(cfg.config_path, None);
        assert_eq!(cfg.save_path, None);
        assert!(cfg.theme.is_empty());
        assert!(cfg.keys.is_none());
        assert_eq!(cfg.split_width, 0);
        assert!(!cfg.split_collapsed);
    }

    #[test]
    fn parse_version_defaults_off() {
        let dir = tempfile::tempdir().expect("tempdir");
        let default_path = default_config_path_from(dir.path());

        let cfg = parse_args(&[], None, Some(&default_path)).expect("parse");

        assert!(!cfg.show_version);
    }

    #[test]
    fn parse_list_flags_skip_validation() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("nope.json");
        let missing_text = missing.to_string_lossy().into_owned();
        type Check = fn(&Config) -> bool;
        let cases: [(&str, &str, Check); 2] = [
            ("list-themes", "--list-themes", |cfg| cfg.list_themes),
            ("list-keys", "--list-keys", |cfg| cfg.list_keys),
        ];

        for (name, flag, check) in cases {
            let args = [
                flag,
                "--config",
                missing_text.as_str(),
                "--theme",
                "ignored",
                "extra",
            ];

            let cfg = parse_args(&args, None, None).expect(name);

            assert!(check(&cfg), "{name}");
            assert_ne!(cfg.list_themes, cfg.list_keys, "{name}");
            assert!(
                !cfg.show_version && !cfg.init_config && !cfg.force,
                "{name}"
            );
            assert!(!cfg.print_config, "{name}");
            assert_eq!(cfg.config_path, None, "{name}");
            assert_eq!(cfg.save_path, None, "{name}");
            assert!(cfg.theme.is_empty() && cfg.keys.is_none(), "{name}");
            assert_eq!(cfg.split_width, 0, "{name}");
            assert!(!cfg.split_collapsed, "{name}");
        }
    }

    #[test]
    fn parse_list_flags_default_off() {
        let dir = tempfile::tempdir().expect("tempdir");
        let default_path = default_config_path_from(dir.path());

        let cfg = parse_args(&[], None, Some(&default_path)).expect("parse");

        assert!(!cfg.list_themes && !cfg.list_keys);
    }

    #[test]
    fn usage_lists_flags() {
        for want in [
            "usage: portview",
            "--version",
            "--list-themes",
            "--list-keys",
            "--config",
            "--theme",
            "--init-config",
            "--force",
            "--print-config",
            "portview/config.json",
        ] {
            assert!(USAGE.contains(want), "USAGE no menciona {want:?}");
        }
        assert!(!USAGE.contains("tui-port"));
    }

    #[test]
    fn parse_config_default_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let default_path = default_config_path_from(dir.path());

        let cfg = parse_args(&[], None, Some(&default_path)).expect("parse");

        assert_eq!(cfg.config_path, None);
        assert!(cfg.theme.is_empty());
        assert!(cfg.keys.is_none());
        assert_eq!(cfg.split_width, 0);
        assert!(!cfg.split_collapsed);
        assert_eq!(cfg.save_path, Some(default_path));
    }

    #[test]
    fn parse_config_default_loaded() {
        let dir = tempfile::tempdir().expect("tempdir");
        let default_path = default_config_path_from(dir.path());
        write_config_file(
            &default_path,
            r#"{"theme":"xdg-theme","split_width":30,"split_collapsed":true,"keys":{"quit":"q"}}"#,
        );

        let cfg = parse_args(&[], None, Some(&default_path)).expect("parse");

        assert_eq!(cfg.config_path, Some(default_path.clone()));
        assert_eq!(cfg.save_path, Some(default_path));
        assert_eq!(cfg.theme, "xdg-theme");
        assert_eq!(cfg.split_width, 30);
        assert!(cfg.split_collapsed);
        assert_eq!(
            cfg.keys.as_ref().and_then(|keys| keys.get("quit")),
            Some(&vec!["q".to_string()])
        );
    }

    #[test]
    fn parse_config_explicit_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("nope.json");
        let missing_text = missing.to_string_lossy().into_owned();
        let args = ["--config", missing_text.as_str()];

        let flag_err = parse_args(&args, None, None).expect_err("flag");
        assert!(matches!(flag_err, ConfigError::File(_)));

        let getenv = |key: &str| {
            if key == "PORTVIEW_CONFIG" {
                missing_text.clone()
            } else {
                String::new()
            }
        };
        let env_err = parse_args(&[], Some(&getenv), None).expect_err("env");
        assert!(matches!(env_err, ConfigError::File(_)));
    }

    #[test]
    fn parse_config_path_precedence() {
        let dir = tempfile::tempdir().expect("tempdir");
        let default_path = default_config_path_from(dir.path());
        write_config_file(&default_path, r#"{"theme":"default-theme"}"#);

        let env_dir = tempfile::tempdir().expect("tempdir");
        let env_path = env_dir.path().join("env.json");
        write_config_file(&env_path, r#"{"theme":"env-theme"}"#);
        let flag_dir = tempfile::tempdir().expect("tempdir");
        let flag_path = flag_dir.path().join("flag.json");
        write_config_file(&flag_path, r#"{"theme":"flag-theme"}"#);

        let env_text = env_path.to_string_lossy().into_owned();
        let getenv = |key: &str| {
            if key == "PORTVIEW_CONFIG" {
                env_text.clone()
            } else {
                String::new()
            }
        };

        let cfg = parse_args(&[], Some(&getenv), Some(&default_path)).expect("env over default");
        assert_eq!(cfg.config_path, Some(env_path.clone()));
        assert_eq!(cfg.theme, "env-theme");

        let flag_text = flag_path.to_string_lossy().into_owned();
        let args = ["--config", flag_text.as_str()];
        let cfg = parse_args(&args, Some(&getenv), Some(&default_path)).expect("flag over env");
        assert_eq!(cfg.config_path, Some(flag_path));
        assert_eq!(cfg.theme, "flag-theme");
    }

    #[test]
    fn parse_config_theme_precedence() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(&path, r#"{"theme":"from-file"}"#);
        let path_text = path.to_string_lossy().into_owned();

        let getenv = |key: &str| {
            if key == "PORTVIEW_THEME" {
                "from-env".to_string()
            } else {
                String::new()
            }
        };

        let args = ["--config", path_text.as_str()];
        let cfg = parse_args(&args, None, None).expect("file");
        assert_eq!(cfg.theme, "from-file");

        let cfg = parse_args(&args, Some(&getenv), None).expect("env over file");
        assert_eq!(cfg.theme, "from-env");

        let args = ["--config", path_text.as_str(), "--theme", "from-flag"];
        let cfg = parse_args(&args, Some(&getenv), None).expect("flag over env");
        assert_eq!(cfg.theme, "from-flag");
    }

    #[test]
    fn parse_config_file_errors() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cases: [(&str, String, bool); 8] = [
            ("invalid json", r#"{"theme":"#.to_string(), false),
            ("unknown field", r#"{"nope":true}"#.to_string(), false),
            (
                "extra data",
                r#"{"theme":"a"}{"theme":"b"}"#.to_string(),
                false,
            ),
            ("not an object", "[]".to_string(), false),
            (
                "null key value",
                r#"{"keys":{"quit":null}}"#.to_string(),
                false,
            ),
            (
                "number key value",
                r#"{"keys":{"quit":1}}"#.to_string(),
                false,
            ),
            (
                "mixed list key value",
                r#"{"keys":{"quit":["q",1]}}"#.to_string(),
                false,
            ),
            ("oversized", " ".repeat(MAX_CONFIG_BYTES + 1), true),
        ];

        for (name, body, oversize) in cases {
            let path = dir.path().join(format!("{}.json", name.replace(' ', "-")));
            write_config_file(&path, &body);
            let path_text = path.to_string_lossy().into_owned();
            let args = ["--config", path_text.as_str()];

            let err = parse_args(&args, None, None).expect_err(name);
            if oversize {
                assert!(matches!(err, ConfigError::File(_)), "{name}: {err:?}");
            } else {
                assert!(matches!(err, ConfigError::Format(_)), "{name}: {err:?}");
            }
        }
    }

    #[test]
    fn parse_config_keys_preserved() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(
            &path,
            r#"{"keys":{"quit":"q","ports_sort":["ctrl+s","o"],"ports_kill":[]}}"#,
        );
        let path_text = path.to_string_lossy().into_owned();
        let args = ["--config", path_text.as_str()];

        let cfg = parse_args(&args, None, None).expect("parse");
        let keys = cfg.keys.expect("keys");

        assert_eq!(keys.get("quit"), Some(&vec!["q".to_string()]));
        assert_eq!(
            keys.get("ports_sort"),
            Some(&vec!["ctrl+s".to_string(), "o".to_string()])
        );
        let empty = keys.get("ports_kill").expect("ports_kill");
        assert!(empty.is_empty());

        let empty_path = dir.path().join("empty-keys.json");
        write_config_file(&empty_path, r#"{"keys":{}}"#);
        let empty_text = empty_path.to_string_lossy().into_owned();
        let args = ["--config", empty_text.as_str()];
        let cfg = parse_args(&args, None, None).expect("parse empty keys");
        assert!(cfg.keys.is_none());
    }

    #[test]
    fn parse_config_split_layout() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(&path, r#"{"split_width":42,"split_collapsed":true}"#);
        let path_text = path.to_string_lossy().into_owned();
        let args = ["--config", path_text.as_str()];

        let cfg = parse_args(&args, None, None).expect("parse");

        assert_eq!(cfg.split_width, 42);
        assert!(cfg.split_collapsed);
        assert_eq!(cfg.config_path, Some(path.clone()));
        assert_eq!(cfg.save_path, Some(path));
    }

    #[test]
    fn parse_config_split_width_negative() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(&path, r#"{"split_width":-1}"#);
        let path_text = path.to_string_lossy().into_owned();
        let args = ["--config", path_text.as_str()];

        let err = parse_args(&args, None, None).expect_err("split_width negativo");
        assert!(matches!(err, ConfigError::Format(_)));
    }

    #[test]
    fn parse_version_skips_config_load() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("nope.json");
        let missing_text = missing.to_string_lossy().into_owned();
        let args = [
            "--version",
            "--config",
            missing_text.as_str(),
            "--theme",
            "ignored",
        ];

        let cfg = parse_args(&args, None, None).expect("parse");

        assert!(cfg.show_version);
        assert_eq!(cfg.config_path, None);
        assert_eq!(cfg.save_path, None);
        assert!(cfg.theme.is_empty());
        assert!(cfg.keys.is_none());
    }

    #[test]
    fn parse_init_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("nested").join("config.json");
        let path_text = path.to_string_lossy().into_owned();
        let args = [
            "--init-config",
            "--force",
            "--config",
            path_text.as_str(),
            "--theme",
            "ignored",
            "--print-config",
        ];

        let cfg = parse_args(&args, None, None).expect("parse");

        assert!(cfg.init_config);
        assert!(cfg.force);
        assert_eq!(cfg.config_path, Some(path.clone()));
        assert!(!cfg.show_version && !cfg.list_themes && !cfg.list_keys);
        assert!(!cfg.print_config);
        assert_eq!(cfg.save_path, None);
        assert!(cfg.theme.is_empty());
        assert!(cfg.keys.is_none());
        assert_eq!(cfg.split_width, 0);
        assert!(!cfg.split_collapsed);
        assert!(fs::symlink_metadata(&path).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn parse_init_config_default_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        let default_path = default_config_path_from(dir.path());

        let cfg = parse_args(&["--init-config"], None, Some(&default_path)).expect("parse");

        assert_eq!(cfg.config_path, Some(default_path));
        assert!(cfg.init_config);
        assert!(!cfg.force);
    }

    #[test]
    fn parse_init_config_unresolvable_path() {
        let err = parse_args(&["--init-config"], None, None).expect_err("sin ruta");

        assert_eq!(
            err,
            ConfigError::File("no se pudo resolver la ruta de destino; usa --config".to_string())
        );
    }

    #[test]
    fn parse_print_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(
            &path,
            r#"{"theme":"dracula","split_width":36,"split_collapsed":true,"keys":{"quit":["q","c"],"ports_kill":"K"}}"#,
        );
        let path_text = path.to_string_lossy().into_owned();
        let args = ["--print-config", "--config", path_text.as_str()];

        let cfg = parse_args(&args, None, None).expect("parse");

        assert!(cfg.print_config);
        assert_eq!(cfg.config_path, Some(path.clone()));
        assert_eq!(cfg.save_path, Some(path));
        assert_eq!(cfg.theme, "dracula");
        assert_eq!(cfg.split_width, 36);
        assert!(cfg.split_collapsed);
        let keys = cfg.keys.expect("keys");
        assert_eq!(
            keys.get("quit"),
            Some(&vec!["q".to_string(), "c".to_string()])
        );
        assert_eq!(keys.get("ports_kill"), Some(&vec!["K".to_string()]));
        assert!(!cfg.show_version && !cfg.list_themes && !cfg.list_keys);
        assert!(!cfg.init_config && !cfg.force);
    }

    #[test]
    fn parse_print_config_theme_flag_wins() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(&path, r#"{"theme":"dracula"}"#);
        let path_text = path.to_string_lossy().into_owned();
        let args = [
            "--print-config",
            "--config",
            path_text.as_str(),
            "--theme",
            "gruvbox-dark",
        ];

        let cfg = parse_args(&args, None, None).expect("parse");

        assert_eq!(cfg.theme, "gruvbox-dark");
    }

    #[test]
    fn parse_print_config_missing_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("nope.json");
        let missing_text = missing.to_string_lossy().into_owned();
        let args = ["--print-config", "--config", missing_text.as_str()];

        let err = parse_args(&args, None, None).expect_err("missing");
        assert!(matches!(err, ConfigError::File(_)));
    }

    #[test]
    fn parse_print_config_invalid_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(&path, r#"{"theme":"#);
        let path_text = path.to_string_lossy().into_owned();
        let args = ["--print-config", "--config", path_text.as_str()];

        let err = parse_args(&args, None, None).expect_err("invalid");
        assert!(matches!(err, ConfigError::Format(_)));
    }

    #[test]
    fn print_config_json_serializes_defaults() {
        let text = print_config_json(&Config::default(), "tokyonight-night").expect("json");
        let want = "{\n  \"config_path\": \"\",\n  \"theme\": \"tokyonight-night\",\n  \"split_width\": 0,\n  \"split_collapsed\": false,\n  \"keys\": {}\n}\n";
        assert_eq!(text, want);
        assert!(text.ends_with('\n'));
        assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok());
    }

    #[test]
    fn parse_early_output_precedence() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("nope.json");
        let missing_text = missing.to_string_lossy().into_owned();
        let path = dir.path().join("config.json");
        write_config_file(&path, r#"{"theme":"dracula"}"#);
        let path_text = path.to_string_lossy().into_owned();

        type Check = fn(&Config) -> bool;
        let cases: [(&str, &[&str], Check, Check); 3] = [
            (
                "init wins over print",
                &[
                    "--init-config",
                    "--print-config",
                    "--config",
                    path_text.as_str(),
                ],
                |cfg| cfg.init_config,
                |cfg| cfg.print_config,
            ),
            (
                "version wins over init",
                &["--version", "--init-config", "--config", path_text.as_str()],
                |cfg| cfg.show_version,
                |cfg| cfg.init_config || cfg.print_config,
            ),
            (
                "list wins over print",
                &[
                    "--list-themes",
                    "--print-config",
                    "--config",
                    missing_text.as_str(),
                ],
                |cfg| cfg.list_themes,
                |cfg| cfg.print_config || cfg.init_config,
            ),
        ];

        for (name, args, want, off) in cases {
            let cfg = parse_args(args, None, None).expect(name);
            assert!(want(&cfg), "{name}: {cfg:?}");
            assert!(!off(&cfg), "{name}: {cfg:?}");
        }
    }
}
