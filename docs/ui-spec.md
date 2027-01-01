# Especificación visual y de interacción — `portview` (Iced 0.14)

Fecha: 2027-01-01 · Subfases 0.1.9–0.1.10 · Rama: `feature/composition-hardening`

Este documento fija el diseño visual de la GUI de `portview`, el mapeo desde la
TUI de `tui-port` v0.2.0 y los criterios de accesibilidad que la implementación
debe conservar. La fuente de verdad de datos, estados, textos y guardas sigue
siendo `docs/parity-contract.md`; aquí se concreta su presentación en Iced.

## 1. Alcance de la fase

- **0.1.7 (implementado en `theme.rs` y `view.rs`):** catálogo de temas, tokens
  de color, `readable` para AA, geometría pura en celdas lógicas y shell
  estática renderizable con `iced_test`. No hay ventana real, composition root,
  polling, eventos ni señales: `main.rs` sigue siendo el stub `portview 0.1.0`.
  La shell no lee `/proc` ni datos del host; los estados y el detalle se
  alimentan con valores estáticos de prueba.
- **0.1.8 (implementado en `app.rs`, `app/{keymap,tasks}.rs`,
  `components/{porttable,inspector}` y la shell dinámica de `view.rs`):**
  modelo raíz MVU con efectos puros, adaptador de teclado Iced, tareas con
  watchdog `CancelToken`, tabla y detalle con monitor falso en tests, ratón,
  overlays, toasts y persistencia del layout; sigue sin composition root real
  ni monitor `/proc`.
- **0.1.9 (implementado en `composition.rs`, `cli.rs`, `main.rs`, `app.rs`,
  `view.rs`, `theme.rs`, `components/porttable/*` y
  `components/inspector/view.rs`):** composition root con monitor real
  (`open_monitor("")`; fallo no fatal → `monitor no disponible`) y stub no
  Linux, CLI paritaria (`--version`, `--help`, `--list-themes`, `--list-keys`,
  `--init-config`, `--print-config`, errores saneados `portview: …`), ventana
  Iced **1280×800** con mínimo **800×520**, título/tema/suscripción,
  persistencia de layout inyectada, **modal de confirmación de señales**
  (`SIGKILL`/`SIGTERM`) con revalidación de identidad y botones contextuales
  `SIGKILL`/`SIGTERM` en el pie del detalle (ver §11). `run_gui` solo lo invoca
  el binario y no se ejecuta en tests.
- **0.1.10 (cierre sin cambios visuales):** hardening, wrappers de fuzz en
  `portview-core::fuzz`, workspace separado `fuzz/` y documentación; no añade ni
  modifica widgets, geometría, textos, estados, foco, targets ni contraste. La
  UI implementada es la de 0.1.9 descrita en §2–§11.

En 0.1.7–0.1.10 los tests no abren ventana ni ejecutan
`iced::application(...).run()` ni `iced::run()`. Los tests headless usan
`iced_test::simulator::Simulator::with_size(Settings::default(), Size::new(...), ...)`
(por defecto `1280.0 × 800.0`) con `find`/`click` por texto exacto; no se usan
snapshots de imagen ni comparaciones de color (`matches_hash`/`matches_image`).
`ICED_TEST_BACKEND` no es necesario en el host: el renderer headless elige wgpu
si hay adaptador y, si no, cae a `tiny-skia`; opcionalmente
`ICED_TEST_BACKEND=tiny-skia` fuerza ese backend.

## 2. Ventana y breakpoints

| Parámetro | Valor |
| :--- | :--- |
| Tamaño por defecto (aplicado en 0.1.9, vigente en 0.1.10) | `1280 × 800` px lógicos |
| Tamaño mínimo (aplicado en 0.1.9, vigente en 0.1.10) | `800 × 520` px lógicos |
| Compacto | ancho `< 1024` px |
| Regular | ancho `1024–1439` px |
| Amplio | ancho `≥ 1440` px |

**Aplicado en 0.1.9–0.1.10:** `composition::run_gui` fija la ventana
`1280 × 800` con mínimo `800 × 520`; la vista Iced calcula el layout con el
clamp lógico (`MIN_WIDTH = 40`, `MIN_HEIGHT = 10`) y el split del 62 % descrito
en §2.1. La implementación no tiene condicionales de ancho para los umbrales
`1024`/`1440`: las reglas compacto/regular/amplio de abajo son la referencia de
composición y 0.1.10 no añade breakpoints ni cambios visuales nuevos.
Las verificaciones headless usan el tamaño por defecto del simulador
(`1280 × 800`) y la geometría pura de `view::tests`.

Reglas de composición:

- **Compacto:** chrome condensado (padding lateral de 12 px, controles de
  pestaña sin texto secundario), tabla y detalle mantienen el split mientras
  quepan los mínimos; si no, el detalle se oculta y la tabla ocupa todo el
  ancho. El panel de detalle nunca baja de 24 celdas lógicas de contenido
  equivalente (~240 px) cuando está visible.
- **Regular:** composición base con tabla ~62 % + divisor + detalle ~38 %,
  padding lateral de 16 px.
- **Amplio:** se conserva el 62 % (no se estira el detalle más allá de lo útil);
  el contenido se alinea al inicio y las columnas de datos pueden respirar;
  no se añaden paneles nuevos.
- La ventana real se fija en `composition::run_gui` con
  `window::Settings { size: Size::new(1280.0, 800.0), min_size: Some(Size::new(800.0, 520.0)), ..Default::default() }`;
  la shell estática de 0.1.7 modela el mismo clamp en celdas lógicas
  (`MIN_WIDTH = 40`, `MIN_HEIGHT = 10`) para conservar la paridad de
  `layout.go`.

### 2.1 Geometría lógica (paridad con `tui-port`)

`view.rs` replica `internal/tui/app/{layout.go,model.go}` en celdas lógicas:

- `canvas`: clamp mínimo `40 × 10`.
- Bandas: `HEADER_ROWS = 2` (title bar + pestañas), `FOOTER_ROWS = 1`
  (status bar), `body_height = height - 3`.
- Split: 62 % de la tabla con `min_table = 40`, `min_inspector = 24`,
  divisor de 1 celda y paso de teclado/arrastre `SPLIT_STEP = 2`; el clamp
  superior es `max(width - min_inspector - 1, min_table)`.
- `splitter_bounds`: una celda en `x = table_width - 1`, solo si hay split.
- `collapse_bounds` / `collapse_label`: botón derecho `[>]` (detalle visible) o
  `[<]` (minimizado), solo si cabe tras las pestañas y controles.
- `mark_tabs`: rectángulos de `" 1 Listen "`, `" 2 Conectadas "`,
  `" 3 Todas "` separados por `│`.
- Cuando el detalle está minimizado o no cabe el split, la tabla ocupa todo el
  ancho y `inspector_rect` queda vacío, pero `detail_rect` conserva la
  geometría de la forma visible (`split_width(width, explicit)`), tal como en
  Go.
- `tab_at`, `panel_at`, `on_splitter` y `on_collapse` resuelven hit-testing
  sobre esa geometría.

En la GUI, el cuerpo se compone con widgets nativos (`row`, `container`,
`stack`, `space`, `text`) usando porciones proporcionales al ancho lógico del
split; el divisor gráfico mide **8 px** (target mínimo) aunque en celdas lógicas
sea una celda.

## 3. Chrome de tres bandas

1. **Title bar (44 px):** `portview — monitor de puertos` a la izquierda y la
   versión a la derecha en una píldora (fondo `selection`, radio 6 px, texto
   mono 12 px). La versión se sanea con `textsafe::sanitize` y se recorta de
   espacios antes de mostrarla; si queda vacía no se pinta. Fondo `header`,
   texto de título `accent` legible sobre `header` (18 px, bold, sans).
2. **Barra de pestañas (44 px):** pestañas segmentadas `1 Listen`,
   `2 Conectadas`, `3 Todas` separadas por `│`. La activa lleva fondo
   `selection`, texto `accent` legible, bold y borde de foco; las inactivas
   fondo `header` y texto `muted` legible. A la derecha, controles `? ayuda`,
   `, config` y el botón `[>]`/`[<]` de minimizar/mostrar detalle.
3. **Status bar (34 px):** módulo `portview`, spinner a la izquierda si hay
   lectura en curso, totales `puertos: N · N listen · N conn · N procs · rss …`
   y, a la derecha, hints con las teclas efectivas del keymap: foco, ayuda y
   salida (por defecto `tab foco · ? ayuda · q salir`). Fondo `header`, módulo
   en `accent` legible, totales y hints en `muted`/`green` legibles.

El cuerpo contiene la tabla a la izquierda, el divisor de 8 px y el detalle a la
derecha. La tabla muestra su título `puertos`, meta (`escuchando · sin puertos ·
orden: puerto`), cabeceras `PROTO ENDPOINT ESTADO PROCESO RSS` (mono 12 px,
bold), línea de filtro cuando hay filtro (`filtro: …`), estado vacío o filas, y
pie con hints del keymap (`↑↓ mover · s orden · / filtro · x kill · t TERM ·
r refrescar`). El detalle muestra `detalle · socket`, meta `socket`, secciones
`socket`, `proceso` y `puertos del proceso (N)`, con `selecciona un puerto`
como placeholder cuando no hay selección y pie `↑↓ mover · pgup/pgdn página`.

## 4. Tipografía y escala

- **Datos y monoespaciado (`Font::MONOSPACE`):** cabeceras de tabla, filas,
  endpoints, estados, PID, RSS, filtro, versión, valores del detalle, cmdline,
  pie de panel y líneas de teclas.
- **Chrome y sans (`Font::default()`):** título, pestañas, controles, títulos
  de sección, etiquetas, textos de estado vacío, toasts y modales.

| Tamaño | Uso |
| :---: | :--- |
| 12 px | Versión, meta de panel, cabeceras de tabla, status bar, pies y hints |
| 13 px | Pestañas, filas de tabla, filtro, campos del detalle, cuerpo de modales y toast |
| 14 px | Título de sección, título del detalle, estado vacío, placeholder, iconos |
| 18 px | Título de la aplicación y título de modal |
| 22 px | Reservado para encabezados de sección destacados en 0.1.9 (métricas o resumen), sin uso en 0.1.7 |

Pesos: `Normal` para texto corrido y `Bold` para títulos, pestaña activa,
cabeceras de tabla, módulo de status, icono del toast y énfasis de estado.

## 5. Estados de interacción

| Estado | Regla visual |
| :--- | :--- |
| **Hover** | Pestañas y controles aclaran el fondo un paso (`selection` sobre `header`) y el puntero cambia a `Pointer` en controles clicables (0.1.8+). |
| **Pressed** | Fondo `selection` y texto `accent` legible; sin desplazamiento de layout. |
| **Focus** | Anillo/borde de 1 px en `accent` legible (contraste ≥ 3:1 no textual) y visible en tabla/detalle/pestaña/modal; nunca solo cambio de color: el control conserva su etiqueta y, si aplica, `▸`. |
| **Selected** | Fila: fondo `selection`, texto `foreground`, marcador `▏` en la primera celda (`selection_marker`); puerto seleccionado del proceso marcado con `▸`. No se usa video inverso. |
| **Disabled** | Texto `muted` legible atenuado y fondo `canvas`/`header`; sin `on_press`; el estado se acompaña de texto (`sin puertos`, `no disponible`) cuando oculta una acción. |
| **Error** | Texto `red` legible sobre `canvas`/`modal`, prefijo literal `error: ` en la línea o campo afectado, y toast `✓ aviso: …` (el icono `✓` identifica el aviso aunque no se perciba el color). |

La barra de estado muestra un spinner estático (`⠋`) mientras `loading` es
verdadero; en 0.1.8 la animación se suscribe al runtime.

## 6. Targets y espaciado

- Controles interactivos (pestañas, botones de modal, `[>]`/`[<]`, controles de
  ayuda/config): **≥ 32 × 28 px lógicos** de área clicable.
- Divisor/asa de split: **≥ 8 px** de ancho o alto, con glifo `│` centrado y
  color de acento (estado normal `divider_focus`).
- Filas de tabla: altura mínima 28 px, padding horizontal 12 px.
- Separación entre controles: 8–12 px; padding de panel 12–16 px; padding de
  modal 24 px; radio de píldoras/botones 8 px, modal 12 px, toast 10 px.
- Cabeceras y campos mantienen alineación monoespaciada para que los dígitos de
  puertos/PID/RSS no bailen al refrescar.

## 7. Textos (español)

Todos los textos visibles están en español y son literales estables (los datos
de host, cuando existan en 0.1.9, pasan por `textsafe::sanitize`):

- Título: `portview — monitor de puertos`; módulo: `portview`.
- Pestañas: `1 Listen`, `2 Conectadas`, `3 Todas`.
- Cabeceras: `PROTO`, `ENDPOINT`, `ESTADO`, `PROCESO`, `RSS`.
- Estados vacíos: `cargando…`, `sin coincidencias para el filtro`,
  `sin puertos en esta pestaña`,
  `monitor no disponible · revisa el acceso a los procesos del sistema · pulsa <tecla> para reintentar`,
  `sistema no soportado · pulsa <tecla> para reintentar`, y `error: <detalle>`
  para fallos genéricos.
- Detalle: `detalle · socket`, secciones `socket`, `proceso`,
  `puertos del proceso (N)`, placeholder `selecciona un puerto`,
  `sin proceso identificable`, `sin puertos` y
  `uid <N> · ejecuta como root para ver todos los procesos`.
- Ayuda: `portview · atajos`, `esc  cerrar la ayuda`.
- Configuración: `configuración`, `archivo: sin archivo (defaults)`,
  `tema: <nombre>`, `overrides: N`, `ancho de la tabla: auto|N`,
  `sin overrides`, `edita el archivo y reinicia para aplicar`.
- Toast: `✓` + `aviso: <mensaje saneado>`.
- Botones contextuales del detalle: `señal:` + `SIGKILL` / `SIGTERM`
  (etiquetas textuales; deshabilitados sin selección o con `writing`).
- Modal de confirmación de señal (0.1.9): ver §11.

Ningún texto no literal (nombre de proceso, usuario, cmdline, filtro, ruta o
valores de configuración, errores, avisos) se pinta sin `textsafe::sanitize`.
La versión de la title bar y el mensaje del toast se sanean en `view.rs`.

## 8. Truncado y densidad

Prioridad de sacrificio al reducir ancho (se recorta primero lo primero, igual
que `layoutFor` de `porttable`):

1. `name` (proceso): ancho natural máx. 20, mínimo 8; truncado por la derecha
   con `…`.
2. `endpoint`: ancho natural máx. 18, mínimo 10; **truncado por la izquierda**
   (`…<cola>`) para conservar el puerto, que identifica más que la dirección.
3. `state`: mínimo 6.
4. `rss`: mínimo 5; formato `0 B`, `1.0 KiB`, `1.5 MiB`, `2.0 GiB`.
5. `proto`: mínimo 3.

Las columnas se separan con dos espacios; la cabecera usa los mismos anchos
que las filas. Si aun así no cabe, la línea completa se recorta al ancho del
panel. En el detalle, la cmdline se sanea, se envuelve en palabras hasta 6
líneas y se marca el corte con `…`; los campos largos se recortan al ancho del
detalle. En la GUI las celdas de tabla/filtro se recortan con `clip_cells` y se
rellenan con `pad_line`/`fit_box` en la geometría pura; en 0.1.9 el layout de
Iced mantiene los mismos mínimos.

## 9. Accesibilidad y contraste AA

- **Criterio:** WCAG 2.1 AA; texto normal ≥ **4.5:1** y componentes/objetos
  gráficos ≥ **3:1**. La luminancia relativa se calcula con la fórmula sRGB de
  WCAG (`Color::relative_contrast` de Iced).
- **Tokens exactos:** `Tokens::apply(theme)` conserva los colores exactos de
  `styles.go` para las 4 paletas (`tokyonight-night` default,
  `catppuccin-mocha`, `dracula`, `gruvbox-dark`) y no usa estado global mutable.
  Los tests `theme::tests::{apply_builds_tokens, apply_builds_the_redesign_tokens}`
  verifican esos valores.
- **Normalización `readable`:** los tokens crudos de `tui-port` tienen pares que
  no llegan a AA (por ejemplo `muted` sobre `header` en Tokyo Night ≈ 2.83:1 o
  `accent` sobre `selection` en Dracula ≈ 3.79:1). Para texto informativo la UI
  no usa el color crudo: llama a `Tokens::readable(color, background)` (o
  `Theme::readable`), que mezcla `color` hacia el `foreground` del tema en
  pasos sRGB hasta alcanzar ≥ 4.5:1 sobre ese fondo concreto. Si ya cumple,
  devuelve el color original. Los tokens de `theme.rs` siguen siendo los de Go;
  `readable` es la capa de presentación accesible y `theme::tests::contrast_meets_wcag_aa`
  recorre las 4 paletas y los pares usados.

Pares verificados por tema (texto, ≥ 4.5:1):

| Uso | Color base | Fondos probados |
| :--- | :--- | :--- |
| Texto principal, valores, cmdline | `foreground` | `canvas`, `header`, `selection`, `modal` |
| Títulos, sección, pestaña activa, módulo, modal | `accent` vía `readable` | `canvas`, `header`, `selection`, `modal` |
| Meta, etiquetas, hints, placeholder | `muted` vía `readable` | `canvas`, `header`, `selection`, `modal` |
| Estados correctos, hint key, icono toast | `green` vía `readable` | `canvas`, `header`, `selection`, `modal` |
| Errores, `error:`, estado no disponible | `red` vía `readable` | `canvas`, `header`, `selection`, `modal` |

Pares no textuales (≥ 3:1): borde de foco y divisor activo (`accent` sobre
`canvas`/`header`), marcador de selección `▏` (`accent` sobre `selection`),
borde del toast e icono `✓` (`green` sobre `modal`), borde de foco de botones
de modal y contextuales (`accent` legible sobre `modal`/`canvas`). El token
`divider` crudo es decorativo (relleno de 1 celda); el asa interactiva del
split usa `divider_focus`/acento para cumplir 3:1.

- **Tema de Iced (`theme::iced_theme`):** construye `Theme::custom` con
  `Palette { background: canvas, text: foreground, primary: accent, success:
  green, warning: accent, danger: red }` (la paleta propia no define amarillo);
  no altera `Tokens` ni los colores exactos de las vistas. Se verifica en
  `integration_configured_theme_is_applied`.

### 9.1 No depender solo del color

- Selección de fila: marcador `▏` + fondo + texto.
- Puertos del proceso: marcador `▸` en el seleccionado.
- Errores: prefijo literal `error: ` o texto accionable (`monitor no
  disponible`, `sistema no soportado`).
- Avisos: icono `✓` y prefijo `aviso: `.
- Minimizar/mostrar detalle: etiqueta textual `[>]` / `[<]`.
- Foco: borde/realce + posición y etiqueta del control (nunca solo color).

## 10. Overlays

- **Ayuda (`?`) y configuración (`,`):** modales centrados sobre el shell con
  `stack` + `opaque` + `mouse_area`; están por encima de la geometría base sin
  cambiar su tamaño, atenúan/bloquean la interacción del fondo y muestran
  borde `accent` legible, fondo `modal`, padding 24 px, radio 12 px y ancho
  máximo 640 px. El overlay de configuración es read-only y lista archivo,
  tema, overrides ordenados, ancho de tabla (`auto` o número, con
  `· detalle minimizado`) y la nota de reinicio.
- **Toast:** abajo a la derecha (equivalente a `toastOverlay` de Go), con
  `✓ aviso: …`, borde `green` legible, fondo `modal`, radio 10 px, sin
  bloquear el resto de la UI y sin alterar la geometría. Duración 3 s en el
  modelo (0.1.8+); el texto se sanea.
- Los overlays no se apilan: ayuda y configuración tienen prioridad sobre el
  toast, como en `app/layout.go:render`.
- **Prioridad del modal de confirmación:** se pinta por encima de drag, ayuda,
  configuración y toast sin alterar la geometría base; su capa `opaque` +
  `mouse_area` (press/scroll `Noop`) bloquea clics y rueda del fondo mientras
  está visible.

## 11. Modal de confirmación de señales (implementado en 0.1.9)

`portview` exige confirmación explícita antes de enviar `SIGKILL` o `SIGTERM`
(única divergencia de UX aceptada en el contrato de paridad). Implementado en
`app.rs`, `view.rs` (`signal_modal`), `components/porttable/{model,update}.rs`
(`SignalPrompt`, `prepare_signal`) y `components/inspector/view.rs`
(`view_with_actions`):

- Se abre al intentar `x` (SIGKILL) o `t` (SIGTERM) con foco en la tabla
  (scope `ports`, interceptado antes de `forward_key`) o desde los botones
  contextuales del pie del detalle, solo si pasan las guardas de seguridad
  (dueño conocido, PID > 1 y distinto del propio, `StartTicks != 0`, sin
  `writing`). Si las guardas fallan, se muestra el aviso correspondiente
  (`sin proceso identificable`, `proceso protegido`, `identidad del proceso no
  verificada` o `enviando señal…`) y **no** se abre el modal. Con ayuda,
  configuración o el propio modal abiertos no se abre otro modal.
- Contenido saneado: título `confirmar señal`; señal `SIGKILL` o `SIGTERM`;
  proceso saneado `nombre (pid N)`; socket saneado (`proto · endpoint ·
  estado`); advertencia explícita `esta acción no se puede deshacer` en rojo
  legible; botones `cancelar` y `confirmar SIGKILL`/`confirmar SIGTERM`.
  Todos los textos no literales pasan por `textsafe::sanitize`.
- Foco inicial en `cancelar`; estado `ModalFocus::{Cancel, Confirm}`. `esc`
  cancela; `enter` activa el botón enfocado (`cancelar` cierra sin comando,
  `confirmar` confirma); `tab`, `shift+tab`, `left` y `right` mueven el foco
  entre ambos botones; cualquier otra tecla (`q`, `?`, `,`, `x`, `t`, etc.) se
  ignora mientras el modal está abierto. `ctrl+c` sale siempre.
- Cancelar (botón, `esc` o `enter` sobre `cancelar`, o `Message::ModalCancel`)
  cierra sin emitir comando. Confirmar (`confirmar <SEÑAL>` o `enter` con foco
  en confirmar) revalida `table.prepare_signal(señal)` inmediatamente antes y
  compara `ProcessRef` (`pid` + `start_ticks`) y `socket_id` con el prompt
  mostrado: si cambió o ya no es válido, cierra sin `Kill`, inyecta
  `MonitorError::Domain(Error::ProcessChanged)` en `action_err` y muestra
  `error: el proceso cambió; refresca la tabla` en el pie más toast saneado
  `aviso: el proceso cambió; refresca la tabla`; si coincide llama a
  `start_action` y emite `Effect::Table(Kill)` con `ProcessRef`. `writing`
  muestra `enviando señal…` y bloquea una segunda señal. Éxito →
  `kill -9 enviado a <nombre> (pid N)` o `SIGTERM enviado a <nombre> (pid N)`
  + recarga (`start_load`); fallo → `error: …` + toast `aviso: …` saneado, sin
  cerrar silenciosamente el error.
- Mientras el modal está abierto bloquea teclado, clics y rueda del fondo
  (salvo `ctrl+c`, que sale siempre) mediante la capa `opaque` + `mouse_area`
  del overlay y guardas en `App::handle_key`/`handle_click`/`handle_motion`/
  `handle_release`/`handle_wheel`. Los botones contextuales `SIGKILL`/`SIGTERM`
  del pie del detalle están deshabilitados sin selección o con `writing`,
  tienen tamaño ≥ 32 × 28 px lógicos, borde/foco `accent` legible ≥ 3:1, texto
  AA y etiquetas textuales; emiten `Message::SignalRequest(Signal)` y nunca
  `Kill` directo. Con foco en el detalle, `x`/`t` siguen el scope `inspector`.
- Accesibilidad: botones del modal ≥ 32 × 28 px con padding `[8, 14]`, foco
  visible con borde `accent` de 2 px sobre fondo `selection` (≥ 3:1) y texto AA
  (`Tokens::readable`); las etiquetas textuales indican señal y proceso sin
  depender solo del color (el rojo se reserva para la advertencia).

## 12. Verificación

- `theme::tests::` (6): catálogo, lookup estricto, tokens base, colores
  exactos de los 24 pares del rediseño de `styles_test.go`, contraste AA en
  las 4 paletas y nombres válidos en el error de tema. `theme::iced_theme` se
  verifica en `integration_tests::integration_configured_theme_is_applied`
  (sin tests nuevos en `theme::tests`).
- `view::tests::` (7): title bar/versión/pestañas/cabeceras, estados vacíos,
  secciones/placeholder del detalle, geometría y clamp del split, geometría
  oculta del detalle minimizado, hit-testing y shell headless con `iced_test`.
- `cli::tests` (13): `version_line`, `print_themes`, `print_keys`,
  `print_config`, `print_config_defaults`,
  `print_config_rejects_unknown_theme`, `help_writes_usage_and_exits_zero`,
  `version_and_catalog_flags_skip_config`,
  `init_config_writes_template_and_force`,
  `print_config_resolves_theme_and_defaults`,
  `dispatch_applies_overrides_and_rejects_invalid_override`,
  `dispatch_returns_launch_context_for_gui`,
  `dispatch_errors_are_sanitized_and_exit_one`.
- `integration_tests` (12, filtro `integration`): boot/carga inicial,
  snapshot/filas/detalle, monitor no disponible accionable, modal cancelar sin
  señal, confirmar `SIGKILL` con `ProcessRef` y recarga, confirmar `SIGTERM`
  con fallo+toast, botones contextuales, foco de teclado inicial en cancelar,
  overlays ayuda/config/toast, tema configurado, persistencia de layout por
  callback y fixture `/proc` temporal con `open_monitor`.
- `security_tests` (10, filtro `security`): saneamiento de nombre/socket del
  modal, bloqueo de teclado/ratón del fondo salvo `ctrl+c`, guardas de proceso
  no verificado/protegido/sin dueño, revalidación de identidad al confirmar,
  error de proceso reciclado reportado y saneado, stderr/errores CLI saneados,
  metadatos del detalle y endpoint de fila de tabla neutralizados en la app y
  `security_error_summaries_cover_contract` (10 textos de `describe_error` y
  `summarize`/`Signal` en una línea de ≤ 160 celdas saneadas).
- `porttable` (33), `inspector` (14 reales; filtro `inspector` 15 por colisión
  con `app::tests::toggle_inspector_persists`) y `app::` (28) conservan sus
  conteos sin tests nuevos en esos módulos;
  `config::tests::print_config_json_serializes_defaults` añade 1 en core y
  0.1.10 añade 1 test en `security_tests` (H1), sin nuevos en `porttable`,
  `inspector`, `app::` ni `keymap::` (las tablas existentes se amplían).
  Total 257 (134 core + 123 app).
- Estados, foco, targets (≥ 32 × 28 px lógicos en botones del modal y
  contextuales) y contraste AA son los implementados y verificados en 0.1.9
  (§5, §6, §9 y §11); 0.1.10 no añade cambios visuales.
- Sin goldens de color, sin `matches_hash`/`matches_image`, sin `time::sleep`,
  sin `unsafe`, sin mutar variables de entorno en tests y sin leer `/proc`,
  `$HOME` ni XDG reales (fixtures temporales con `std::env::temp_dir`).
- 0.1.10 no añade cambios de UI; añade wrappers de fuzz, workspace `fuzz/`,
  hardening H1–H5 y 1 test nuevo de seguridad
  (`security_error_summaries_cover_contract`); total 257 (134 core + 123 app).
  El gate final completo se ejecutó una única vez el 2027-01-01 con 257 tests
  verdes; el smoke manual de fuzz no modifica la UI.
