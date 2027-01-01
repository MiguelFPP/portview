# portview

Port en **Rust + Iced** de [`tui-port`](https://github.com/MiguelFPP/tui-port) con
una interfaz gráfica de escritorio. La pregunta que responde es la misma:
"¿quién tiene este puerto?". Cada fila es un socket del kernel, la columna de
proceso es su dueño y el detalle concentra el resto (usuario, ppid, RSS, hilos,
hora de arranque, cmdline y todos los puertos del proceso). Desde la interfaz se
puede terminar el proceso con las mismas guardas de seguridad de `tui-port`,
más una confirmación explícita en un modal.

Estado actual: **v0.1.0 en desarrollo** (rama `feature/composition-hardening`,
sin releases publicadas). La GUI, el adaptador `/proc`, la CLI, la configuración
y el keymap están implementados; el contrato de paridad y el detalle de la
especificación viven en [`docs/parity-contract.md`](docs/parity-contract.md) y
[`docs/ui-spec.md`](docs/ui-spec.md).

## Por qué

`htop` ordena por CPU y memoria; los puertos quedan escondidos en `ss`, `lsof`,
`netstat` o `fuser`. `tui-port` resuelve eso en la terminal; `portview` lleva la
misma unidad de trabajo —el socket— a una ventana de escritorio, manteniendo la
atribución al proceso dueño y las señales verificadas.

## Características implementadas

- **Tabla de puertos:** una fila por socket con `PROTO`, `ENDPOINT`, `ESTADO`,
  `PROCESO` y `RSS`. El endpoint usa `*` para el comodín y corchetes para IPv6;
  cuando no cabe, se recorta por la izquierda para no perder el puerto.
- **Pestañas:** `Listen`, `Conectadas` y `Todas` (teclas `1`/`2`/`3`, por
  defecto `Listen`), filtrando el mismo snapshot sin volver a leer `/proc`.
- **Orden y filtro en vivo:** orden por puerto, RSS, proceso y PID (tecla `s`),
  con desempate por puerto local, protocolo e inode. El filtro (`/`, hasta 64
  caracteres, sin distinguir mayúsculas) busca en protocolo, endpoint local,
  remoto, estado, UID y usuario, y también en PID y nombre si el socket está
  atribuido.
- **Detalle:** secciones `socket` (proto, local, remoto, estado, uid, inode),
  `proceso` (nombre, usuario, ppid, RSS, hilos, inicio con antigüedad y cmdline
  ajustada) y `puertos del proceso`, con el socket seleccionado marcado con
  `▸`. El panel se minimiza con `f2` o el botón `[>]`/`[<]` y se redimensiona
  con `shift+left`/`shift+right` o arrastrando el divisor.
- **Refresco cada 1 s con una sola lectura en vuelo:** las respuestas tardías se
  descartan por secuencia y un fallo conserva el último snapshot bueno; `r`
  fuerza una lectura. Las lecturas y las señales tienen tiempo límite (3 s y
  5 s) y la cancelación se propaga como `cancelado`/`tiempo agotado`.
- **Señales con guardas y confirmación modal:** `x` envía `SIGKILL` y `t`
  `SIGTERM`, pero primero se abre el modal `confirmar señal` (ver
  [Señales y confirmación](#señales-y-confirmación)). Las guardas rechazan
  sockets sin dueño, `pid <= 1`, el propio PID, procesos sin `start_ticks` y
  señales concurrentes; la identidad viaja como `ProcessRef` (PID + ticks de
  arranque).
- **Tema:** cuatro paletas (`tokyonight-night` por defecto, `catppuccin-mocha`,
  `dracula`, `gruvbox-dark`), con contraste WCAG AA para texto; el tema se
  aplica también a Iced.
- **Overlays y avisos:** ayuda (`?`), configuración read-only (`,`), toast
  `✓ aviso: …` de 3 s y errores con prefijo `error: `; todo texto no literal
  pasa por `textsafe::sanitize`.
- **Layout persistente:** la posición del divisor (`split_width`) y el estado
  minimizado del detalle (`split_collapsed`) se guardan en el archivo de
  configuración con escritura atómica.
- **CLI completa:** `--version`, `--list-themes`, `--list-keys`, `--config`,
  `--theme`, `--init-config`, `--force`, `--print-config` y `--help`/`-h`.
- **Configuración JSON estricta:** solo `theme`, `split_width`, `split_collapsed`
  y `keys`; archivo regular de hasta 1 MiB; escritura atómica con permisos
  `0600` y directorios `0750`.
- **Keymap configurable:** 31 acciones en 4 scopes (`root`, `ports`,
  `inspector`, `filter`) con overrides en `keys` y teclas reservadas.

## Stack

| Componente | Uso |
| :--- | :--- |
| Rust | Edición 2024, `rust-version = "1.88"` en el `Cargo.toml` raíz |
| GUI | `iced 0.14.0` (feature `tokio`); `iced_test 0.14.0` como dev-dependency |
| Núcleo | `portview-core`: dominio puro, `textsafe`, puertos, adaptador `/proc`, config y keymap |
| Linux | `nix 0.32.0` solo bajo `cfg(target_os = "linux")` (features `fs`, `user`, `signal`, `process`) |
| Otros | `serde`/`serde_json`/`directories`/`thiserror`/`unicode-general-category`; `tempfile` en tests |
| Fuzz | Workspace separado `fuzz/` con `libfuzzer-sys 0.4.13`, 7 targets y 43 seeds iniciales |
| CI | GitHub Actions (`ubuntu-latest`, Rust estable): `make fmt-check`, `make lint`, `cargo check --workspace --all-targets --locked`, `make test`, `make build`, `cargo build --workspace --release --locked`, smoke CLI, `cargo check` del stub en `x86_64-pc-windows-gnu` y `make doc` con `RUSTDOCFLAGS="-D warnings"` |

No hay Docker/Compose ni FFI: la validación se ejecuta en el host con Cargo y el
`Makefile`.

## Estructura del proyecto

```text
portview/
├── .github/workflows/ci.yml   # CI en push y PR a main y develop
├── crates/
│   ├── portview-core/         # dominio puro, textos seguros, puertos, /proc, config, keymap
│   └── portview-app/          # binario `portview`: CLI, composición y GUI Iced
├── docs/
│   ├── parity-contract.md     # contrato de paridad con tui-port v0.2.0
│   └── ui-spec.md             # especificación visual y de interacción
├── fuzz/                      # workspace separado de fuzzing (7 targets, 43 seeds)
├── Makefile                   # targets oficiales (fmt, lint, test, build, doc)
├── Cargo.toml / Cargo.lock    # workspace y dependencias fijadas
├── config.example.json        # configuración de ejemplo válida
├── LICENSE
├── README.md
└── SECURITY.md
```

`portview-core` no depende de Iced ni del sistema operativo en `domain`; la GUI
consume el puerto `MonitorService` y los tests usan un monitor falso o fixtures
temporales de `/proc`, nunca el `/proc` del host.

## Requisitos

- **Desarrollo:** Rust estable con soporte para la edición 2024. El mínimo
  declarado es `rust-version = "1.88"`; el host donde se validó es `1.101.0`.
- **Ejecución:** Linux con `/proc` (el adaptador funcional). En macOS y Windows
  el proyecto compila con `UnsupportedService`, que devuelve `ErrUnsupported`
  en `snapshot` y `kill`; no hay adaptador de sistema para esas plataformas.
- `cargo` y `make`. Si `cargo` no está en el `PATH` de la shell no interactiva,
  exporta primero `PATH="$HOME/.cargo/bin:$PATH"`.

## Compilación y ejecución

```bash
make build                         # cargo build --workspace
cargo run --bin portview -- --help
./target/debug/portview --theme dracula
```

El binario público es `portview`. `--version` imprime `portview 0.1.0`
(`CARGO_PKG_VERSION`, sin sufijo de commit inyectado).

### Flags, entorno y precedencia

| Flag / variable | Efecto |
| :--- | :--- |
| `--version` | Imprime la versión y sale (no lee configuración) |
| `--list-themes` | Lista las 4 paletas y marca `(default)`; sale sin leer configuración |
| `--list-keys` | Lista las acciones y sus teclas por defecto en TSV; sale sin leer configuración |
| `--config FILE` | Ruta del JSON de configuración |
| `--theme NAME` | Tema de color |
| `--init-config` | Escribe la plantilla base y sale |
| `--force` | Permite sobrescribir con `--init-config` |
| `--print-config` | Imprime la configuración resuelta en JSON y sale |
| `--help`, `-h` | Muestra la ayuda y sale con código 0 |
| `PORTVIEW_CONFIG` | Ruta del JSON si no se pasa `--config` |
| `PORTVIEW_THEME` | Tema si no se pasa `--theme` |

La precedencia es **flags > entorno > archivo > valores por defecto** para ruta y
tema. Una ruta explícita inexistente es un error; la ruta por defecto ausente se
ignora. `--version` y `--list-*` no leen el archivo y `--init-config` gana sobre
`--print-config`. Los errores van a `stderr` con prefijo `portview: ` (saneado)
y código de salida 1.

La ruta por defecto es `$XDG_CONFIG_HOME/portview/config.json` (si no está
definida, el directorio de configuración del usuario resuelto por `directories`).

### Configuración JSON

Esquema estricto: solo las cuatro claves siguientes; campos desconocidos, JSON
inválido, datos extra o `split_width` negativo son error.

| Clave | Tipo | Descripción |
| :--- | :--- | :--- |
| `theme` | string | Nombre de un tema del catálogo |
| `split_width` | entero ≥ 0 | Ancho de la tabla en celdas lógicas; `0` = automático |
| `split_collapsed` | bool | Detalle minimizado al arrancar |
| `keys` | objeto | Overrides de atajos: `acción → string` o lista de strings |

Ejemplo válido (igual a [`config.example.json`](config.example.json)):

```json
{
  "theme": "catppuccin-mocha",
  "split_width": 44,
  "split_collapsed": false,
  "keys": {
    "help": ["h"],
    "ports_sort": ["o"],
    "ports_kill": ["K"]
  }
}
```

El archivo debe ser un archivo regular de hasta 1 MiB: se rechazan symlinks,
FIFOs y dispositivos. `--init-config` y el guardado del layout escriben de forma
atómica (temporal en el directorio destino + `rename`), con permisos `0600` y
directorios `0750`; nunca siguen un symlink al escribir y no sobrescriben un
archivo inválido.

## Atajos de teclado y keymap

`--list-keys` imprime una tabla TSV con cabecera
`accion scope teclas tipo`, con una fila por binding y `tipo` igual a
`configurable` o `fija`.

| Scope | Acción | Teclas por defecto |
| :--- | :--- | :--- |
| `root` | `quit` | `q`, `ctrl+c` (fija) |
| `root` | `help` | `?` |
| `root` | `config` | `,` |
| `root` | `tab_listen` / `tab_connected` / `tab_all` | `1` / `2` / `3` |
| `root` | `focus_next` / `focus_prev` | `tab` / `shift+tab` |
| `root` | `toggle_inspector` | `f2` |
| `root` | `split_shrink` / `split_grow` | `shift+left` / `shift+right` |
| `ports` | navegación | `up`/`k`, `down`/`j`, `pgup`, `pgdown`, `home`, `end` |
| `ports` | `ports_sort` | `s` |
| `ports` | `ports_filter` / `ports_clear_filter` | `/` / `esc` |
| `ports` | `ports_kill` / `ports_term` | `x` / `t` |
| `ports` | `ports_refresh` | `r` |
| `inspector` | navegación | `up`/`k`, `down`/`j`, `pgup`, `pgdown`, `home`, `end` |
| `filter` | `filter_apply` / `filter_cancel` | `enter` / `esc` (fijas) |

Los overrides se declaran en `keys` usando el ID de la acción. Se rechazan
acciones desconocidas o no configurables, listas vacías, teclas inválidas,
teclas reservadas (`ctrl+c`, `esc`, `enter`) y conflictos dentro del mismo
scope. `ctrl+c` sale siempre, también con filtro, overlay o modal abiertos.

## Temas

Cuatro paletas en orden: `tokyonight-night` (default), `catppuccin-mocha`,
`dracula` y `gruvbox-dark`. `--list-themes` muestra nombre, descripción y cuál es
el `(default)`. Los tokens conservan los colores de `tui-port`; para texto
informativo la UI aplica `readable`, que mezcla hacia el `foreground` hasta
alcanzar ≥ 4.5:1 WCAG AA sobre el fondo real, y los pares no textuales usados
cumplen ≥ 3:1.

## Ventana, layout y avisos

- Tamaño por defecto **1280 × 800** px lógicos, mínimo **800 × 520**.
- Pestañas `1 Listen`, `2 Conectadas`, `3 Todas`; tabla y detalle con foco
  intercambiable (`tab`/`shift+tab`).
- Panel de detalle minimizable (`f2`, botón `[>]`/`[<]`) y divisor de 8 px
  arrastrable.
- Ayuda (`?`) y configuración (`,`) como overlays que bloquean el fondo y se
  cierran con su tecla o `esc`.
- Toast `✓ aviso: <mensaje saneado>` en la esquina inferior derecha durante 3 s;
  los errores de tabla/detalle se muestran con el prefijo literal `error: `.

## Señales y confirmación

1. `x` (`SIGKILL`) o `t` (`SIGTERM`) sobre la tabla, o los botones contextuales
   `SIGKILL`/`SIGTERM` del pie del detalle, solo abren el modal si pasan las
   guardas: socket con dueño atribuido, `pid > 1` y distinto del propio proceso,
   `start_ticks != 0` y sin otra señal en curso.
2. El modal `confirmar señal` muestra señal, proceso saneado `nombre (pid N)`,
   socket saneado y la advertencia `esta acción no se puede deshacer`. El foco
   inicial está en `cancelar`; `esc` cancela, `enter` activa el botón enfocado,
   `tab`/`shift+tab`/`left`/`right` mueven el foco y cualquier otra tecla (salvo
   `ctrl+c`, que sale siempre) se ignora mientras el modal está abierto.
3. Confirmar revalida `ProcessRef` (PID + `start_ticks`) y `socket_id`
   inmediatamente antes de enviar la señal. Si el proceso cambió o ya no es
   válido se cierra sin señal y se muestra
   `error: el proceso cambió; refresca la tabla`; si coincide se envía la señal
   por `nix::sys::signal::kill` (sin shell ni `kill(1)`), nunca por un PID suelto.
   Éxito → aviso y recarga; fallo → `error: …` + toast saneado.

## Permisos: la parte que importa

Las tablas `/proc/net/{tcp,tcp6,udp,udp6}` son legibles por cualquier usuario,
así que la lista de sockets se ve completa. Lo que **no** es libre es la
atribución: leer `/proc/<pid>/fd` para resolver el inode del socket solo está
permitido para procesos propios (o con la capacidad `CAP_SYS_PTRACE`/root, que
es la misma comprobación del kernel).

| Ejecución | Qué se ve |
| :--- | :--- |
| usuario normal | Todos los sockets; solo los procesos del usuario quedan atribuidos |
| `root` | Todos los sockets y todos los procesos atribuidos |
| binario con `CAP_SYS_PTRACE` | Igual que root para la atribución, sin ser root |

Los sockets sin dueño resuelto se muestran con `?` en `PROCESO` y `-` en `RSS`,
con un aviso en el detalle explicando cómo resolverlo.

Dentro de un contenedor solo se ve el espacio de nombres de red y de procesos
del contenedor; para uso real conviene ejecutar el binario en el host.

> **Advertencia:** ejecutar la aplicación con `sudo` da a un programa interactivo
> acceso de lectura a los descriptores de todos los procesos y capacidad de
> terminarlos. Úsalo solo en máquinas propias y con el binario compilado desde
> una fuente verificada.

## Plataformas y limitaciones conocidas

| Sistema | Estado |
| :--- | :--- |
| Linux | Funcional: adaptador `/proc` completo (sockets, procesos, señales) |
| macOS, Windows y otros | Compila con `UnsupportedService`, que devuelve `ErrUnsupported` |

- `started_at` se muestra en **UTC** (sin zona horaria; `std` no la expone).
- `--version` no inyecta el commit: imprime solo `portview 0.1.0`.
- `Snapshot.truncated` se propaga desde el adaptador (`MAX_SOCKETS`,
  `MAX_PROCESSES`, tablas de `/proc` cortadas) pero **ninguna vista lo muestra**,
  igual que en `tui-port`.
- UDP con estado `07` se muestra como `listen` (paridad con `tui-port`).
- El fuzzing es manual con nightly y `cargo-fuzz`, y queda **fuera de CI**; el
  smoke manual acotado de los 7 targets se ejecutó sin crashes (detalle en
  `docs/parity-contract.md` §8), sin cifras publicadas en este documento.
- Sin red y sin telemetría: no abre conexiones ni escribe fuera de la ruta de
  configuración resuelta.
- No hay releases publicadas; los tags `vX.Y.Z` los crea el mantenedor al cerrar
  una fase.

## Validación local

El `Makefile` define los targets oficiales; el CI ejecuta los mismos:

| Target | Qué hace |
| :--- | :--- |
| `make fmt-check` | Verifica el formato sin modificar archivos |
| `make fmt` | Aplica `rustfmt --all` |
| `make lint` | `clippy --workspace --all-targets -- -D warnings` |
| `make test` | `cargo test --workspace --all-targets` |
| `make build` | `cargo build --workspace` |
| `make doc` | Genera la documentación sin dependencias |
| `make lint-pkg PKG=<pkg>` | Clippy de un paquete concreto |
| `make test-pkg PKG=<pkg> TEST=<nombre>` | Un test de librería de un paquete |
| `make test-run PKG=<pkg> TEST=<nombre>` | Un test exacto (`--exact`) |
| `make clean` | `cargo clean` |

`CARGO` se puede sobrescribir (`make build CARGO=cargo`).

Estado base verificado de la suite: **257 tests unitarios** (134 en
`portview-core` + 123 en `portview-app`); 0.1.10 añadió 1 test de hardening H1 en
`security_tests` (pasa de 9 a 10). El gate final completo se ejecutó una única
vez el 2027-01-01 con 257 tests verdes; el detalle está en
`docs/parity-contract.md` §8.

Fuzzing (manual, fuera de CI; requiere el toolchain nightly y `cargo-fuzz`):

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo +nightly fuzz run <target> fuzz/corpus/<target> -- -max_total_time=10
```

El workspace separado `fuzz/` declara `libfuzzer-sys 0.4.13` y 7 targets con 43
seeds iniciales en `fuzz/corpus/`:

| Target | Parser / módulo |
| :--- | :--- |
| `parse_net_file` | tablas `/proc/net/{tcp,tcp6,udp,udp6}` |
| `parse_status` | `/proc/<pid>/status` |
| `parse_cmdline` | `/proc/<pid>/cmdline` |
| `parse_start_time` | campo 22 de `/proc/<pid>/stat` |
| `parse_boot_time` | `btime` de `/proc/stat` |
| `decode_config_file` | JSON estricto de configuración |
| `sanitize` | `textsafe::sanitize` |

El smoke manual acotado de los 7 targets se ejecutó sin crashes (registro en
`docs/parity-contract.md` §8; no se publican cifras aquí). Los seeds de esos
parsers ya corren como tests normales dentro de `make test`; el workspace `fuzz/`
no forma parte del workspace raíz, de la app ni del CI.

## Ramas, CI y flujo

- `main` es la rama estable y está protegida en GitHub; `develop` es la rama de
  integración y la base de desarrollo.
- El workflow `.github/workflows/ci.yml` corre en cada push y pull request a
  `main` y `develop`; su job `test` ejecuta `make fmt-check`, `make lint`,
  `cargo check --workspace --all-targets --locked`, `make test`, `make build`,
  `cargo build --workspace --release --locked`, smoke CLI con
  `XDG_CONFIG_HOME` temporal, `cargo check` del stub para
  `x86_64-pc-windows-gnu` y `make doc` con `RUSTDOCFLAGS="-D warnings"`, y es
  el check requerido para mergear.
- Convención de ramas: `feat/...`, `fix/...`, `chore/...`, `release/vX.Y.Z`,
  `hotfix/...`. Las fases se integran en `develop` con PR `--no-ff`; al cerrar
  una fase se crea el tag correspondiente. `main` solo recibe PR desde
  `release/*` o `hotfix/*`.
- Commits con [Conventional Commits](https://www.conventionalcommits.org/):
  `feat:`, `fix:`, `docs:`, `chore:`, `test:`, `ci:`.

## Licencia

MIT. Ver [`LICENSE`](LICENSE). Copyright (c) 2026 Miguel Perdomo.
