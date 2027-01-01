use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{BASE_FILE, ConfigError, is_blank_path, trimmed_path};

/// Tamaño máximo aceptado para el archivo de configuración.
pub(crate) const MAX_CONFIG_BYTES: usize = 1 << 20;

const TEMP_ATTEMPTS: u32 = 128;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) theme: String,
    #[serde(default)]
    pub(crate) split_width: i64,
    #[serde(default)]
    pub(crate) split_collapsed: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) keys: BTreeMap<String, KeyList>,
}

/// Atajos de una acción: una cadena o una lista de cadenas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KeyList(pub(crate) Vec<String>);

impl Serialize for KeyList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for KeyList {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        match value {
            serde_json::Value::String(single) => Ok(Self(vec![single])),
            serde_json::Value::Array(items) => {
                let mut keys = Vec::with_capacity(items.len());
                for item in items {
                    let serde_json::Value::String(key) = item else {
                        return Err(de::Error::custom(
                            "se esperaba una cadena o una lista de cadenas",
                        ));
                    };
                    keys.push(key);
                }
                Ok(Self(keys))
            }
            serde_json::Value::Null => Err(de::Error::custom("la lista de teclas no admite null")),
            _ => Err(de::Error::custom(
                "se esperaba una cadena o una lista de cadenas",
            )),
        }
    }
}

impl FileConfig {
    /// Overrides de teclas, o `None` cuando el mapa está vacío.
    pub(crate) fn key_overrides(&self) -> Option<BTreeMap<String, Vec<String>>> {
        if self.keys.is_empty() {
            return None;
        }
        Some(
            self.keys
                .iter()
                .map(|(action, list)| (action.clone(), list.0.clone()))
                .collect(),
        )
    }
}

/// Escribe la plantilla en `path` de forma atómica, creando los directorios.
pub fn write_default(path: &Path, force: bool) -> Result<(), ConfigError> {
    let target = trimmed_path(path);
    if target.as_os_str().is_empty() {
        return Err(ConfigError::File("ruta vacía".to_string()));
    }

    match fs::symlink_metadata(&target) {
        Ok(_) if !force => {
            return Err(ConfigError::Exists(target.display().to_string()));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(ConfigError::File(format!("{}: {error}", target.display())));
        }
    }

    let dir = parent_dir(&target);
    create_dir_private(&dir)?;
    write_file_atomic(&target, BASE_FILE, force)
}

/// Persiste el layout de la tabla conservando tema y atajos existentes.
pub fn save_split(path: &Path, width: i64, collapsed: bool) -> Result<(), ConfigError> {
    let target = trimmed_path(path);
    if target.as_os_str().is_empty() {
        return Err(ConfigError::File("ruta vacía".to_string()));
    }
    if width < 0 {
        return Err(ConfigError::Format(
            "split_width no puede ser negativo".to_string(),
        ));
    }

    // Un archivo inválido o ilegible aborta antes de escribir nada.
    let (mut config, _) = load_file(&target, false)?;
    config.split_width = width;
    config.split_collapsed = collapsed;

    let mut data = serde_json::to_string_pretty(&config)
        .map_err(|error| ConfigError::Format(format!("{}: {error}", target.display())))?;
    data.push('\n');

    let dir = parent_dir(&target);
    create_dir_private(&dir)?;
    write_file_atomic(&target, &data, true)
}

/// Rechaza campos desconocidos y datos extra tras el objeto JSON.
pub(crate) fn decode_file(data: &[u8], path: &Path) -> Result<FileConfig, ConfigError> {
    let first = data
        .iter()
        .copied()
        .find(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
    if let Some(byte) = first
        && byte != b'{'
    {
        return Err(ConfigError::Format(format!(
            "{}: se esperaba un objeto JSON",
            path.display()
        )));
    }

    let mut deserializer = serde_json::Deserializer::from_slice(data);
    let config = FileConfig::deserialize(&mut deserializer)
        .map_err(|error| ConfigError::Format(format!("{}: {error}", path.display())))?;
    deserializer.end().map_err(|_| {
        ConfigError::Format(format!(
            "{}: datos extra tras el objeto JSON",
            path.display()
        ))
    })?;
    Ok(config)
}

/// Lee el archivo; un archivo por defecto ausente se ignora.
pub(crate) fn load_file(path: &Path, explicit: bool) -> Result<(FileConfig, bool), ConfigError> {
    if is_blank_path(path) {
        return Ok((FileConfig::default(), false));
    }

    let display = path.display();
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if explicit {
                return Err(ConfigError::File(format!("{display} no existe")));
            }
            return Ok((FileConfig::default(), false));
        }
        Err(error) => return Err(ConfigError::File(format!("{display}: {error}"))),
    };

    if metadata.is_dir() {
        return Err(ConfigError::File(format!("{display} es un directorio")));
    }
    if !metadata.is_file() {
        return Err(ConfigError::File(format!(
            "{display} no es un archivo regular"
        )));
    }
    if metadata.len() > MAX_CONFIG_BYTES as u64 {
        return Err(ConfigError::File(format!(
            "{display} supera {MAX_CONFIG_BYTES} bytes"
        )));
    }

    let data = read_config_file(path)?;
    let config = decode_file(&data, path)?;
    Ok((config, true))
}

fn read_config_file(path: &Path) -> Result<Vec<u8>, ConfigError> {
    let display = path.display();
    let file =
        File::open(path).map_err(|error| ConfigError::File(format!("{display}: {error}")))?;
    let mut data = Vec::new();
    file.take((MAX_CONFIG_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|error| ConfigError::File(format!("{display}: {error}")))?;
    if data.len() > MAX_CONFIG_BYTES {
        return Err(ConfigError::File(format!(
            "{display}: supera {MAX_CONFIG_BYTES} bytes"
        )));
    }
    Ok(data)
}

fn parent_dir(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn create_dir_private(dir: &Path) -> Result<(), ConfigError> {
    #[cfg(unix)]
    let result = {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o750)
            .create(dir)
    };
    #[cfg(not(unix))]
    let result = fs::create_dir_all(dir);

    result
        .map_err(|error| ConfigError::File(format!("no se pudo crear {}: {error}", dir.display())))
}

fn create_temp_file(dir: &Path) -> Result<(File, PathBuf), ConfigError> {
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());

    for attempt in 0..TEMP_ATTEMPTS {
        let tmp = dir.join(format!(".config-{pid}-{nanos}-{attempt}.tmp"));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        match options.open(&tmp) {
            Ok(file) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Err(error) = file.set_permissions(fs::Permissions::from_mode(0o600)) {
                        let _ = fs::remove_file(&tmp);
                        return Err(ConfigError::File(format!("{}: {error}", tmp.display())));
                    }
                }
                return Ok((file, tmp));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(ConfigError::File(format!("{}: {error}", tmp.display()))),
        }
    }

    Err(ConfigError::File(format!(
        "no se pudo crear un archivo temporal en {}",
        dir.display()
    )))
}

fn write_file_atomic(path: &Path, data: &str, replace: bool) -> Result<(), ConfigError> {
    let dir = parent_dir(path);
    let (file, tmp) = create_temp_file(&dir)?;

    let write_result = {
        let mut handle = file;
        handle
            .write_all(data.as_bytes())
            .map_err(|error| ConfigError::File(format!("{}: {error}", tmp.display())))
    };
    if let Err(error) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }

    let result = rename_into_place(&tmp, path, replace);
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn rename_into_place(tmp: &Path, path: &Path, replace: bool) -> Result<(), ConfigError> {
    match fs::rename(tmp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            if !replace {
                return Err(ConfigError::File(format!("{}: {error}", path.display())));
            }

            match fs::remove_file(path) {
                Ok(()) => {}
                Err(remove_error) if remove_error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    return Err(ConfigError::File(format!("{}: {error}", path.display())));
                }
            }

            fs::rename(tmp, path).map_err(|retry_error| {
                ConfigError::File(format!("{}: {retry_error}", path.display()))
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::super::{
        BASE_FILE, Config, ConfigError, default_config_path_from, parse_with_default_path,
    };
    use super::{FileConfig, KeyList, MAX_CONFIG_BYTES, decode_file, save_split};

    fn write_config_file(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("crear directorio de config");
        }
        fs::write(path, body).expect("escribir config de prueba");
    }

    fn parse_explicit(path: &Path) -> Result<Config, ConfigError> {
        let path_text = path.to_string_lossy().into_owned();
        let args = ["--config".to_string(), path_text];
        parse_with_default_path(&args, None, None)
    }

    fn dir_entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("read_dir")
            .map(|entry| {
                entry
                    .expect("entrada")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn write_default() {
        let root = tempfile::tempdir().expect("tempdir");
        let dir = root.path().join("nested").join("deeper");
        let path = dir.join("config.json");

        super::write_default(&path, false).expect("write_default");

        assert!(fs::metadata(&dir).expect("metadata dir").is_dir());
        let body = fs::read_to_string(&path).expect("leer config");
        assert_eq!(body, BASE_FILE);
        assert!(body.ends_with('\n'));
        decode_file(body.as_bytes(), &path).expect("decode_file");

        let cfg = parse_explicit(&path).expect("parse");
        assert_eq!(cfg.theme, "tokyonight-night");
        assert_eq!(cfg.split_width, 0);
        assert!(!cfg.split_collapsed);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let err = super::write_default(&path, false).expect_err("exists");
        assert_eq!(err, ConfigError::Exists(path.display().to_string()));
        assert_eq!(fs::read_to_string(&path).expect("leer config"), BASE_FILE);

        fs::write(&path, r#"{"theme":"dracula"}"#).expect("sobrescribir config");
        super::write_default(&path, true).expect("write_default force");
        assert_eq!(fs::read_to_string(&path).expect("leer config"), BASE_FILE);
        assert_eq!(dir_entries(&dir), vec!["config.json"]);
    }

    #[test]
    fn write_default_empty_path() {
        let err = super::write_default(Path::new("   "), false).expect_err("ruta vacía");
        assert_eq!(err, ConfigError::File("ruta vacía".to_string()));
        assert_eq!(
            err.to_string(),
            "no se pudo leer el archivo de configuración: ruta vacía"
        );
    }

    #[test]
    fn write_default_directory_target() {
        let root = tempfile::tempdir().expect("tempdir");
        let target = root.path().join("config.json");
        fs::create_dir_all(&target).expect("crear directorio destino");
        fs::write(target.join("child"), "x").expect("escribir hijo");

        // Un directorio no vacío no se puede reemplazar ni borrar: falla sin
        // dejar temporales huérfanos.
        let err = super::write_default(&target, true).expect_err("directory target");
        assert!(matches!(err, ConfigError::File(_)), "{err:?}");

        assert!(fs::metadata(&target).expect("metadata").is_dir());
        assert_eq!(dir_entries(root.path()), vec!["config.json"]);
    }

    #[test]
    fn save_split_creates_file() {
        let root = tempfile::tempdir().expect("tempdir");
        let dir = root.path().join("nested").join("deeper");
        let path = dir.join("config.json");

        save_split(&path, 42, true).expect("save_split");

        assert!(fs::metadata(&dir).expect("metadata dir").is_dir());
        let body = fs::read_to_string(&path).expect("leer config");
        assert!(body.ends_with('\n'));

        let fields: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert!(fields.get("theme").is_none());
        assert!(fields.get("keys").is_none());
        assert_eq!(fields["split_width"].as_i64(), Some(42));
        assert_eq!(fields["split_collapsed"].as_bool(), Some(true));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let cfg = parse_explicit(&path).expect("parse");
        assert_eq!(cfg.split_width, 42);
        assert!(cfg.split_collapsed);
    }

    #[test]
    fn save_split_preserves_theme_and_keys() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(
            &path,
            r#"{"theme":"dracula","split_width":10,"keys":{"quit":["q","c"]}}"#,
        );

        save_split(&path, 30, false).expect("save_split");

        let cfg = parse_explicit(&path).expect("parse");
        assert_eq!(cfg.theme, "dracula");
        assert_eq!(cfg.split_width, 30);
        assert!(!cfg.split_collapsed);
        let keys = cfg.keys.expect("keys");
        assert_eq!(
            keys.get("quit"),
            Some(&vec!["q".to_string(), "c".to_string()])
        );

        assert_eq!(dir_entries(dir.path()), vec!["config.json"]);
    }

    #[test]
    fn save_split_invalid_file_not_overwritten() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        let body = r#"{"theme":"#;
        write_config_file(&path, body);

        let err = save_split(&path, 30, true).expect_err("invalid file");
        assert!(matches!(err, ConfigError::Format(_)), "{err:?}");
        assert_eq!(fs::read_to_string(&path).expect("leer config"), body);
    }

    #[test]
    fn save_split_rejects_invalid_args() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");

        let err = save_split(&path, -1, false).expect_err("negative width");
        assert_eq!(
            err,
            ConfigError::Format("split_width no puede ser negativo".to_string())
        );
        assert_eq!(
            err.to_string(),
            "el archivo de configuración no es válido: split_width no puede ser negativo"
        );
        assert!(fs::symlink_metadata(&path).is_err());

        let err = save_split(Path::new("   "), 10, false).expect_err("empty path");
        assert_eq!(err, ConfigError::File("ruta vacía".to_string()));
    }

    #[test]
    fn key_list_unmarshal_json() {
        type Want<'a> = Result<Vec<&'a str>, &'a str>;
        let cases: [(&str, &str, Want<'static>); 6] = [
            ("single string", r#""q""#, Ok(vec!["q"])),
            ("list", r#"["q","ctrl+c"]"#, Ok(vec!["q", "ctrl+c"])),
            ("empty list", "[]", Ok(vec![])),
            ("null", "null", Err("la lista de teclas no admite null")),
            (
                "number",
                "1",
                Err("se esperaba una cadena o una lista de cadenas"),
            ),
            (
                "mixed list",
                r#"["q",1]"#,
                Err("se esperaba una cadena o una lista de cadenas"),
            ),
        ];

        for (name, input, want) in cases {
            let result = serde_json::from_str::<KeyList>(input);
            match want {
                Ok(expected) => {
                    let got = result.expect(name);
                    assert!(got.0.iter().map(String::as_str).eq(expected), "{name}");
                }
                Err(needle) => {
                    let err = result.expect_err(name);
                    assert!(err.to_string().contains(needle), "{name}: {err}");
                }
            }
        }
    }

    #[test]
    fn key_list_empty_list_preserved() {
        let got = serde_json::from_str::<KeyList>("[]").expect("empty KeyList");
        assert!(got.0.is_empty());
        assert_eq!(serde_json::to_string(&got).expect("serialize"), "[]");

        let config: FileConfig =
            serde_json::from_str(r#"{"keys":{"ports_kill":[]}}"#).expect("file config");
        let overrides = config.key_overrides().expect("key overrides");
        let keys = overrides.get("ports_kill").expect("ports_kill");
        assert!(keys.is_empty());
    }

    #[test]
    fn load_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let invalid = dir.path().join("invalid.json");
        let unknown = dir.path().join("unknown.json");
        let extra = dir.path().join("extra.json");
        let null_key = dir.path().join("nullkey.json");
        let number_key = dir.path().join("numberkey.json");
        let mixed_key = dir.path().join("mixedkey.json");
        let null_root = dir.path().join("null_root.json");
        let duplicate_key = dir.path().join("duplicate_key.json");
        let big = dir.path().join("big.json");
        write_config_file(&invalid, r#"{"theme":"#);
        write_config_file(&unknown, r#"{"nope":true}"#);
        write_config_file(&extra, r#"{"theme":"a"}{"theme":"b"}"#);
        write_config_file(&null_root, "null");
        write_config_file(&duplicate_key, r#"{"theme":"a","theme":"b"}"#);
        write_config_file(&null_key, r#"{"keys":{"quit":null}}"#);
        write_config_file(&number_key, r#"{"keys":{"quit":1}}"#);
        write_config_file(&mixed_key, r#"{"keys":{"quit":["q",1]}}"#);
        write_config_file(&big, &" ".repeat(MAX_CONFIG_BYTES + 1));

        enum Wanted {
            Loaded(bool),
            File,
            Format,
        }

        let cases = [
            (
                "explicit missing",
                dir.path().join("nope.json"),
                true,
                Wanted::File,
            ),
            (
                "default missing",
                dir.path().join("absent.json"),
                false,
                Wanted::Loaded(false),
            ),
            ("empty path", PathBuf::new(), false, Wanted::Loaded(false)),
            ("directory", dir.path().to_path_buf(), true, Wanted::File),
            ("invalid json", invalid, true, Wanted::Format),
            ("unknown field", unknown, true, Wanted::Format),
            ("extra data", extra, true, Wanted::Format),
            ("null root", null_root, true, Wanted::Format),
            ("duplicate key", duplicate_key, true, Wanted::Format),
            ("null key value", null_key, true, Wanted::Format),
            ("number key value", number_key, true, Wanted::Format),
            ("mixed list key value", mixed_key, true, Wanted::Format),
            ("oversized", big, true, Wanted::File),
        ];

        for (name, path, explicit, want) in cases {
            let result = super::load_file(&path, explicit);
            match want {
                Wanted::Loaded(expected) => {
                    let (_cfg, loaded) = result.unwrap_or_else(|error| panic!("{name}: {error}"));
                    assert_eq!(loaded, expected, "{name}");
                }
                Wanted::File => {
                    assert!(matches!(result, Err(ConfigError::File(_))), "{name}");
                }
                Wanted::Format => {
                    assert!(matches!(result, Err(ConfigError::Format(_))), "{name}");
                }
            }
        }

        #[cfg(unix)]
        {
            let target = dir.path().join("symlink-target.json");
            write_config_file(&target, r#"{"theme":"a"}"#);
            let link = dir.path().join("link.json");
            std::os::unix::fs::symlink(&target, &link).expect("symlink");
            let result = super::load_file(&link, true);
            assert!(matches!(result, Err(ConfigError::File(_))), "symlink");
        }
    }

    #[test]
    fn load_file_valid() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        write_config_file(
            &path,
            r#"{"theme":"tokyonight","split_width":44,"split_collapsed":true,"keys":{"quit":"q","ports_sort":["ctrl+s","o"]}}"#,
        );

        let (cfg, loaded) = super::load_file(&path, true).expect("load_file");
        assert!(loaded);
        assert_eq!(cfg.theme, "tokyonight");
        assert_eq!(cfg.split_width, 44);
        assert!(cfg.split_collapsed);
        assert_eq!(cfg.keys["quit"].0, vec!["q".to_string()]);
        assert_eq!(
            cfg.keys["ports_sort"].0,
            vec!["ctrl+s".to_string(), "o".to_string()]
        );

        let empty = dir.path().join("empty-keys.json");
        write_config_file(&empty, r#"{"keys":{}}"#);
        let (cfg, loaded) = super::load_file(&empty, true).expect("load empty keys");
        assert!(loaded);
        assert!(cfg.keys.is_empty());
        assert!(cfg.key_overrides().is_none());
    }

    #[test]
    fn default_config_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        let got = default_config_path_from(dir.path());
        assert_eq!(got, dir.path().join("portview").join("config.json"));
    }

    #[test]
    fn decode_file_fuzz_seeds() {
        let seeds = [
            (r#"{"theme":"dracula"}"#, true),
            (r#"{"keys":{"help":"h"}}"#, true),
            (r#"{"split_width":44,"split_collapsed":true}"#, true),
            (r#"{"theme":"x","unknown":true}"#, false),
            ("", false),
        ];

        for (seed, valid) in seeds {
            let result = decode_file(seed.as_bytes(), Path::new("fuzz"));
            assert_eq!(result.is_ok(), valid, "seed {seed:?}");
            if !valid {
                assert!(
                    matches!(result, Err(ConfigError::Format(_))),
                    "seed {seed:?}"
                );
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn write_default_does_not_follow_symlink() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = tempfile::tempdir().expect("tempdir");
        let target = dir.path().join("target.json");
        fs::write(&target, "original").expect("escribir target");
        let link = dir.path().join("config.json");
        symlink(&target, &link).expect("symlink");

        super::write_default(&link, true).expect("write_default");

        assert_eq!(
            fs::read_to_string(&target).expect("leer target"),
            "original"
        );
        let metadata = fs::symlink_metadata(&link).expect("lstat link");
        assert!(!metadata.file_type().is_symlink());
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read_to_string(&link).expect("leer link"), BASE_FILE);
    }

    #[cfg(unix)]
    #[test]
    fn write_default_creates_a_private_directory() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().expect("tempdir");
        let dir = root.path().join("nested").join("portview");
        super::write_default(&dir.join("config.json"), false).expect("write_default");

        let mode = fs::metadata(&dir)
            .expect("metadata dir")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode & 0o007, 0, "permisos = {mode:o}");
        assert_eq!(mode & 0o020, 0, "permisos = {mode:o}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn load_file_rejects_fifo() {
        use nix::sys::stat::Mode;
        use nix::unistd::mkfifo;

        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.fifo");
        mkfifo(&path, Mode::S_IRUSR | Mode::S_IWUSR).expect("mkfifo");

        let result = super::load_file(&path, true);
        assert!(matches!(result, Err(ConfigError::File(_))), "fifo");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn load_file_rejects_device() {
        if fs::symlink_metadata("/dev/zero").is_err() {
            return;
        }

        let result = super::load_file(Path::new("/dev/zero"), true);
        assert!(matches!(result, Err(ConfigError::File(_))), "/dev/zero");
    }
}
