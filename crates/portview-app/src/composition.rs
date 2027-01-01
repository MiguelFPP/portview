//! Composition root: monitor real, dependencias inyectadas y ventana Iced.

use std::sync::Arc;

use iced::Size;
use iced::window;
use portview_core::adapters::procfs;
use portview_core::config;
use portview_core::ports::MonitorService;

use crate::app::{App, Deps, SaveSplit};
use crate::cli::LaunchContext;
use crate::theme;
use crate::view;

/// Abre el adaptador `procfs`; un fallo no es fatal y deja el monitor en `None`.
pub fn open_monitor(root: &str) -> Option<Arc<dyn MonitorService>> {
    match procfs::new(root) {
        Ok(service) => Some(Arc::new(service)),
        Err(_) => None,
    }
}

/// Construye las dependencias de la app con la persistencia de layout inyectada.
pub fn build_deps(context: LaunchContext, monitor: Option<Arc<dyn MonitorService>>) -> Deps {
    let save_split: Option<SaveSplit> = match context.config.save_path.clone() {
        Some(path) => Some(Arc::new(move |width: i64, collapsed: bool| {
            config::save_split(&path, width, collapsed)
        })),
        None => None,
    };
    Deps {
        config: context.config,
        monitor,
        keys: context.keys,
        version: env!("CARGO_PKG_VERSION").to_string(),
        save_split,
    }
}

/// Construye la app raíz a partir del contexto de lanzamiento.
pub fn build_app(context: LaunchContext, monitor: Option<Arc<dyn MonitorService>>) -> App {
    App::new(build_deps(context, monitor))
}

fn view_app<'a>(app: &'a App) -> iced::Element<'a, crate::app::Message> {
    app.view()
}

/// Arranca la ventana Iced real; solo la llama el binario.
pub fn run_gui(context: LaunchContext) -> Result<(), String> {
    let monitor = open_monitor("");
    let boot_context = context.clone();
    let boot_monitor = monitor.clone();

    iced::application(
        move || {
            let app = build_app(boot_context.clone(), boot_monitor.clone());
            let task = app.effects_task(app.init());
            (app, task)
        },
        App::update_iced,
        view_app,
    )
    .title(view::TITLE_LABEL)
    .theme(|app: &App| theme::iced_theme(app.theme()))
    .subscription(App::subscription)
    .window(window::Settings {
        size: Size::new(1280.0, 800.0),
        min_size: Some(Size::new(800.0, 520.0)),
        ..Default::default()
    })
    .run()
    .map_err(|error| format!("ejecutar la ventana: {error}"))
}
