//! Keymap de la TUI: catálogo de bindings por scope, parser canónico de teclas,
//! overrides del usuario, conflictos dentro de un scope y teclas reservadas.
//!
//! [`Action`] es un enum con las 31 acciones del catálogo: una acción
//! desconocida es inrepresentable en runtime. En Go `Keys(Action("unknown"))`
//! devuelve vacío; aquí esa entrada no existe.

mod parse;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

pub use parse::{canonical_key, parse_key};

/// Errores del catálogo, del parser y de la aplicación de overrides.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeymapError {
    #[error("keymap: tecla vacía")]
    EmptyKey,
    #[error("keymap: tecla inválida {0}")]
    InvalidKey(String),
    #[error("keymap: acción desconocida {0:?}")]
    UnknownAction(String),
    #[error("keymap: la acción {0:?} no es configurable")]
    NotConfigurable(String),
    #[error("keymap: la acción {0:?} necesita al menos una tecla")]
    EmptyKeys(String),
    #[error("keymap: la acción \"{action}\": la tecla {key:?} está reservada")]
    ReservedKey { action: Action, key: String },
    #[error("keymap: acción duplicada {0:?}")]
    DuplicateAction(String),
    #[error(
        "keymap: conflicto en el scope \"{scope}\": la tecla {key:?} está asignada a \"{previous}\" y a \"{action}\""
    )]
    Conflict {
        scope: Scope,
        key: String,
        previous: Action,
        action: Action,
    },
}

/// Contexto de teclado: una pantalla, un panel o un modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scope {
    Root,
    Ports,
    Inspector,
    Filter,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::Ports => "ports",
            Self::Inspector => "inspector",
            Self::Filter => "filter",
        }
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Identificador estable de un comando de usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    Quit,
    Help,
    Config,
    TabListen,
    TabConnected,
    TabAll,
    FocusNext,
    FocusPrev,
    ToggleInspector,
    SplitShrink,
    SplitGrow,
    PortsUp,
    PortsDown,
    PortsPageUp,
    PortsPageDown,
    PortsHome,
    PortsEnd,
    PortsSort,
    PortsFilter,
    PortsClearFilter,
    PortsKill,
    PortsTerm,
    PortsRefresh,
    InspectorUp,
    InspectorDown,
    InspectorPageUp,
    InspectorPageDown,
    InspectorHome,
    InspectorEnd,
    FilterApply,
    FilterCancel,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quit => "quit",
            Self::Help => "help",
            Self::Config => "config",
            Self::TabListen => "tab_listen",
            Self::TabConnected => "tab_connected",
            Self::TabAll => "tab_all",
            Self::FocusNext => "focus_next",
            Self::FocusPrev => "focus_prev",
            Self::ToggleInspector => "toggle_inspector",
            Self::SplitShrink => "split_shrink",
            Self::SplitGrow => "split_grow",
            Self::PortsUp => "ports_up",
            Self::PortsDown => "ports_down",
            Self::PortsPageUp => "ports_page_up",
            Self::PortsPageDown => "ports_page_down",
            Self::PortsHome => "ports_home",
            Self::PortsEnd => "ports_end",
            Self::PortsSort => "ports_sort",
            Self::PortsFilter => "ports_filter",
            Self::PortsClearFilter => "ports_clear_filter",
            Self::PortsKill => "ports_kill",
            Self::PortsTerm => "ports_term",
            Self::PortsRefresh => "ports_refresh",
            Self::InspectorUp => "inspector_up",
            Self::InspectorDown => "inspector_down",
            Self::InspectorPageUp => "inspector_page_up",
            Self::InspectorPageDown => "inspector_page_down",
            Self::InspectorHome => "inspector_home",
            Self::InspectorEnd => "inspector_end",
            Self::FilterApply => "filter_apply",
            Self::FilterCancel => "filter_cancel",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "quit" => Some(Self::Quit),
            "help" => Some(Self::Help),
            "config" => Some(Self::Config),
            "tab_listen" => Some(Self::TabListen),
            "tab_connected" => Some(Self::TabConnected),
            "tab_all" => Some(Self::TabAll),
            "focus_next" => Some(Self::FocusNext),
            "focus_prev" => Some(Self::FocusPrev),
            "toggle_inspector" => Some(Self::ToggleInspector),
            "split_shrink" => Some(Self::SplitShrink),
            "split_grow" => Some(Self::SplitGrow),
            "ports_up" => Some(Self::PortsUp),
            "ports_down" => Some(Self::PortsDown),
            "ports_page_up" => Some(Self::PortsPageUp),
            "ports_page_down" => Some(Self::PortsPageDown),
            "ports_home" => Some(Self::PortsHome),
            "ports_end" => Some(Self::PortsEnd),
            "ports_sort" => Some(Self::PortsSort),
            "ports_filter" => Some(Self::PortsFilter),
            "ports_clear_filter" => Some(Self::PortsClearFilter),
            "ports_kill" => Some(Self::PortsKill),
            "ports_term" => Some(Self::PortsTerm),
            "ports_refresh" => Some(Self::PortsRefresh),
            "inspector_up" => Some(Self::InspectorUp),
            "inspector_down" => Some(Self::InspectorDown),
            "inspector_page_up" => Some(Self::InspectorPageUp),
            "inspector_page_down" => Some(Self::InspectorPageDown),
            "inspector_home" => Some(Self::InspectorHome),
            "inspector_end" => Some(Self::InspectorEnd),
            "filter_apply" => Some(Self::FilterApply),
            "filter_cancel" => Some(Self::FilterCancel),
            _ => None,
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Una acción dentro de un scope con sus teclas y descripción.
///
/// `keys` son las teclas configurables; `fixed_keys` están siempre activas y no
/// se pueden sobrescribir. `configurable` indica si el usuario puede reemplazar
/// `keys`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub action: Action,
    pub scope: Scope,
    pub keys: Vec<String>,
    pub fixed_keys: Vec<String>,
    pub desc: &'static str,
    pub configurable: bool,
}

/// Catálogo inmutable indexado por acción y por scope.
#[derive(Debug, Clone)]
pub struct Registry {
    bindings: Vec<Binding>,
    actions: HashMap<Action, usize>,
    scopes: HashMap<Scope, HashMap<String, Action>>,
}

impl Default for Registry {
    fn default() -> Self {
        match new_registry(catalog()) {
            Ok(registry) => registry,
            Err(err) => panic!("keymap: catálogo de defaults inválido: {err}"),
        }
    }
}

impl Registry {
    /// Devuelve un registry nuevo con `overrides` aplicados sobre `self`. No
    /// muta `self` ni los defaults, así que los registries se pueden encadenar.
    /// Los overrides se validan en orden de acción para que el error sea determinista.
    pub fn apply(
        &self,
        overrides: &BTreeMap<String, Vec<String>>,
    ) -> Result<Registry, KeymapError> {
        let mut bindings = self.bindings.clone();

        for (name, raw) in overrides {
            let action = Action::from_name(name)
                .filter(|action| self.actions.contains_key(action))
                .ok_or_else(|| KeymapError::UnknownAction(name.clone()))?;
            let index = self.actions[&action];
            let binding = &mut bindings[index];

            if !binding.configurable {
                return Err(KeymapError::NotConfigurable(name.clone()));
            }

            binding.keys = normalize_keys(action, raw)?;
        }

        new_registry(bindings)
    }

    /// Canonicaliza `key` y lo resuelve dentro de `scope`.
    pub fn match_key(&self, scope: Scope, key: &str) -> Option<Action> {
        let canonical = canonical_key(key);
        if canonical.is_empty() {
            return None;
        }

        self.scopes
            .get(&scope)
            .and_then(|keys| keys.get(&canonical))
            .copied()
    }

    /// Teclas efectivas de `action` (configurables y luego fijas) en orden; vacío
    /// si la acción no está en el registry.
    pub fn keys(&self, action: Action) -> Vec<String> {
        match self.actions.get(&action) {
            Some(&index) => effective_keys(&self.bindings[index]),
            None => Vec::new(),
        }
    }

    /// Une las teclas efectivas de `action` con `" / "`.
    pub fn label(&self, action: Action) -> String {
        self.keys(action).join(" / ")
    }

    /// Bindings de `scope` en orden de catálogo.
    pub fn bindings(&self, scope: Scope) -> Vec<Binding> {
        self.bindings
            .iter()
            .filter(|binding| binding.scope == scope)
            .cloned()
            .collect()
    }

    /// Solo los bindings que el usuario puede sobrescribir, en orden de catálogo.
    pub fn configurable(&self) -> Vec<Binding> {
        self.bindings
            .iter()
            .filter(|binding| binding.configurable)
            .cloned()
            .collect()
    }

    /// Todos los bindings en orden de catálogo.
    pub fn all(&self) -> Vec<Binding> {
        self.bindings.clone()
    }
}

/// Las teclas reservadas no se pueden usar en overrides; los defaults sí.
const RESERVED_KEYS: [&str; 3] = ["ctrl+c", "esc", "enter"];

/// Catálogo estático de defaults, en orden de presentación.
fn catalog() -> Vec<Binding> {
    vec![
        // root
        binding(
            Action::Quit,
            Scope::Root,
            &["q"],
            &["ctrl+c"],
            "salir de la aplicación",
            true,
        ),
        binding(
            Action::Help,
            Scope::Root,
            &["?"],
            &[],
            "abrir la ayuda",
            true,
        ),
        binding(
            Action::Config,
            Scope::Root,
            &[","],
            &[],
            "ver la configuración",
            true,
        ),
        binding(
            Action::TabListen,
            Scope::Root,
            &["1"],
            &[],
            "pestaña de puertos a la escucha",
            true,
        ),
        binding(
            Action::TabConnected,
            Scope::Root,
            &["2"],
            &[],
            "pestaña de conexiones",
            true,
        ),
        binding(
            Action::TabAll,
            Scope::Root,
            &["3"],
            &[],
            "pestaña con todos los sockets",
            true,
        ),
        binding(
            Action::FocusNext,
            Scope::Root,
            &["tab"],
            &[],
            "siguiente panel",
            true,
        ),
        binding(
            Action::FocusPrev,
            Scope::Root,
            &["shift+tab"],
            &[],
            "panel anterior",
            true,
        ),
        binding(
            Action::ToggleInspector,
            Scope::Root,
            &["f2"],
            &[],
            "minimizar o mostrar el detalle",
            true,
        ),
        binding(
            Action::SplitShrink,
            Scope::Root,
            &["shift+left"],
            &[],
            "reducir el ancho de la tabla",
            true,
        ),
        binding(
            Action::SplitGrow,
            Scope::Root,
            &["shift+right"],
            &[],
            "ampliar el ancho de la tabla",
            true,
        ),
        // ports
        binding(
            Action::PortsUp,
            Scope::Ports,
            &["up", "k"],
            &[],
            "subir",
            true,
        ),
        binding(
            Action::PortsDown,
            Scope::Ports,
            &["down", "j"],
            &[],
            "bajar",
            true,
        ),
        binding(
            Action::PortsPageUp,
            Scope::Ports,
            &["pgup"],
            &[],
            "página arriba",
            true,
        ),
        binding(
            Action::PortsPageDown,
            Scope::Ports,
            &["pgdown"],
            &[],
            "página abajo",
            true,
        ),
        binding(
            Action::PortsHome,
            Scope::Ports,
            &["home"],
            &[],
            "inicio de la tabla",
            true,
        ),
        binding(
            Action::PortsEnd,
            Scope::Ports,
            &["end"],
            &[],
            "fin de la tabla",
            true,
        ),
        binding(
            Action::PortsSort,
            Scope::Ports,
            &["s"],
            &[],
            "cambiar el orden",
            true,
        ),
        binding(
            Action::PortsFilter,
            Scope::Ports,
            &["/"],
            &[],
            "filtrar",
            true,
        ),
        binding(
            Action::PortsClearFilter,
            Scope::Ports,
            &["esc"],
            &[],
            "limpiar el filtro",
            true,
        ),
        binding(
            Action::PortsKill,
            Scope::Ports,
            &["x"],
            &[],
            "matar el proceso con SIGKILL",
            true,
        ),
        binding(
            Action::PortsTerm,
            Scope::Ports,
            &["t"],
            &[],
            "terminar el proceso con SIGTERM",
            true,
        ),
        binding(
            Action::PortsRefresh,
            Scope::Ports,
            &["r"],
            &[],
            "refrescar ahora",
            true,
        ),
        // inspector
        binding(
            Action::InspectorUp,
            Scope::Inspector,
            &["up", "k"],
            &[],
            "subir",
            true,
        ),
        binding(
            Action::InspectorDown,
            Scope::Inspector,
            &["down", "j"],
            &[],
            "bajar",
            true,
        ),
        binding(
            Action::InspectorPageUp,
            Scope::Inspector,
            &["pgup"],
            &[],
            "página arriba",
            true,
        ),
        binding(
            Action::InspectorPageDown,
            Scope::Inspector,
            &["pgdown"],
            &[],
            "página abajo",
            true,
        ),
        binding(
            Action::InspectorHome,
            Scope::Inspector,
            &["home"],
            &[],
            "inicio del detalle",
            true,
        ),
        binding(
            Action::InspectorEnd,
            Scope::Inspector,
            &["end"],
            &[],
            "fin del detalle",
            true,
        ),
        // filter
        binding(
            Action::FilterApply,
            Scope::Filter,
            &["enter"],
            &[],
            "aplicar el filtro",
            false,
        ),
        binding(
            Action::FilterCancel,
            Scope::Filter,
            &["esc"],
            &[],
            "cerrar y limpiar el filtro",
            false,
        ),
    ]
}

fn binding(
    action: Action,
    scope: Scope,
    keys: &[&str],
    fixed_keys: &[&str],
    desc: &'static str,
    configurable: bool,
) -> Binding {
    Binding {
        action,
        scope,
        keys: keys.iter().map(|key| (*key).to_string()).collect(),
        fixed_keys: fixed_keys.iter().map(|key| (*key).to_string()).collect(),
        desc,
        configurable,
    }
}

/// Indexa `bindings` por acción y por scope, rechazando duplicados y conflictos.
pub fn new_registry(bindings: Vec<Binding>) -> Result<Registry, KeymapError> {
    let mut actions = HashMap::with_capacity(bindings.len());
    for (index, binding) in bindings.iter().enumerate() {
        if actions.contains_key(&binding.action) {
            return Err(KeymapError::DuplicateAction(
                binding.action.as_str().to_string(),
            ));
        }
        actions.insert(binding.action, index);
    }

    let scopes = index_scopes(&bindings)?;

    Ok(Registry {
        bindings,
        actions,
        scopes,
    })
}

/// Asigna cada tecla efectiva de cada scope a su acción y rechaza dos acciones
/// que compartan tecla dentro del mismo scope.
fn index_scopes(
    bindings: &[Binding],
) -> Result<HashMap<Scope, HashMap<String, Action>>, KeymapError> {
    let mut scopes: HashMap<Scope, HashMap<String, Action>> = HashMap::new();

    for binding in bindings {
        let keys = scopes.entry(binding.scope).or_insert_with(|| {
            HashMap::with_capacity(binding.keys.len() + binding.fixed_keys.len())
        });

        for key in effective_keys(binding) {
            if let Some(&previous) = keys.get(&key) {
                return Err(KeymapError::Conflict {
                    scope: binding.scope,
                    key,
                    previous,
                    action: binding.action,
                });
            }
            keys.insert(key, binding.action);
        }
    }

    Ok(scopes)
}

/// Valida una lista de override y devuelve las teclas canónicas, únicas y en orden.
fn normalize_keys(action: Action, raw: &[String]) -> Result<Vec<String>, KeymapError> {
    if raw.is_empty() {
        return Err(KeymapError::EmptyKeys(action.as_str().to_string()));
    }

    let mut keys = Vec::with_capacity(raw.len());
    let mut seen = HashSet::with_capacity(raw.len());

    for item in raw {
        let key = parse_key(item)
            .map_err(|_| KeymapError::InvalidKey(format!("{item:?} (acción {action})")))?;

        if RESERVED_KEYS.contains(&key.as_str()) {
            return Err(KeymapError::ReservedKey { action, key });
        }

        if !seen.insert(key.clone()) {
            continue;
        }

        keys.push(key);
    }

    Ok(keys)
}

/// Teclas configurables seguidas de las fijas; siempre una copia fresca.
fn effective_keys(binding: &Binding) -> Vec<String> {
    binding
        .keys
        .iter()
        .chain(binding.fixed_keys.iter())
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashSet};

    use super::{
        Action, KeymapError, Registry, Scope, canonical_key as canonical, parse_key as parse,
    };

    fn overrides(pairs: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
        pairs
            .iter()
            .map(|(name, keys)| {
                (
                    (*name).to_string(),
                    keys.iter().map(|key| (*key).to_string()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn canonical_key() {
        let cases = [
            ("q", "q"),
            ("Q", "Q"),
            (" ", "space"),
            (" escape ", "esc"),
            ("Return", "enter"),
            ("PageUp", "pgup"),
            ("ctrl+S", "ctrl+s"),
            ("alt+X", "alt+x"),
            ("ctrl+İ", "ctrl+i"),
            ("alt+İ", "alt+i"),
            ("ctrl+i", "ctrl+i"),
            ("alt+i", "alt+i"),
            ("Shift+Left", "shift+left"),
            ("F2", "f2"),
            ("", ""),
        ];

        for (raw, want) in cases {
            assert_eq!(canonical(raw), want, "canonical_key({raw:?})");
        }
    }

    #[test]
    fn parse_key() {
        let valid = [
            "q",
            "Q",
            "space",
            "esc",
            "enter",
            "tab",
            "up",
            "f2",
            "ctrl+c",
            "alt+x",
            "ctrl+İ",
            "alt+İ",
            "ctrl+i",
            "alt+i",
            "shift+tab",
            "shift+left",
        ];
        for raw in valid {
            assert!(parse(raw).is_ok(), "parse_key({raw:?}) debe aceptar");
        }

        let invalid = ["", "   ", "ctrl+", "ctrl+ab", "shift+x", "not-a-key", "\n"];
        for raw in invalid {
            assert!(parse(raw).is_err(), "parse_key({raw:?}) debe fallar");
        }
    }

    #[test]
    fn default_registry_covers_every_scope() {
        let keys = Registry::default();
        for scope in [Scope::Root, Scope::Ports, Scope::Inspector, Scope::Filter] {
            assert!(
                !keys.bindings(scope).is_empty(),
                "el scope {scope} no tiene bindings"
            );
        }
    }

    #[test]
    fn registry_match() {
        let keys = Registry::default();
        let cases = [
            (Scope::Root, "q", Action::Quit),
            (Scope::Root, "1", Action::TabListen),
            (Scope::Root, "2", Action::TabConnected),
            (Scope::Root, "3", Action::TabAll),
            (Scope::Root, "tab", Action::FocusNext),
            (Scope::Ports, "j", Action::PortsDown),
            (Scope::Ports, "x", Action::PortsKill),
            (Scope::Ports, "t", Action::PortsTerm),
            (Scope::Ports, "/", Action::PortsFilter),
            (Scope::Ports, "s", Action::PortsSort),
            (Scope::Inspector, "k", Action::InspectorUp),
            (Scope::Filter, "enter", Action::FilterApply),
        ];

        for (scope, key, want) in cases {
            assert_eq!(
                keys.match_key(scope, key),
                Some(want),
                "match_key({scope}, {key:?})"
            );
        }

        assert_eq!(keys.match_key(Scope::Ports, "q"), None);
        assert_eq!(keys.match_key(Scope::Root, "x"), None);
    }

    #[test]
    fn registry_apply() {
        let keys = Registry::default();
        let custom = keys
            .apply(&overrides(&[("ports_kill", &["K"]), ("help", &["h", "H"])]))
            .expect("apply");

        assert_eq!(custom.label(Action::PortsKill), "K");
        assert_eq!(custom.label(Action::Help), "h / H");
        assert_eq!(keys.label(Action::PortsKill), "x");
    }

    #[test]
    fn registry_apply_rejects() {
        let keys = Registry::default();

        let unknown = keys
            .apply(&overrides(&[("nope", &["z"])]))
            .expect_err("acción desconocida");
        assert_eq!(unknown, KeymapError::UnknownAction("nope".to_string()));

        let empty = keys
            .apply(&overrides(&[("help", &[])]))
            .expect_err("lista vacía");
        assert_eq!(empty, KeymapError::EmptyKeys("help".to_string()));

        let invalid = keys
            .apply(&overrides(&[("help", &["ctrl+ab"])]))
            .expect_err("tecla inválida");
        assert!(matches!(invalid, KeymapError::InvalidKey(_)), "{invalid:?}");

        let reserved = keys
            .apply(&overrides(&[("help", &["esc"])]))
            .expect_err("tecla reservada");
        assert_eq!(
            reserved,
            KeymapError::ReservedKey {
                action: Action::Help,
                key: "esc".to_string(),
            }
        );

        let fixed = keys
            .apply(&overrides(&[("filter_apply", &["z"])]))
            .expect_err("no configurable");
        assert_eq!(
            fixed,
            KeymapError::NotConfigurable("filter_apply".to_string())
        );
    }

    #[test]
    fn registry_apply_deduplicates() {
        let keys = Registry::default()
            .apply(&overrides(&[("help", &["h", "h", "H"])]))
            .expect("apply");

        assert_eq!(
            keys.keys(Action::Help),
            vec!["h".to_string(), "H".to_string()]
        );
    }

    #[test]
    fn registry_keys_uses_fixed_keys() {
        let keys = Registry::default();
        assert_eq!(
            keys.keys(Action::Quit),
            vec!["q".to_string(), "ctrl+c".to_string()]
        );
    }

    #[test]
    fn registry_apply_rejects_conflicts() {
        let err = Registry::default()
            .apply(&overrides(&[("ports_kill", &["s"])]))
            .expect_err("conflicto");

        assert_eq!(
            err,
            KeymapError::Conflict {
                scope: Scope::Ports,
                key: "s".to_string(),
                previous: Action::PortsSort,
                action: Action::PortsKill,
            }
        );
    }

    #[test]
    fn registry_apply_validates_actions_in_alphabetical_order() {
        let err = Registry::default()
            .apply(&overrides(&[("zzz", &["z"]), ("aaa", &["z"])]))
            .expect_err("acción desconocida");

        assert_eq!(err, KeymapError::UnknownAction("aaa".to_string()));
    }

    #[test]
    fn default_registry_has_every_catalog_action() {
        let keys = Registry::default();
        let bindings = keys.all();

        assert_eq!(bindings.len(), 31);

        let mut ids = HashSet::new();
        let mut scopes = HashSet::new();
        for binding in &bindings {
            assert!(
                ids.insert(binding.action.as_str()),
                "acción duplicada: {}",
                binding.action
            );
            assert!(
                !binding.desc.is_empty(),
                "{} sin descripción",
                binding.action
            );
            assert!(
                !keys.keys(binding.action).is_empty(),
                "{} sin teclas",
                binding.action
            );
            assert_eq!(
                Action::from_name(binding.action.as_str()),
                Some(binding.action),
                "from_name({})",
                binding.action
            );
            scopes.insert(binding.scope);
        }

        assert_eq!(scopes.len(), 4);
    }
}
