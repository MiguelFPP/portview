# Contrato de paridad — `portview`

Fecha: 2026-12-31 · Versión inicial (subfase 0.1.0) · Rama: `feature/port-rust-iced`

`portview` es el port en Rust + Iced 0.14 de `tui-port` v0.2.0. El estado final
es un binario independiente `portview` sin FFI ni bindings permanentes; las
únicas reglas de paridad son las de este contrato. `tui-port` es la referencia
funcional y no se modifica desde este repositorio.

Regla de triage: si la implementación Rust y `tui-port` difieren, (1) gana el
comportamiento de `tui-port` y se corrige el port; (2) si el comportamiento de
`tui-port` era un bug, el contrato se cambia con fecha y decisión del dueño; (3)
si la diferencia está fuera de alcance, se documenta como normalización en
§3. El agente que ejecuta el port no elige (2) ni (3) en silencio.

## 1. Baseline de `tui-port` v0.2.0

Identidad verificada en `/home/oda/Chamba/personal/proyectos/tui-port`:

| Dato | Valor |
| :--- | :--- |
| Commit / tag | `497d67d` (`Merge pull request #3 from MiguelFPP/release/v0.2.0`), tag `v0.2.0` |
| Módulo Go | `github.com/MiguelFPP/tui-port`, Go `1.27.4` (`go.mod`) |
| UI | Bubble Tea `v2.1.2`, Lip Gloss `v2.1.1`, Bubbles `v2.2.1` |
| Líneas Go | 47 archivos `.go`; 12 368 líneas en `internal/` + `cmd/` (fuentes y tests) |
| Portview | rama `feature/port-rust-iced` sobre base `a13ac50`; 0.1.0 commiteado (`c5e0246`), 0.1.1 implementado en el árbol de trabajo; workspace, edición 2024 |

### 1.1 Evidencia del grafo `codebase-memory`

Proyecto `tui-port`, root `/home/oda/Chamba/personal/proyectos/tui-port`:

| Dato | Valor |
| :--- | :--- |
| Generación | `2026-12-02T15:48:50Z` |
| Store | `u48d428fad1d944f1g1` |
| Tamaño | 1 254 nodos / 5 858 aristas (`status: ready`) |
| Metadatos | `index_mode: full`, `recording_status: complete`, `coverage_version: 3`, `generation_matches: true` |
| Cobertura registrada | `ignored_files_stored: 1` / `ignored_files_total: 1`, `hash_records_complete: true`, `unresolved_calls_complete: false` |
| Sin incidencias | `parse_partial: 0`, `parse_unusable: 0`, `unresolved_calls: 0`, `skipped: 0` |

`check_index_coverage` (`diagnostics: full`, `format: json`) sobre las 12 rutas
clave (todas con `status: no_recorded_issue`, `freshness: metadata_match`,
`content_verified: true`,
`recommended_action: use_graph_with_best_effort_caveat`, `coverage: []`):

| Ruta | Resultado |
| :--- | :--- |
| `internal/domain/socket.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/domain/socket_test.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/domain/process.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/domain/snapshot.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/domain/snapshot_test.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/domain/errors.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/domain/limits.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/domain/doc.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/tui/textsafe/textsafe.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/tui/textsafe/textsafe_test.go` | `no_recorded_issue`, `metadata_match: true` |
| `internal/ports/monitor.go` | `no_recorded_issue`, `metadata_match: true` |
| `cmd/tui-port/main.go` | `no_recorded_issue`, `metadata_match: true` |

Caveats del grafo:

- La señal es `best_effort`: «No recorded issue does not prove graph or source
  completeness; read flagged source and qualify claims when metadata is changed
  or unavailable».
- `index_status` reporta `not_indexed` truncado con 3 directorios y 1 archivo
  (`dirs_count: 3`, `files_count: 1`, `truncated: true`; omitidos 3 y 1).
- `doc_links.unresolved.status: error` (el índice es anterior a los enlaces de
  comentarios de documentación y pide re-indexar), `cross_repo.status:
  never_run` y `watch.watched: false` (`reason: not_session_project`).
- Por eso toda afirmación de comportamiento en este contrato se respalda con
  lectura directa de las fuentes y tests de `tui-port` v0.2.0, no solo con el
  grafo.

### 1.2 Limitaciones verificadas del baseline

| Limitación | Evidencia en `tui-port` |
| :--- | :--- |
| `Snapshot.Truncated` se propaga desde el adaptador, pero ninguna vista lo muestra | `internal/domain/snapshot.go:11`; `internal/adapters/procfs/service_linux.go:71,80-82,102,184-207`; `README.md:599-601` («hoy ninguna vista lo muestra»); no hay referencias a `Truncated` en `internal/tui/**/view.go` ni en modelos de UI |
| UDP con código `07` (datagrama ligado) se muestra como `listen` | `internal/adapters/procfs/sockets.go:17-22,139-148`; `internal/domain/socket.go:36,135-138`; `README.md:591-593`; test `internal/adapters/procfs/sockets_test.go:112-145` |
| Sin privilegios solo se atribuyen los procesos propios (las tablas `/proc/net/*` son legibles, `/proc/<pid>/fd` no) | `README.md:67-89`; `.agents/procfs.md` (permisos); fixture con socket sin dueño en `internal/adapters/procfs/service_linux_test.go:167-170` y `275-303` |
| El stub no Linux devuelve `ErrUnsupported` en cada lectura | `internal/adapters/procfs/service_other.go:14-38`; `internal/adapters/procfs/doc.go:8`; `README.md:602`; no existe `service_other_test.go` |
| El adaptador no Linux no tiene test propio | listado de `*_test.go`: solo `service_linux_test.go` (build tag `//go:build linux`) |
| `tui-port` no expone estado de truncamiento en la UI | `internal/tui/components/porttable/model.go` no tiene campo/estado para `Snapshot.Truncated`; `Snapshot` se reduce a sockets/procesos en `applySnapshot` (`update.go:78-104`) |

## 2. Unidad de paridad, reglas y fixtures

### 2.1 Definición y medición

- **Unidad de paridad:** el resultado observable de cada tipo/función portada
  sobre las mismas entradas: cadenas de dominio, `ID`, scopes, conteos,
  saneamiento, parseo de `/proc`, errores (clase/variante), filtrado y orden de
  la tabla, catálogo/validación de keymap y el contrato de CLI/config (stdout,
  stderr, exit code y archivos escritos con contenido y permisos). En la GUI la
  paridad es de datos, estados, textos, orden, acciones y guardas; no de píxeles.
- **Corpus:** los tests Go de `tui-port` (listados en §5), portados con las
  mismas tablas de casos, fixtures y aserciones, más invocaciones de CLI y
  archivos de configuración representativos. Los fixtures de `procfs` se
  construyen en directorios temporales, nunca sobre `/proc` del host.
- **Medición:** se ejecutan los tests Go de referencia y los tests Rust sobre el
  mismo corpus; el reporte de cada fase indica cuántos tests/casos se portaron
  y cuántas diferencias hay. La paridad no se declara sin ese denominador.
- **Estado real hoy:** workspace Cargo con `crates/portview-core` y
  `crates/portview-app`; `portview-core` implementa `domain` (`socket`,
  `process`, `snapshot`, `errors`, `limits`), `textsafe`, `ports`
  (`MonitorService`, `CancelToken`, `MonitorError` ampliado con
  `Unsupported { platform }`, `Signal { pid, errno, detail }` y `domain()`) y
  `adapters::procfs` con `sockets` (0.1.2), `processes` (0.1.3),
  `service_linux` (0.1.4: `Service` implementa `MonitorService` con `snapshot` y
  `kill`) y `stub` (`UnsupportedService`, `mod stub` siempre compilado; en no
  Linux se re-exporta como `Service` y `new`), `config` (0.1.5:
  `config/mod.rs` y `config/file.rs`, con `serde 1.0.230` (feature `derive`),
  `serde_json 1.0.158` y `directories 6.0.0`; `ConfigPath`/`SavePath` son
  `Option<PathBuf>`, `split_width: i64`, `USAGE` usa `usage: portview` y las
  variables `PORTVIEW_CONFIG`/`PORTVIEW_THEME`, la lectura usa
  `symlink_metadata` y rechaza symlinks, y la escritura es atómica) y `keymap`
  (0.1.6: `keymap/mod.rs` y `keymap/parse.rs`, sin dependencias nuevas —
  `is_printable` reutiliza `unicode-general-category` 1.1.0 —, con `Scope` y
  `Action` como enums de IDs Go exactos, `Registry` inmutable con `apply`,
  `match_key`, `keys`, `label`, `bindings`, `configurable`, `all`,
  `new_registry` y `KeymapError`). `nix 0.32.0` se declara solo para Linux con
  features `fs`, `user`, `signal` y `process` (`fs` solo para `mkfifo` del test
  de FIFO). `portview-app` implementa `theme.rs` y `view.rs` (0.1.7) y, en
  0.1.8, `app.rs` (`App`, `Deps`, `Tab`, `Focus`, `Message`, `Effect`,
  `update` puro, `update_iced`/tasks, `init`/`subscription`), `app/keymap.rs`
  (adaptador `keyboard::Event` → clave canónica), `app/tasks.rs` (tareas
  bloqueantes con watchdog), `components/porttable/{mod,model,update,view}.rs`
  (33 tests) y `components/inspector/{mod,model,view}.rs` (14 tests); `view.rs`
  añade la shell dinámica con overlays, toast y foco, y `main.rs` sigue siendo
  el stub del binario `portview`. Dependencias de `portview-app`:
  `iced = { version = "0.14.0", features = ["tokio"] }`,
  `iced_test = "0.14.0"` como dev-dependency y `portview-core = { path =
  "../portview-core" }`; 0.1.8 no añade dependencias ni toca
  `Cargo.toml`/`Cargo.lock`. Existen 221 tests unitarios Rust: 16 `domain::`, 4
  `textsafe::`, 7 `ports::`, 8 `procfs::sockets`, 3 `procfs::read_capped`, 18
  `procfs::processes`, 15 `procfs::service`, 4 `procfs::stub`, 47 `config::`,
  11 `keymap::`, 6 `theme::`, 7 `view::`, 33 `porttable`, 14 `inspector` y 28
  `app::` (21 portados + 1 adaptador keymap + 6 headless con `iced_test`), con
  ruta inyectada en tests de config en lugar de `set_var`. La confirmación
  modal de señales y el composition root/CLI (`main.rs`) siguen planificados
  para 0.1.9; el fuzz formal de `textsafe` para 0.1.10.

### 2.2 Dominio (0.1.1) — regla ↔ Rust ↔ test

Todos los tests Rust previstos viven en `crates/portview-core` y no tocan
sistema operativo ni Iced.

| Regla / comportamiento | Go (`tui-port` v0.2.0) | Rust previsto (`0.1.1`) | Test Go | Test Rust previsto |
| :--- | :--- | :--- | :--- | :--- |
| `Protocol`: `TCP`, `TCP6`, `UDP`, `UDP6` en ese orden; `String` devuelve `tcp`, `tcp6`, `udp`, `udp6`; `IsUDP` solo UDP/UDP6 | `internal/domain/socket.go:8-34` | `domain::socket::Protocol` + `Display` + `is_udp` | `internal/domain/socket_test.go:5-30` (`TestProtocolString`, `TestProtocolIsUDP`) | `domain::socket::tests::{protocol_string, protocol_is_udp}` |
| `SocketState`: 13 variantes (`Unknown`=0 … `NewSynRecv`=12); `String` exacto: `unknown`, `established`, `syn_sent`, `syn_recv`, `fin_wait1`, `fin_wait2`, `time_wait`, `close`, `close_wait`, `last_ack`, `listen`, `closing`, `new_syn_recv` | `internal/domain/socket.go:36-84` | `domain::socket::SocketState` + `Display` (mismos discriminantes) | `internal/domain/socket_test.go:32-55` (`TestSocketStateString`) | `domain::socket::tests::socket_state_string` |
| `Endpoint`: comodín si `Addr` es `""`, `"0.0.0.0"` o `"::"`; `String` usa `*` para comodín, corchetes si contiene `:` y `:puerto` decimal | `internal/domain/socket.go:86-113` | `domain::socket::Endpoint` + `is_wildcard` + `Display` | `internal/domain/socket_test.go:57-90` (`TestEndpointString`, `TestEndpointIsWildcard`) | `domain::socket::tests::{endpoint_string, endpoint_is_wildcard}` |
| `Socket`: campos `Protocol`, `Local`, `Remote`, `State`, `UID: u32`, `Inode: u64`, `PID` (0 = sin dueño); `ID` = `proto:inode` si `Inode != 0`, si no `proto:local:remote:state`; `IsListening` = `State == Listen`; `HasPeer` = `Remote.Port != 0 && !wildcard`; `Attributed` = `PID > 0` | `internal/domain/socket.go:115-148` | `domain::socket::Socket` con `id`, `is_listening`, `has_peer`, `attributed` | `internal/domain/socket_test.go:92-110,112-138,140-149` (`TestSocketIDPrefersInode`, `TestSocketInScope`, `TestSocketAttributed`); `IsListening`/`HasPeer` sin test directo, cubiertos por `InScope`/`Counts` | `domain::socket::tests::{socket_id_prefers_inode, socket_in_scope, socket_attributed}` |
| `Scope`: `All`=0, `Listen`=1, `Connected`=2; `String` `all`/`listen`/`connected`; `InScope`: listen → `IsListening`, connected → `!IsListening && HasPeer`, all → `true` | `internal/domain/socket.go:150-180` | `domain::socket::Scope` + `Display` + `Socket::in_scope` | `internal/domain/socket_test.go:112-138` (`TestSocketInScope`); `Scope.String` sin test directo | `domain::socket::tests::socket_in_scope` |
| `Process`: `PID`, `PPID`, `Name`, `Cmdline`, `User`, `RSS: u64`, `Threads`, `StartedAt`, `StartTicks: u64`; `ProcessRef { PID, StartTicks }`; `Ref()` = `{PID, StartTicks}`; `Label` = `Name` o `pid <PID>` | `internal/domain/process.go:8-44` | `domain::process::{Process, ProcessRef}`; `Process::process_ref(&self) -> ProcessRef`, `Process::label(&self) -> String`; `started_at: Option<SystemTime>` (§3), `start_ticks: u64` | `internal/domain/snapshot_test.go:64-84` (`TestProcessLabel`, `TestSignalString`); `ProcessRef` se ejercita en `procfs` y `porttable` | `domain::process::tests::{process_label, signal_string, process_ref}`; `ProcessRef` en tests de `procfs`/`porttable` (fases futuras) |
| `Signal`: `SignalKill`=0, `SignalTerm`=1; `String` `KILL`/`TERM` | `internal/domain/process.go:46-60` | `domain::process::Signal` + `Display` | `internal/domain/snapshot_test.go:75-84` (`TestSignalString`) | `domain::process::tests::signal_string` |
| `Snapshot`: `TakenAt`, `Sockets`, `Processes`, `Truncated`; `Process(pid)` devuelve el primero con ese PID; `SocketsOf(pid)` en orden del snapshot y vacío para `pid <= 0`; `Counts` = puertos (`len(sockets)`), procesos (`len(processes)`), `Listening` (`IsListening`, con prioridad sobre `HasPeer`), `Connected` (`HasPeer` si no es listening), `RSS` (suma de todos los procesos); no depende del scope | `internal/domain/snapshot.go:5-71` | `domain::snapshot::{Snapshot, Counts}`; `Snapshot::process(&self, pid) -> Option<&Process>`, `Snapshot::sockets_of(&self, pid) -> Vec<&Socket>`, `Snapshot::counts(&self) -> Counts` | `internal/domain/snapshot_test.go:5-62` (`TestSnapshotProcess`, `TestSnapshotSocketsOf`, `TestSnapshotCounts`) | `domain::snapshot::tests::{snapshot_process, snapshot_sockets_of, snapshot_counts}` |
| Errores sentinela: `ErrInvalidArgument`, `ErrNotFound`, `ErrPermissionDenied`, `ErrUnavailable`, `ErrUnsupported`, `ErrProcessProtected`, `ErrProcessChanged`, `ErrTooLarge`; los adaptadores los envuelven con `%w`; la cancelación usa el error del contexto | `internal/domain/errors.go:5-15` | `domain::Error` (en `domain/errors.rs`, re-exportado por `domain`), `thiserror`, con las 8 variantes y sus mensajes exactos en español: `argumento inválido` (`ErrInvalidArgument`), `no encontrado` (`ErrNotFound`), `permiso denegado` (`ErrPermissionDenied`), `monitor no disponible` (`ErrUnavailable`), `sistema no soportado` (`ErrUnsupported`), `proceso protegido` (`ErrProcessProtected`), `el proceso cambió` (`ErrProcessChanged`), `demasiados elementos` (`ErrTooLarge`) | sin `errors_test.go`; cubierto en `config_test.go`, `service_linux_test.go` y tests de `porttable` | `domain::errors::tests::display_messages` (8 mensajes `Display`); clasificación vía los tests portados de `config`/`procfs`/`porttable` |
| Límites: `MAX_SOCKETS`=8192, `MAX_PROCESSES`=8192, `MAX_FD_LINKS_PER_PROCESS`=4096, `MAX_CMDLINE_BYTES`=4096, `MAX_PROCESS_NAME_BYTES`=256, `MAX_USER_LOOKUPS`=512 | `internal/domain/limits.go:3-12` | `domain::limits` con las 6 constantes del plan: `MAX_SOCKETS`, `MAX_PROCESSES`, `MAX_FD_LINKS_PER_PROCESS`, `MAX_CMDLINE_BYTES`, `MAX_PROCESS_NAME_BYTES`, `MAX_USER_LOOKUPS` | `service_linux_test.go:317-342` (tope de sockets), `processes_test.go:252-288` (tope de usuarios), `processes_test.go:345-369` (`readCapped`), `config_test.go:479-507` (1 MiB) | `domain::limits::tests::limits_match_contract` (las 6 constantes); topes cubiertos por los tests portados de `procfs` y `config` |

### 2.3 Saneamiento (`textsafe`, 0.1.1) — regla ↔ Rust ↔ test

| Regla / comportamiento | Go (`tui-port` v0.2.0) | Rust previsto (`0.1.1`) | Test Go | Test Rust previsto |
| :--- | :--- | :--- | :--- | :--- |
| `Sanitize("")` = `""`; `\t` → 4 espacios; controles (`unicode.IsControl`, categoría Cc), formato (`unicode.Cf`) y `U+2028`/`U+2029` → un espacio; el resto se conserva; idempotente | `internal/tui/textsafe/textsafe.go:14-37` (11 casos en la tabla de test: plain, spanish, csi, osc52, c1-csi, bel, newline, tab, bidi, line-separator, zero-width) | `textsafe::sanitize(&str) -> String` usando `unicode-general-category` (`Control`, `Format`) + `U+2028`/`U+2029` | `internal/tui/textsafe/textsafe_test.go:9-43` (`TestSanitizeNeutralizesTerminalSequences`) | `textsafe::tests::{neutralizes_terminal_sequences, empty_is_empty}` (misma tabla + cadena vacía + idempotencia) |
| La salida no contiene Cc/Cf ni `U+2028`/`U+2029` y preserva el texto imprimible (`fin`) | `internal/tui/textsafe/textsafe.go:17-37` | `textsafe::sanitize` | `internal/tui/textsafe/textsafe_test.go:45-59` (`TestSanitizeLeavesNoControlOrFormatRunes`) | `textsafe::tests::leaves_no_control_or_format_runes` |
| Seeds de fuzz: `"nginx"`, `"\x1b]52;c;SGVsbG8=\x07"`, `"a\tb"`, `"a\nb"`, `"\u202eabc"`, `"\x9b2J"`; propiedades: sin Cc/Cf/U+2028/U+2029 e idempotencia; el corte de `1<<12` bytes es del fuzz, no de `Sanitize` | `internal/tui/textsafe/textsafe_test.go:61-88` (`FuzzSanitize`) | `textsafe::tests::fuzz_seeds_are_sanitized_and_idempotent`; target formal de fuzz en 0.1.10 | `FuzzSanitize` | test normal con los 6 seeds en 0.1.1; fuzz target formal en 0.1.10 |
| Se aplica a todo texto no literal antes de renderizar: `Name`, `User`, `Cmdline`, filtro mostrado, ruta/valores de la config, toasts, errores de `main` en `stderr` | `porttable` (`model.go:164-173`, `view.go:170,178`), `inspector` (`view.go:353-357`), `app` (`model.go:626,660`, `layout.go:185,414-444`), `main.go:36` | mismas fronteras en `portview-app`/`portview-core` | `porttable/security_test.go:12-115`; `inspector/security_test.go:10-29`; `app/security_test.go:10-45` | tests portados equivalentes en 0.1.7–0.1.9 + tests de `textsafe` en 0.1.1 |

Nota: la decodificación de los bytes leídos de `/proc` se define en las fases
de `adapters::procfs` (0.1.2–0.1.4); `textsafe::sanitize(&str)` recibe texto ya
decodificado.

### 2.4 Resto de módulos — comportamiento ↔ Rust ↔ evidencia Go

| Módulo / regla | Go (`tui-port` v0.2.0) | Rust destino (fase) | Evidencia Go | Cobertura Rust prevista |
| :--- | :--- | :--- | :--- | :--- |
| Puerto `MonitorService`: `Snapshot(ctx)` y `Kill(ctx, ProcessRef, Signal)`; toda operación externa respeta cancelación; la UI no importa adaptadores | `internal/ports/monitor.go:11-16`; `.agents/architecture.md` | `crates/portview-core/src/ports/mod.rs` (`MonitorService`, `CancelToken`, `MonitorError` con `Domain`, `Cancelled`, `Unsupported { platform }`, `Signal { pid, errno, detail }` y `domain()`) · 0.1.2–0.1.4 | sin `*_test.go` propio; se ejercita con monitor falso en `porttable/model_test.go` y con el adaptador en `service_linux_test.go` | `ports::tests::{cancel_token_starts_active_and_shares_cancellation, monitor_error_cancelled_displays_cancelado, monitor_error_from_domain_is_transparent, cancel_token_is_send_and_sync, monitor_error_unsupported_keeps_platform_and_domain, monitor_error_signal_keeps_errno_and_context, monitor_error_domain_classifies_variants}` (7); contrato ejercitado por `service_linux::tests` y `stub::tests` |
| Tablas `/proc/net/{tcp,tcp6,udp,udp6}`: orden de lectura, cabecera descartada, mínimo 10 columnas, filas malformadas se saltan, endpoint hex little-endian (IPv4 4 bytes; IPv6 cuatro words de 4 bytes), `stateOf` (UDP `01`→`established`, UDP `07`→`listen`; resto por tabla TCP), tope de sockets | `internal/adapters/procfs/sockets.go:14-178`; `service_linux.go:21-36,181-215` | `portview-core::adapters::procfs` · 0.1.2–0.1.4 | `sockets_test.go:22-257` (7 tests + `FuzzParseNetFile`); `service_linux_test.go:109-341` | Tests portados en 0.1.2–0.1.4 + seeds de fuzz como test |
| Dueños: recorre `<root>/<pid>/fd`, `socket:[inode]` con inode > 0, primer PID gana, ignora fd ilegibles y procesos que desaparecen, `pidOf` solo dígitos > 0, tope 8192 procesos y 4096 fds por proceso, marca truncamiento, consulta contexto cada 64 entradas | `internal/adapters/procfs/processes.go:23-142`; `service_linux.go:65-104` | `portview-core::adapters::procfs` · 0.1.2–0.1.4 | `processes_test.go:157-216` (`TestSocketInode`, `TestPIDOf`, `TestOwnerPIDs`); `service_linux_test.go:109-303` | Tests portados en 0.1.2–0.1.4 |
| Metadatos: `status` (`Name` recortado a 256 bytes sin partir rune; `Uid` primero; `VmRSS` KiB→bytes; `PPid`; `Threads`), `cmdline` NUL→espacios (tope 4096), `stat` campo 22 tras el último `)`, `btime` de `/proc/stat`, `StartedAt = btime + ticks/100 s` (sin `btime` queda cero), caché UID→usuario con tope 512 y fallback al UID numérico | `internal/adapters/procfs/processes.go:144-394` | `portview-core::adapters::procfs` · 0.1.2–0.1.4 | `processes_test.go:66-155,218-343`; `service_linux_test.go:109-273` | Tests portados en 0.1.2–0.1.4 |
| Límites del adaptador: `maxNetTableBytes`=4 MiB, `maxStatusBytes`=64 KiB, `maxStatBytes`=8 KiB, `clockTicks`=100, `ctxCheckEvery`=64; `readCapped` lee `límite+1`, devuelve el corte y un flag; `Snapshot.Truncated` se propaga | `internal/adapters/procfs/processes.go:23-38,396-424`; `service_linux.go:24-25,184-207` | `crates/portview-core/src/adapters/procfs/{mod.rs,processes.rs,sockets.rs,service_linux.rs}` · 0.1.2–0.1.3 | `processes_test.go:345-369` (`TestReadCapped`); `service_linux_test.go:317-342` | `procfs::read_capped_tests::{read_capped_truncates_and_flags_cut, read_capped_propagates_open_error, read_capped_zero_limit_skips_open}` (3, 0.1.2); topes y `truncated` en `procfs::service_linux::tests::snapshot_bounds_sockets` y `procfs::processes::tests::user_cache_stops_at_the_limit` (0.1.3); el error de `close` no propagado está en §3 |
| `Kill`: contexto cancelado → error de cancelación; `pid<=0` o señal desconocida → `ErrInvalidArgument`; `pid==1` o `pid==self` → `ErrProcessProtected`; `StartTicks==0` → `ErrProcessChanged`; relee `<pid>/stat` y si no coincide → `ErrProcessChanged`; `ENOENT`→`ErrNotFound`; `EPERM`/`EACCES`→`ErrPermissionDenied`; error de la syscall distinto → `MonitorError::Signal`; sin shell, `kill(1)` ni `os/exec`; emisor inyectable | `internal/adapters/procfs/service_linux.go:106-179,237-247`; `processes.go:211-232` | `crates/portview-core/src/adapters/procfs/service_linux.rs` (`MonitorService::kill`, `start_ticks`, `signal_error`, `KillEmitter`, `default_kill`) · 0.1.4 | `service_linux_test.go:358-482` (`TestKillRejectsInvalidArguments`, `TestKillProtectsCriticalProcesses`, `TestKillRejectsCanceledContext`, `TestKillVerifiesTheProcessIdentity`, `TestSignalErrorTranslates`) | `procfs::service_linux::tests::{kill_rejects_invalid_arguments, kill_protects_critical_processes, kill_rejects_canceled_context, kill_verifies_the_process_identity, signal_error_translates, kill_requires_a_configured_emitter, kill_maps_term_to_sigterm, kill_rejects_malformed_start_time}` (8) |
| Stub no Linux: `New` siempre acierta; `Snapshot`/`Kill` devuelven `ErrUnsupported` con el `GOOS` | `internal/adapters/procfs/service_other.go:14-38` | `crates/portview-core/src/adapters/procfs/stub.rs` (`UnsupportedService`, `new`; en no Linux se re-exporta como `Service`/`new`) · 0.1.4 | sin test propio en Go | `procfs::stub::tests::{new_is_always_ok, snapshot_reports_unsupported_with_platform, kill_reports_unsupported_with_platform, unsupported_service_implements_monitor_service}` (4) |
| Config flags/env/archivo: precedencia `flags > env > archivo > defaults`; `--version`, `--list-themes`, `--list-keys` salen sin leer config; `--init-config` gana sobre `--print-config`; `--print-config` comparte reglas de carga; ruta explícita inexistente es error y la ausente por defecto se ignora; `split_width` negativo es error | `internal/config/config.go:57-157`; `file.go:188-242` | `crates/portview-core/src/config/mod.rs` (implementado 0.1.5) | `config_test.go:52-772` (ruta, precedencia, errores, init, print, precedencia de salidas tempranas) | `config::tests` (30 tests portados; ruta por defecto inyectada con `parse_with_default_path`/`default_config_path_from`) |
| JSON estricto: solo `theme`, `split_width`, `split_collapsed`, `keys`; campos desconocidos, JSON inválido, datos extra, `null` en tecla o >1 MiB → error; `keys` acepta string o lista (lista vacía se conserva y falla en `Apply`); archivo debe ser regular (FIFO/dispositivo rechazados); sin escritura si el archivo existente es inválido | `internal/config/file.go:14-186,207-281` | `crates/portview-core/src/config/file.rs` (implementado 0.1.5) | `file_test.go:25-152`; `security_test.go:69-87` (`FuzzDecodeFile`); `security_linux_test.go:14-45`; `config_test.go:479-534` | `config::file::tests` (5 de archivo + seeds de `FuzzDecodeFile` como test normal) y `config::tests::{parse_config_file_errors, parse_config_keys_preserved}`; la lectura rechaza symlinks con `symlink_metadata` |
| Escritura: `BaseFile` exacto (4 claves, salto final), directorios `0750`, archivo `0600`, temporal en el directorio destino + rename atómico, `--force` para sobrescribir, sin seguir symlink al escribir, `SaveSplit` conserva tema/keys y crea directorio/archivo, sin temporales huérfanos | `internal/config/file.go:18-136` | `crates/portview-core/src/config/file.rs` (implementado 0.1.5) | `config_test.go:772-1031`; `security_test.go:10-67` | `config::file::tests` (5 de archivo/`KeyList` + 1 seeds de `FuzzDecodeFile` + 7 write/split + 2 seguridad Unix + 2 Linux; 17 en `file.rs` y 47 `config::` en total) |
| `--print-config`: JSON indentado con `config_path` (solo si se cargó archivo), `theme` resuelto, `split_width` no negativo, `split_collapsed`, `keys` como objeto (nunca `null`); valida el tema contra el catálogo; `--list-themes` marca `(default)`; `--list-keys` TSV `accion\tscope\tteclas\ttipo` con defaults sin overrides | `cmd/tui-port/main.go:127-216` | `portview-app` (`cli.rs`, `main.rs`) · 0.1.9 | `cmd/tui-port/main_test.go:23-144` | tests CLI portados |
| Keymap: 4 scopes (`root`, `ports`, `inspector`, `filter`), catálogo de acciones y teclas por defecto; `quit` `q`+`ctrl+c` fija; `filter_apply`/`filter_cancel` no configurables; reservadas `ctrl+c`, `esc`, `enter`; parser canónico (`escape`→`esc`, `return`→`enter`, `pageup`→`pgup`, `pagedown`→`pgdown`, `space`, `ctrl+`/`alt+` + runa imprimible, `shift+tab`, `shift+left`/`shift+right`, runa única conserva caja); `Apply` valida en orden alfabético, rechaza acción desconocida/no configurable/lista vacía/tecla inválida/reservada, deduplica, no muta el registry; conflicto dentro del mismo scope es error; `Label` une con `" / "` | `internal/tui/keymap/keymap.go:15-394`; `parse.go:10-164` | `crates/portview-core/src/keymap/{mod.rs,parse.rs}` (implementado 0.1.6) y `crates/portview-app/src/app/keymap.rs` (`KeyInput`, `key_input`) · 0.1.8 | `keymap_test.go:8-166` (8 tests) | `keymap::tests::{canonical_key, parse_key, default_registry_covers_every_scope, registry_match, registry_apply, registry_apply_rejects, registry_apply_deduplicates, registry_keys_uses_fixed_keys, registry_apply_rejects_conflicts, registry_apply_validates_actions_in_alphabetical_order, default_registry_has_every_catalog_action}` (11) y `app::keymap::tests::iced_events_map_to_canonical_keys` (1, 0.1.8: named, `ctrl+`/`alt+`, `shift+tab`/flechas, runa con caja, `text`, `ctrl+c` reservado y match contra el registry) |
| Temas: catálogo de 4 (`tokyonight-night` default, `catppuccin-mocha`, `dracula`, `gruvbox-dark`) en orden, colores exactos de canvas/header/selection/divider/modal/foreground/muted/accent/green/red; `ThemeByName` recorta espacios y falla desconocido; `Apply` reconstruye tokens y `CurrentTheme` lo refleja | `internal/tui/styles/styles.go:10-283` | `crates/portview-app/src/theme.rs` (implementado 0.1.7) | `styles_test.go:9-117` (4 tests) | `theme::tests::{catalog, theme_by_name_rejects_unknown, apply_builds_tokens, apply_builds_the_redesign_tokens, contrast_meets_wcag_aa, unknown_theme_lists_valid_names}` (6): colores exactos de los 24 pares del rediseño, `Tokens::apply` puro, `readable` AA y error con nombres válidos |
| App raíz: pestañas `Listen`/`Conectadas`/`Todas` (default Listen; cambiar pestaña da foco a la tabla), foco tabla/detalle (`tab`/`shift+tab`), detalle minimizado (`f2`, botón), split `40`/`24`/62 % con pasos de 2 y persistencia `split_width`/`split_collapsed`; overlays `?` (ayuda) y `,` (config read-only) que bloquean ratón y solo responden a salir, su tecla y `esc`; `ctrl+c` sale siempre; toast 3 s con `aviso: `; estados vacíos y errores con textos accionables | `internal/tui/app/model.go:23-699`; `layout.go:16-599`; `keymap.go:8-33` | `crates/portview-app/src/{app.rs,app/keymap.rs,app/tasks.rs,view.rs}` · 0.1.7–0.1.9 | `app/model_test.go:173-642` (19 tests); `app/security_test.go:10-45` | 0.1.7: geometría pura y shell estática en `view::tests::{shell_shows_title_version_tabs_and_headers, empty_states_show_expected_texts, detail_has_sections_and_placeholder, layout_computes_panel_geometry_and_split_clamp, collapsed_detail_keeps_hidden_geometry, hit_testing_maps_tabs_collapse_splitter_and_panels, headless_shell_finds_title_and_headers}` (7); 0.1.8: `app::tests::*` 27 (21 portados de estado/eventos/overlays y seguridad + 6 headless con `Simulator`) más `app::keymap::tests::iced_events_map_to_canonical_keys` (1) = 28 con filtro `app::`; 0.1.9: modal de confirmación |
| Porttable: polling 1 s con una sola lectura en vuelo, `seq` descarta respuestas tardías y un fallo conserva el último snapshot bueno; timeouts 3 s snapshot / 5 s kill; orden `puerto`→`rss`→`proceso`→`pid` con desempate por puerto local, protocolo e inode; filtro case-insensitive de 64 caracteres sobre proto, local, remoto, estado, UID y usuario (y PID/nombre si el socket está atribuido); selección por `Socket.ID()` conservada entre refrescos; pestaña no relee `/proc`; fila sin dueño `?`/`-`; guardas antes de señalar (`attributed`, `pid<=1`/propio, `StartTicks != 0`); `writing` bloquea segunda señal; clic nunca señala; rueda 3 filas; avisos y errores saneados | `internal/tui/components/porttable/model.go:27-870`; `update.go:18-393`; `view.go:16-295` | `crates/portview-app/src/components/porttable/{mod.rs,model.rs,update.rs,view.rs}` (implementado 0.1.8; shell estática en `view.rs` 0.1.7) | `porttable/model_test.go:285-870` (16 tests); `update_test.go:38-475` (13 tests); `security_test.go:12-115` (4 tests) | `components::porttable::model::tests::*` (16) + `components::porttable::update::tests::*` (13 actualización + 4 seguridad) = 33 con filtro `porttable` (monitor falso `FakeMonitor` en `porttable::test_support`, tareas con ocupación de hilo y watchdog); 0.1.9: tests nuevos del modal de confirmación (cancelar/confirmar) |
| Inspector: read-only y solo scroll; secciones socket, proceso y puertos del proceso (orden local port + protocolo; seleccionado marcado); sin dueño explica y sugiere root; `SetSelection` no reconstruye si la clave no cambia y solo reinicia scroll al cambiar de socket; cmdline saneada, ajustada a 6 líneas con `…`; `startedLabel` `-` si `StartedAt` cero; uptime con skew negativo acotado a 0; bytes en KiB/MiB/GiB | `internal/tui/components/inspector/model.go:19-224`; `view.go:16-557` | `crates/portview-app/src/components/inspector/{mod.rs,model.rs,view.rs}` (implementado 0.1.8; shell estática en `view.rs` 0.1.7) | `inspector/model_test.go:139-492` (13 tests); `inspector/security_test.go:10-29` | `components::inspector::tests::{view_attributed, view_layout, view_unattributed, view_empty, set_selection_keeps_and_resets_scroll, update_scrolls_the_viewport, mouse_wheel_scrolls, window_size_is_ignored, new_falls_back_to_defaults, custom_binding_scrolls, cmdline_wrapping, human_bytes, uptime_label, view_neutralizes_process_metadata}` (14); la shell estática de 0.1.7 cubre `view::tests::detail_has_sections_and_placeholder` |

## 3. Diferencias aceptables

Lista cerrada; cualquier otra diferencia observable entra en §4 o requiere una
decisión datada del dueño del contrato.

| Diferencia | Alcance |
| :--- | :--- |
| Render Iced frente a TUI (terminal) | La GUI usa widgets de Iced 0.14 en lugar de celdas/ANSI; no hay paridad de píxeles, colores de terminal ni disposición exacta. Se preservan datos, estados, textos, orden, filtros, acciones, atajos, guardas y la paleta semántica de cada tema. |
| Formato de `--help` | El texto, orden de líneas y ayuda pueden cambiar por los de `portview`; se preservan los flags aceptados y que `--help`/`-h` salga con código 0 sin leer la configuración. |
| Nombres y rutas | Binario `portview`; variables `PORTVIEW_CONFIG` y `PORTVIEW_THEME`; ruta por defecto `$XDG_CONFIG_HOME/portview/config.json`; prefijo de versión/UI `portview`. El esquema del JSON (`theme`, `split_width`, `split_collapsed`, `keys`) y la precedencia de carga no cambian. |
| Tiempos | `time.Time` → `SystemTime` en `Snapshot::taken_at: SystemTime` (la aserción Go sobre `TakenAt` «no cero» se adapta a que la marca sea posterior al inicio de la lectura); `time.Time` cero → `None` en `Process::started_at: Option<SystemTime>`: sin `btime` o sin `<pid>/stat`, `started_at = None` y la UI muestra `-`; `start_ticks` se conserva si `<pid>/stat` es legible. |
| Error de `close` en `read_capped` (2026-12-31) | `tui-port` `readCapped` propaga el error de `file.Close()`; en Rust `File` se cierra al soltar el descriptor y ese error se descarta. Los errores de `open` y `read` sí se propagan con la misma clasificación. |
| Confirmación modal de señales | `portview` exige confirmación explícita en un modal antes de enviar `SIGKILL`/`SIGTERM` (requisito de seguridad de la GUI); `tui-port` envía con `x`/`t` en un paso. Es la única divergencia de UX aceptada en señales: cancelar no produce comando, y las guardas de §4 siguen aplicándose antes y después de confirmar. |
| `MonitorError` con contexto (2026-12-31) | `Unsupported { platform }` usa `std::env::consts::OS` (`macos`/`windows`/`linux`) frente al `GOOS` de Go (`darwin`/`windows`/`linux`); `Signal { pid, errno, detail }` conserva `pid`, el errno numérico y el detalle de `Display` de `nix` (`EINVAL: Invalid argument`) frente al texto de Go; `domain()` conserva la clasificación de dominio para la UI (`Domain(e) → Some(e)`, `Unsupported → Some(Error::Unsupported)`, `Cancelled`/`Signal → None`). |
| Señal inválida no representable (2026-12-31) | El enum Rust `Signal` solo tiene `Kill`/`Term`; Go acepta `domain.Signal` con `Signal(9)` y devuelve `ErrInvalidArgument` en runtime, Rust lo impide por tipos (match exhaustivo, sin `unsafe` ni `transmute`). |
| `nix` 0.32.0 solo Linux (2026-12-31) | Dependencia `cfg(target_os = "linux")` con features `fs`, `user`, `signal` y `process` (`signal` implica `process`; `fs` solo para `mkfifo` del test de FIFO de `config`); sin `unsafe` propio; el resto de plataformas compila contra `UnsupportedService`. |
| Lectura de config sin symlinks (2026-12-31) | `load_file` usa `symlink_metadata`: cualquier entrada que no sea un archivo regular (symlink, FIFO o dispositivo) es `ConfigError::File`; `tui-port` usa `os.Stat` al leer y seguiría un symlink a un archivo regular. La escritura atómica ya reemplaza el symlink sin seguirlo en ambos. |
| Tests de config con ruta inyectada (2026-12-31) | Los tests de `config` usan `parse_with_default_path`, `default_config_path_from` y `getenv` inyectado; no mutan `std::env` (`set_var` exige `unsafe` en edición 2024), no leen `$HOME` ni el archivo XDG real. `tui-port` aísla `XDG_CONFIG_HOME` con `TestMain` y `t.Setenv`. |
| Tipos, `USAGE` y entorno de config (2026-12-31) | `ConfigPath`/`SavePath` son `Option<PathBuf>` en lugar de `string` vacío; `split_width: i64` en lugar de `int`; las sentinelas Go son `ConfigError::{Help, Argument, File, Format, Exists}` con mensajes en español; `USAGE` dice `usage: portview` con `$XDG_CONFIG_HOME/portview/config.json` y el entorno es `PORTVIEW_CONFIG`/`PORTVIEW_THEME`. |
| Dependencias de config (2026-12-31) | `serde 1.0.230` (feature `derive`), `serde_json 1.0.158` y `directories 6.0.0`; `nix 0.32.0` en Linux añade la feature `fs` para `mkfifo` del test `load_file_rejects_fifo`. |
| `Scope`/`Action` como enums (2026-12-31) | `Scope` (4 variantes) y `Action` (31 variantes) son enums con los mismos IDs y texto que Go (`root`/`ports`/`inspector`/`filter`; los 31 IDs de `keymap.go`) vía `as_str`/`Display`; `Action::from_name` resuelve el ID de un override y una acción desconocida es **inrepresentable** en runtime: en Go `Keys(Action("unknown"))` devuelve vacío y `Apply` falla en runtime, aquí no existe tal valor y `apply` sigue rechazando IDs desconocidos con `UnknownAction`. `Binding` porta `action`, `scope`, `keys: Vec<String>`, `fixed_keys: Vec<String>`, `desc: &'static str` y `configurable: bool`. |
| `Match` → `match_key` y getters por copia (2026-12-31) | `Registry::Match(scope, key) (Action, bool)` es `match_key(&self, scope, key) -> Option<Action>`; `keys`/`label`/`bindings`/`configurable`/`all` devuelven `Vec`/`String` frescos (nunca slices internos); `Default` construye desde el catálogo y `new_registry` es el constructor validante (duplicados y conflictos por scope). |
| `KeymapError` frente a strings de Go (2026-12-31) | Los `fmt.Errorf` de Go son `KeymapError::{EmptyKey, InvalidKey, UnknownAction, NotConfigurable, EmptyKeys, ReservedKey, DuplicateAction, Conflict}` con `Display` en español equivalente (`keymap: …`, con comillas como `%q`); `InvalidKey` guarda la tecla citada en `parse_key` y en `apply` añade el contexto `(acción <id>)` porque la variante no tiene campos separados; los tests comparan variantes y campos, no strings. |
| `is_printable` con `unicode-general-category` (2026-12-31) | `unicode.IsPrint` de Go se reproduce con `unicode-general-category` 1.1.0 (ya fijada en 0.1.1): categorías L/M/N/P/S más el espacio ASCII `' '`; sin controles, formato ni separadores. |
| Tokens exactos, `readable` y sin estado global (2026-12-31) | Go guarda los estilos en variables globales que `Apply` muta y `CurrentTheme` refleja; en Rust `Tokens::apply(theme) -> Tokens` es puro y `Tokens::default()` equivale a `apply(default_theme())`, sin estado global mutable. Los 45 tokens conservan los colores exactos de `styles.go` (los 24 pares del rediseño se verifican en `apply_builds_the_redesign_tokens`); para texto informativo la UI usa `readable(color, background)` (en `Tokens`/`Theme`), que mezcla hacia el `foreground` hasta ≥4.5:1 WCAG AA sobre el fondo real, porque varios pares crudos de Go no llegan a AA (p. ej. `muted` sobre `header` en Tokyo Night). Los pares no textuales usados (foco, marcador `▏`, borde del toast) cumplen ≥3:1. `unknown_theme_error` conserva el formato `tema desconocido "…"; disponibles: …`. |
| `view` raíz, textos `portview` y layout en celdas + Iced (2026-12-31) | `crates/portview-app/src/view.rs` cumple en 0.1.7 el papel de `app`/`layout.go` de Go: geometría pura en celdas lógicas (`canvas` 40×10, bandas 2+1, split 62 % con `min_table=40`/`min_inspector=24`/paso 2 y clamp, divisor de 1 celda, `collapse_bounds`/`collapse_label` `[>]`/`[<]`, `mark_tabs` con `│`, geometría del detalle oculto conservada, hit-testing y `fit_box`/`pad_line`/`clip_cells` sin ANSI) y shell estática con widgets nativos de Iced y `Tokens`. El título es `portview — monitor de puertos`, el módulo `portview`, las pestañas `1 Listen`/`2 Conectadas`/`3 Todas` y los textos están en español; la versión se sanea con `textsafe::sanitize`. No hay ventana real ni composition root ni datos/I/O del host en 0.1.7. Los tests usan `iced_test` headless con `find` de texto exacto y **sin snapshots de color** (`matches_hash`/`matches_image` no se usan); `ICED_TEST_BACKEND` no es necesario (el renderer headless cae a `tiny-skia` si wgpu no tiene adaptador). Overlays de ayuda/config centrados con `stack`/`opaque`/`mouse_area` y toast abajo a la derecha, sin cambiar la geometría base. |
| Dependencia interna `portview-core` en `portview-app` (2026-12-31) | `portview-app` añade `portview-core = { path = "../portview-core" }` para reutilizar `textsafe::sanitize` y las teclas efectivas del `keymap`; las únicas dependencias externas nuevas son `iced 0.14.0` (feature `tokio`) y `iced_test 0.14.0` (dev-dependency). |
| `Effect`/Tasks frente a `tea.Cmd` (2026-12-31) | El `update` puro de `App` y `porttable` muta estado y devuelve `Vec<Effect>` (`Effect::{Quit, SaveSplit{width,collapsed}, ToastExpire{seq}, Table(porttable::Effect)}`; en la tabla `Effect::{LoadSnapshot{seq}, Kill{seq,target,name,signal}}`), sin llamar al monitor ni al filesystem; `App::update_iced`/`task_for_effect` los convierten con `Task::batch`/`Task::perform`. Los mensajes Go `snapshotMsg`/`actionMsg`/`tickMsg`/`toastExpiredMsg`/`layoutSavedMsg` son `Message::{Snapshot(SnapshotOutcome), Action(ActionOutcome), Tick, ToastExpired(u64), LayoutSaved(Result<(), ConfigError>)}`; `tea.Quit` es `Effect::Quit` (`iced::exit()`), y la persistencia del split es `Effect::SaveSplit` en lugar de un `tea.Cmd` que retorna `layoutSavedMsg`. |
| Tareas bloqueantes, watchdog y `tiempo agotado`/`cancelado` (2026-12-31) | `iced 0.14.0` sin feature `advanced` no re-exporta `iced::task::blocking` y 0.1.8 no modifica `Cargo.toml`; se implementa equivalente con `std::thread::spawn` + `futures::channel::oneshot` + `Task::perform` (`app/tasks.rs::blocking`). Cada efecto `LoadSnapshot`/`Kill` clona el `CancelToken`, lanza un watchdog con `std::sync::mpsc::recv_timeout` para `snapshot_timeout` 3 s / `action_timeout` 5 s y marca `timed_out`; `MonitorError::Cancelled` con `timed_out=true` se muestra como `tiempo agotado` y con `false` como `cancelado`. Tests con duraciones inyectadas (20 ms) y `FakeMonitor` bloqueante con `Condvar::wait_timeout`, nunca `time::sleep`. |
| `Option<Arc<dyn MonitorService>>` y monitor falso (2026-12-31) | Go usa interfaz `nil` y devuelve `ErrUnavailable` en un comando; Rust inyecta `monitor: Option<Arc<dyn MonitorService>>` en `App::Deps`/`porttable::Deps` y, si es `None`, la tarea responde de forma asíncrona `SnapshotOutcome`/`ActionOutcome` con `MonitorError::Domain(Error::Unavailable)`, sin panic. Los tests usan `FakeMonitor` en memoria (`Mutex` + `Condvar`, con snapshot/kill registrados, errores inyectables y bloqueo cancelable). |
| `SaveSplit` inyectado y persistencia fuera de `update` (2026-12-31) | Go guarda mediante `Deps.SaveSplit func(width int, collapsed bool) error`; Rust usa `Option<Arc<dyn Fn(i64, bool) -> Result<(), ConfigError> + Send + Sync>>`. `update` solo emite `Effect::SaveSplit{width, collapsed}` (con clamp 40/24/62 % y paso 2) si hay callback; `None` no emite ni guarda. La tarea ejecuta el callback en hilo nuevo; `Message::LayoutSaved(Ok(()))` no notifica y `LayoutSaved(Err(e))` llama a `notify(e.to_string())` generando toast `aviso: <saneado>`. |
| Ticker por suscripción y spinner (2026-12-31) | Go rearma `tea.Tick` con un comando tras cada tick; Rust usa `subscription` declarativa con `iced::time::every(1 s)` siempre activa para `Message::Tick` (la tabla no apila lecturas si `loading`), `iced::keyboard::listen()` → `key_input` para teclas y `iced::window::resize_events()` → `WindowResized`. El spinner (`SpinnerTick`, ~120 ms) solo se suscribe mientras `loading && spinning`; `SpinnerTick` avanza el frame y desarma `spinning`, y `after_update` lo rearma si sigue cargando, con un solo tick en vuelo. |
| Modal de confirmación diferido a 0.1.9 (2026-12-31) | En 0.1.8 no se instancia monitor real, no se toca `main.rs` y las teclas `x`/`t` emiten `Effect::Kill` tras pasar las guardas (atribuido, `pid > 1` y distinto del propio, `start_ticks != 0`, `writing == false`), con aviso de confirmación posterior cuando el monitor responde. El modal de confirmación de señales sigue planificado para 0.1.9 (§4). |
| Tests TUI → GUI adaptados (2026-12-31) | Los tests de `porttable`/`inspector`/`app` no inspeccionan ANSI ni celdas terminal: usan líneas puras (`plain_lines`, mismas invariantes alto × ancho), estado, geometría, `Tokens`/`readable` y `iced_test` (`Simulator::with_size`, `find`, `click`, `typewrite`, `tap_key`, `into_messages`) para textos/eventos; sin goldens ni comparación de color. En headless, la edición de filtro usa un `text_input` real (para `typewrite`/`tap_key`), los clics de pestañas/filas/botón de colapso/`splitter` emiten coordenadas lógicas vía `mouse_area`, el arrastre usa una capa `responsive` + `mouse_area` y el adaptador de teclado se ejercita generando eventos con `iced_test::simulator::{tap_key, press_key}`; la suscripción `keyboard::listen` queda para el runtime real. |
| Runas y formatos sin dependencias nuevas (2026-12-31) | Los anchos y truncados se calculan por runas (`chars().count()`, `truncate`/`truncate_left`/`pad_right`) sin dependencias de terminal; `human_bytes` reutiliza `view::human_bytes` (B/KiB/MiB/GiB). `uptime_label` y `started_label` se implementan con aritmética de `SystemTime` y calendario civil sin `chrono`/`libc` (fecha en UTC para el timestamp local, ya que `std` no expone zona horaria); `started_at` `None`/cero y skew negativo se muestran como `-`/`0m`. |

## 4. Diferencias inaceptables

| Área | Regla obligatoria en Rust | Evidencia Go (`tui-port` v0.2.0) |
| :--- | :--- | :--- |
| Guardas de señales | `Kill` recibe `ProcessRef` (PID + `start_ticks`), nunca solo un PID; rechaza `pid<=0` o señal desconocida (`ErrInvalidArgument`), `pid==1` o `pid==self` (`ErrProcessProtected`), `StartTicks==0` o `starttime` distinto del actual (`ErrProcessChanged`); relee `<pid>/stat` inmediatamente antes de la syscall; no usa shell ni `kill(1)`; `ESRCH`→`ErrNotFound`, `EPERM`/`EACCES`→`ErrPermissionDenied`; la cancelación se propaga como cancelación; la UI repite las guardas (sin dueño, `pid<=1`/propio, sin `StartTicks`) y no llama al puerto cuando fallan; `writing` impide señales concurrentes | `internal/domain/process.go:25-35`; `internal/adapters/procfs/service_linux.go:106-179,237-247`; `internal/tui/components/porttable/model.go:156-179`; `update.go:255-291`; tests `service_linux_test.go:358-482`, `porttable/update_test.go:284-346`, `security_test.go:56-115` |
| Estados y scope | `Protocol`/`SocketState`/`Scope` conservan sus valores y strings; UDP `07`→`listen`, UDP `01`→`established` (y el resto por la tabla TCP); `IsListening` solo `State==Listen`; `HasPeer` solo `Remote.Port != 0 && !wildcard`; `Attributed` solo `PID > 0`; `InScope` listen/connected/all exactamente como §2.2; `Counts` no depende del scope y cuenta `Listening` con prioridad sobre `Connected` | `internal/domain/socket.go:8-180`; `internal/domain/snapshot.go:41-71`; `internal/adapters/procfs/sockets.go:139-178`; tests `socket_test.go:5-149`, `snapshot_test.go:41-62`, `sockets_test.go:112-145` |
| Saneamiento | `textsafe` mantiene la transformación exacta (`\t`→4 espacios; Cc, Cf, `U+2028`, `U+2029`→un espacio; resto intacto; idempotente; texto imprimible preservado); se aplica a `Name`, `User`, `Cmdline`, filtro mostrado, ruta/valores de configuración, toasts, avisos y errores de `stderr`; ninguna secuencia de control o formato de `/proc` o de la config llega a la UI ni a `stderr`; la sanitización no descarta el payload imprimible | `internal/tui/textsafe/textsafe.go:14-37`; puntos de uso en `porttable/{model.go:164-173,view.go:170,178}`, `inspector/view.go:353-357`, `app/{model.go:626,660,layout.go:185,414-444}`, `main.go:36`; tests `textsafe_test.go:9-88` y tests `security_test.go` de app/componentes |
| Límites y `read_capped` | Constantes exactas de §2.2; topes del adaptador (`maxNetTableBytes` 4 MiB, `maxStatusBytes` 64 KiB, `maxStatBytes` 8 KiB, `clockTicks` 100, `ctxCheckEvery` 64); `read_capped` lee `límite+1` bytes, devuelve el corte y un flag; una tabla cortada o un tope de sockets/procesos marca `Snapshot.truncated`; se corta al llegar a `MaxSockets` y se procesa lo ya leído; primer PID gana; un socket sin dueño queda con `PID` 0 y no rompe el snapshot; `clip` no deja un rune partido; `Name`, `cmdline` y tablas nunca se leen sin tope | `internal/domain/limits.go:3-12`; `internal/adapters/procfs/processes.go:23-38,76-142,396-443`; `service_linux.go:24-25,181-215`; tests `processes_test.go:252-369`, `service_linux_test.go:275-342` |
| Errores sentinela | Las 8 clases de error de §2.2 existen con la misma semántica y se clasifican sin comparar strings; los adaptadores traducen errores de sistema como en `tui-port`; los errores esperados no hacen panic; la cancelación no se convierte en `ErrUnavailable`; los tests que usan `errors.Is` se portan como aserciones de variante/clasificación | `internal/domain/errors.go:5-15`; `internal/adapters/procfs/service_linux.go:157-179,237-247`; `processes.go:445-455`; `internal/config/config.go:51-55`; tests `service_linux_test.go:344-482`, `config_test.go:479-507` |
| Configuración | Precedencia `flags > env > archivo > defaults` para ruta y tema; archivo por defecto ausente se ignora y ruta explícita ausente es error; JSON estricto (solo las 4 claves, sin campos desconocidos, sin datos extra, `keys` string o lista pero no `null`, >1 MiB error, archivo debe ser regular y se rechazan FIFO/dispositivo); `split_width` negativo es error; `keys` de longitud 0 se conserva y falla al aplicar; `BaseFile` exacto con salto final; escritura atómica vía temporal en el directorio destino y rename, permisos `0600`, directorios `0750`, sin seguir symlink al escribir, `--force` para sobrescribir, `SaveSplit` conserva tema y keys y no toca un archivo inválido; `--init-config` gana sobre `--print-config`; `--version` y `--list-*` no leen config; `--print-config` imprime `config_path` solo si se cargó archivo y `keys: {}` si no hay overrides; errores a `stderr` con código 1 | `internal/config/config.go:57-157`; `internal/config/file.go:14-136,188-281`; `cmd/tui-port/main.go:29-123,175-216`; tests `config_test.go:52-1031`, `file_test.go:25-152`, `security_test.go:10-87`, `security_linux_test.go:14-45`, `main_test.go:77-129` |
| Keymap | Catálogo, scopes, IDs de acción, teclas por defecto, teclas fijas, acciones no configurables, teclas reservadas, parser canónico, reglas de `Apply` (orden alfabético de validación, deduplicación, sin mutar el registry, rechazo de lista vacía/tecla inválida/acción desconocida/no configurable/reservada), conflicto intra-scope como error, `Label` con `" / "` y `Match` canonicalizado; el adaptador de eventos Iced traduce a los mismos nombres canónicos sin cambiar semántica; `ctrl+c` sale incluso con filtro u overlay abierto; `filter_apply`/`filter_cancel` siguen fijas | `internal/tui/keymap/keymap.go:15-394`; `internal/tui/keymap/parse.go:10-164`; `internal/tui/app/model.go:282-355`; `internal/tui/components/porttable/update.go:108-159`; tests `keymap_test.go:8-166`, `porttable/update_test.go:409-453`, `app/model_test.go:441-484` |

## 5. Matriz Go → Rust → tests

### 5.1 Estado de implementación

- **0.1.0 — implementado (scaffold, commit `c5e0246`):** paquete
  `portview 0.1.0`, `src/main.rs` que solo imprime `portview 0.1.0`,
  README/SECURITY/LICENSE, CI y Makefile. No hay lógica de paridad ni tests Rust.
- **0.1.1 — implementado (commit `64057a5`):** workspace con
  `crates/portview-core` y `crates/portview-app`, módulos `domain` (`socket`,
  `process`, `snapshot`, `errors`, `limits`) y `textsafe`, y sus tests portados
  (16 `domain::` + 4 `textsafe::`). `portview-app` solo contiene el stub del
  binario `portview`.
- **0.1.2 — implementado (commit `26f44ae`):** `ports` (`MonitorService`,
  `CancelToken`, `MonitorError`) y `adapters::procfs` con `sockets` y
  `read_capped`; tests `ports::` 4, `procfs::sockets` 8 y `procfs::read_capped`
  3.
- **0.1.3 — implementado (rama `feature/procfs-core`):**
  `adapters::procfs::processes` (dueños, `status`/`cmdline`/`stat`/`btime`,
  `clip`, `UserCache` y `wrap_root_error`) y `adapters::procfs::service_linux`
  (`Service::new`, `Service::snapshot`, `DEFAULT_ROOT`; sin `Kill`,
  `UnsupportedService` ni `impl MonitorService`), con `nix 0.32.0` (feature
  `user`) solo para Linux. Tests `procfs::processes` 18 y `procfs::service` 7;
  validación filtrada en §8.
- **0.1.4 — implementado (rama `feature/procfs-signals` sobre `54dc168`):**
  `ports::MonitorError` ampliado (`Unsupported { platform }`,
  `Signal { pid, errno, detail }`, `domain()`; sin `Copy`),
  `service_linux` con `impl MonitorService` (`snapshot` + `kill`, `start_ticks`,
  `signal_error`, `KillEmitter` y `default_kill`), y `stub.rs` con
  `UnsupportedService` siempre compilado y seleccionado como `Service`/`new`
  fuera de Linux; `nix 0.32.0` con features `user`, `signal` y `process` solo
  para Linux. Tests `ports::` 7, `procfs::service` 15 y `procfs::stub` 4.
  Validación filtrada en §8.
- **0.1.5 — implementado (rama `feature/config-keymap`):** `portview-core::config`
  con `config/mod.rs` (`Config`, `ConfigError`, `USAGE`, `BASE_FILE`, `parse`,
  `default_config_path` y `default_config_path_from`) y `config/file.rs`
  (`FileConfig`, `KeyList`, `decode_file`, `load_file`, `write_default`,
  `save_split` y escritura atómica), más `config.example.json` en la raíz.
  Dependencias fijadas: `serde 1.0.230` (feature `derive`),
  `serde_json 1.0.158` y `directories 6.0.0`; `nix 0.32.0` en Linux añade la
  feature `fs` para `mkfifo` del test de FIFO. 47 tests `config::` (30 en
  `mod.rs` + 17 en `file.rs`); la ruta por defecto se inyecta con
  `parse_with_default_path`/`default_config_path_from` en lugar de mutar
  entorno (`unsafe` en Rust 2024) y `load_file` rechaza symlinks con
  `symlink_metadata`. Validación filtrada en §8.
- **0.1.6 — implementado (rama `feature/config-keymap`, base `733cddf`):**
  `portview-core::keymap` con `keymap/mod.rs` (`Scope`, `Action` con las 31
  acciones y `from_name`, `Binding`, `Registry` con `Default`, `new_registry`,
  `apply`, `match_key`, `keys`, `label`, `bindings`, `configurable`, `all`,
  `KeymapError` y el catálogo estático) y `keymap/parse.rs` (`canonical_key`,
  `parse_key`, `is_printable`, `split_modified_rune`, `is_named_key`,
  `is_shift_arrow`); sin dependencias nuevas (`is_printable` reutiliza
  `unicode-general-category` 1.1.0 de 0.1.1). 11 tests `keymap::` (los 8
  portados de `keymap_test.go` + 3 nuevos: conflictos, orden alfabético de
  overrides y catálogo completo). Validación filtrada en §8.
- **0.1.7 — implementado (rama `feature/iced-ui`, base `63c0e6c`):**
  `portview-app` con `src/lib.rs` (`pub mod theme; pub mod view;`),
  `src/theme.rs` (`Theme`, `themes`, `default_theme`, `theme_by_name`,
  `theme_names`, `unknown_theme_error`/`ThemeError`, `Token`, `Tokens::apply`,
  `Tokens::default` y `readable`/`Tokens::readable` para AA) y `src/view.rs`
  (geometría pura `Layout`/`Geometry` en celdas lógicas portada de
  `layout.go`, helpers de texto/estado `empty_state_text`, `status_parts`,
  `tab_labels`, `help_lines`/`config_lines`, overlay estático y shell Iced
  renderizable con `iced_test`); `src/main.rs` sigue siendo el stub del
  binario `portview`. Dependencias: `iced 0.14.0` (feature `tokio`),
  `iced_test 0.14.0` (dev-dependency) y `portview-core` por path interno.
  `docs/ui-spec.md` documenta ventana/breakpoints, chrome, tipografía,
  estados, targets, truncado, AA y el modal de confirmación (0.1.9). 6 tests
  `theme::` + 7 tests `view::` (13 nuevos; sin snapshots de color ni
  `time::sleep`); validación filtrada en §8.
- **0.1.8 — implementado (rama `feature/iced-ui` sobre `5715b9e`):**
  `portview-app` añade `app.rs` (`Tab`, `Focus`, `Deps`, `App`, `Message`,
  `Effect`, `update` puro, `update_iced`/`task_for_effect`, `init` y
  `subscription` con `iced::time::every(1 s)` + spinner gated), `app/keymap.rs`
  (`KeyInput`, `key_input` para `keyboard::Event`), `app/tasks.rs`
  (`blocking` con hilo nuevo + `Task::perform`, watchdog `CancelToken`,
  `timeout` mapeado a `tiempo agotado`/`cancelado`), `components/porttable/`
  (`mod.rs`, `model.rs`, `update.rs`, `view.rs` con `FakeMonitor` de tests) y
  `components/inspector/` (`mod.rs`, `model.rs`, `view.rs`); `view.rs` añade la
  shell dinámica con `app_view`, overlays help/config/toast, divisor
  redimensionable, pestañas/botón de colapso clicables y vistas Iced de ambos
  componentes. `main.rs` sigue siendo el stub del binario y no se instancia
  monitor real; el modal de confirmación queda diferido a 0.1.9. Sin
  dependencias nuevas (`Cargo.toml`/`Cargo.lock` sin cambios): `iced 0.14.0`
  (feature `tokio`), `iced_test 0.14.0` (dev) y `portview-core` por path
  interno. 75 tests nuevos (33 `porttable` + 14 `inspector` + 28 `app::`,
  incluido `app::keymap::tests::iced_events_map_to_canonical_keys` y 6 headless
  con `iced_test`); validación filtrada en §8.
- **0.1.9 — planificado:** modal de confirmación de señales, `cli.rs`/`main.rs`
  y composition root de ventana con monitor real.
- **0.1.10 — planificado:** target formal de fuzz para `textsafe` (los seeds de
  `FuzzSanitize` ya son test normal en 0.1.1).
- **Tests Rust existentes: 221 tests unitarios**, 16 con filtro `domain::`
  (socket, process, snapshot, errors, limits), 4 con filtro `textsafe::`, 7 con
  filtro `ports::`, 8 con filtro `procfs::sockets`, 3 con filtro
  `procfs::read_capped`, 18 con filtro `procfs::processes`, 15 con filtro
  `procfs::service`, 4 con filtro `procfs::stub`, 47 con filtro `config::`
  (30 `config::tests` + 17 `config::file::tests`), 11 con filtro `keymap::`
  (8 portados + 3 nuevos), 6 con filtro `theme::`, 7 con filtro `view::`, 33
  con filtro `porttable` (16 modelo + 17 actualización/seguridad), 14 en
  `components::inspector::tests`, y 28 con filtro `app::` (21 portados + 1
  adaptador keymap + 6 headless). Las filas de 0.1.9–0.1.10 de la matriz de
  §5.2 siguen siendo el destino planificado.

### 5.2 Matriz completa

| Go origen (`tui-port` v0.2.0) | Tests Go (archivo:líneas) | Rust destino | Fase | Tests Rust |
| :--- | :--- | :--- | :---: | :--- |
| `internal/domain/socket.go` (180 líneas) | `internal/domain/socket_test.go:5-149`: `TestProtocolString` (5), `TestProtocolIsUDP` (21), `TestSocketStateString` (32), `TestEndpointString` (57), `TestEndpointIsWildcard` (77), `TestSocketIDPrefersInode` (92), `TestSocketInScope` (112), `TestSocketAttributed` (140) | `crates/portview-core/src/domain/socket.rs` | 0.1.1 | `domain::socket::tests::{protocol_string, protocol_is_udp, socket_state_string, endpoint_string, endpoint_is_wildcard, socket_id_prefers_inode, socket_in_scope, socket_attributed}` |
| `internal/domain/process.go` (60 líneas) | `internal/domain/snapshot_test.go:64-84`: `TestProcessLabel` (64), `TestSignalString` (75); `ProcessRef` en `service_linux_test.go:358-482` y `porttable/{update,security}_test.go` | `crates/portview-core/src/domain/process.rs` (`Process::process_ref()`) | 0.1.1 | `domain::process::tests::{process_label, signal_string, process_ref}`; uso de `ProcessRef` en tests portados de `procfs`/`porttable` (fases futuras) |
| `internal/domain/snapshot.go` (71 líneas) | `internal/domain/snapshot_test.go:5-62`: `TestSnapshotProcess` (5), `TestSnapshotSocketsOf` (19), `TestSnapshotCounts` (41) | `crates/portview-core/src/domain/snapshot.rs` (`Snapshot::process -> Option<&Process>`, `Snapshot::sockets_of -> Vec<&Socket>`) | 0.1.1 | `domain::snapshot::tests::{snapshot_process, snapshot_sockets_of, snapshot_counts}` |
| `internal/domain/errors.go` (15 líneas) | Sin `errors_test.go`; clasificación usada en `config_test.go`, `service_linux_test.go`, `porttable/*_test.go` | `crates/portview-core/src/domain/errors.rs` (`domain::Error`, re-exportado por `domain`, 8 variantes con mensajes exactos en español) | 0.1.1 | `domain::errors::tests::display_messages` (8 mensajes `Display`); clasificación mediante los tests portados de `config`/`procfs`/`porttable` (fases futuras) |
| `internal/domain/limits.go` (12 líneas) | `service_linux_test.go:317-342`, `processes_test.go:252-288,345-369`, `config_test.go:479-507` | `crates/portview-core/src/domain/limits.rs` | 0.1.1 | `domain::limits::tests::limits_match_contract` (las 6 constantes); topes cubiertos por los tests portados de `procfs` y `config` (fases futuras) |
| `internal/domain/doc.go` (3 líneas) | — | `crates/portview-core/src/domain/mod.rs` | 0.1.1 | — |
| `internal/tui/textsafe/textsafe.go` (37 líneas) | `internal/tui/textsafe/textsafe_test.go:9-88`: `TestSanitizeNeutralizesTerminalSequences` (9), `TestSanitizeLeavesNoControlOrFormatRunes` (45), `FuzzSanitize` (61-88) | `crates/portview-core/src/textsafe.rs` | 0.1.1 | `textsafe::tests::{neutralizes_terminal_sequences, leaves_no_control_or_format_runes, fuzz_seeds_are_sanitized_and_idempotent, empty_is_empty}`; target formal de fuzz en 0.1.10 |
| `internal/ports/monitor.go` (16 líneas) | Sin tests propios (interfaz); `.agents/testing.md` | `crates/portview-core/src/ports/mod.rs` (`MonitorService`, `CancelToken`, `MonitorError` con `Unsupported`/`Signal` y `domain()`) | 0.1.2–0.1.4 | `ports::tests::{cancel_token_starts_active_and_shares_cancellation, monitor_error_cancelled_displays_cancelado, monitor_error_from_domain_is_transparent, cancel_token_is_send_and_sync, monitor_error_unsupported_keeps_platform_and_domain, monitor_error_signal_keeps_errno_and_context, monitor_error_domain_classifies_variants}` (7); contrato ejercitado por los adaptadores (`service_linux::tests`, `stub::tests`) y en fases futuras por el monitor falso de `portview-app` |
| `internal/adapters/procfs/sockets.go` (178 líneas) | `sockets_test.go:22-257`: `TestDecodeEndpoint` (22), `TestDecodeEndpointRejectsMalformed` (86), `TestStateOf` (112), `TestParseNetLine` (146), `TestParseNetLineRejectsShortRows` (171), `TestParseNetFile` (187), `TestParseNetFileEmpty` (221), `FuzzParseNetFile` (230-257) | `crates/portview-core/src/adapters/procfs/sockets.rs` | 0.1.2 | `procfs::sockets::tests::{decode_endpoint, decode_endpoint_rejects_malformed, state_of, parse_net_line, parse_net_line_rejects_short_rows, parse_net_file, parse_net_file_empty, parse_net_file_fuzz_seeds_respect_limit}` (8: los 7 tests + seeds del fuzz como test normal) |
| `internal/adapters/procfs/processes.go` (455 líneas) | `processes_test.go:66-424`: `TestParseStatus` (66), `TestParseStatusWithoutFields` (86), `TestParseCmdline` (98), `TestParseStartTime` (117), `TestParseBootTime` (141), `TestSocketInode` (157), `TestPIDOf` (180), `TestOwnerPIDs` (205), `TestUserCacheCachesHitsAndMisses` (218), `TestUserCacheStopsAtTheLimit` (252), `TestUserCacheNilFallsBack` (289), `TestClip` (297), `TestReadProcessWithoutFiles` (318), `TestReadProcessWithoutBootTime` (335), `TestReadCapped` (345), `FuzzParseStatus` (370), `FuzzParseCmdline` (384), `FuzzParseStartTime` (398), `FuzzParseBootTime` (412) | `crates/portview-core/src/adapters/procfs/processes.rs` (+ `read_capped` en `procfs/mod.rs`) | 0.1.3 (`read_capped` en 0.1.2) | `procfs::processes::tests::{parse_status, parse_status_without_fields, parse_cmdline, parse_start_time, parse_boot_time, socket_inode, pid_of, owner_pids, user_cache_caches_hits_and_misses, user_cache_stops_at_the_limit, user_cache_none_falls_back, clip, read_process_without_files, read_process_without_boot_time, parse_status_fuzz_seeds, parse_cmdline_fuzz_seeds, parse_start_time_fuzz_seeds, parse_boot_time_fuzz_seeds}` (18: los 14 tests sin `TestReadCapped` + seeds de los 4 fuzz como tests normales); `TestReadCapped` → `procfs::read_capped_tests` (3, 0.1.2) |
| `internal/adapters/procfs/service_linux.go` (247 líneas) | `service_linux_test.go` (`//go:build linux`) `72-482`: `TestNewUsesProcWhenRootIsEmpty` (72), `TestNewRejectsBadRoots` (90), `TestSnapshotReadsFixture` (109), `TestSnapshotToleratesMissingTables` (275), `TestSnapshotWithoutTables` (306), `TestSnapshotBoundsSockets` (317), `TestSnapshotRejectsCanceledContext` (344), `TestKillRejectsInvalidArguments` (358), `TestKillProtectsCriticalProcesses` (377), `TestKillRejectsCanceledContext` (391), `TestKillVerifiesTheProcessIdentity` (406), `TestSignalErrorTranslates` (456) | `crates/portview-core/src/adapters/procfs/service_linux.rs` (+ re-export en `procfs/mod.rs`, Linux) | 0.1.3–0.1.4 | `procfs::service_linux::tests::{new_uses_proc_when_root_is_empty, new_rejects_bad_roots, snapshot_reads_fixture, snapshot_tolerates_missing_tables, snapshot_without_tables, snapshot_bounds_sockets, snapshot_rejects_canceled_context}` (7, 0.1.3) y `{kill_rejects_invalid_arguments, kill_protects_critical_processes, kill_rejects_canceled_context, kill_verifies_the_process_identity, signal_error_translates, kill_requires_a_configured_emitter, kill_maps_term_to_sigterm, kill_rejects_malformed_start_time}` (8, 0.1.4; total 15 con filtro `procfs::service`) |
| `internal/adapters/procfs/service_other.go` (38 líneas) | Sin `_test.go` (build tag `!linux`) | `crates/portview-core/src/adapters/procfs/stub.rs` (`UnsupportedService`, `new`; re-export como `Service`/`new` en no Linux) | 0.1.4 | `procfs::stub::tests::{new_is_always_ok, snapshot_reports_unsupported_with_platform, kill_reports_unsupported_with_platform, unsupported_service_implements_monitor_service}` (4: construcción OK y `snapshot`/`kill` devuelven `MonitorError::Unsupported { platform }`) |
| `internal/adapters/procfs/doc.go` (10 líneas) | — | Documentación de `adapters::procfs` | 0.1.2–0.1.4 | — |
| `internal/config/config.go` (157 líneas) | `config_test.go:52-772`: `TestParseDefaults` (52), `TestParseEnvironmentDefaults` (82), `TestParseNilGetenv` (116), `TestParseFlagsOverrideEnvironment` (131), `TestParseUnknownFlag` (167), `TestParseUnexpectedArgument` (180), `TestParseHelp` (198), `TestParseVersionSkipsValidation` (204), `TestParseVersionDefaultsOff` (227), `TestParseListFlagsSkipValidation` (239), `TestParseListFlagsDefaultOff` (283), `TestUsageListsFlags` (295), `TestParseConfigDefaultMissing` (313), `TestParseConfigDefaultLoaded` (339), `TestParseConfigExplicitMissing` (365), `TestParseConfigPathPrecedence` (391), `TestParseConfigThemePrecedence` (436), `TestParseConfigFileErrors` (479), `TestParseConfigKeysPreserved` (508), `TestParseConfigSplitLayout` (536), `TestParseConfigSplitWidthNegative` (560), `TestParseVersionSkipsConfigLoad` (570), `TestParseInitConfig` (585), `TestParseInitConfigDefaultPath` (623), `TestParseInitConfigUnresolvablePath` (643), `TestParsePrintConfig` (659), `TestParsePrintConfigThemeFlagWins` (693), `TestParsePrintConfigMissingFile` (706), `TestParsePrintConfigInvalidFile` (715), `TestParseEarlyOutputPrecedence` (725) | `crates/portview-core/src/config/mod.rs` | 0.1.5 | Los 30 tests portados: `config::tests::{parse_defaults, parse_environment_defaults, parse_nil_getenv, parse_flags_override_environment, parse_unknown_flag, parse_unexpected_argument, parse_help, parse_version_skips_validation, parse_version_defaults_off, parse_list_flags_skip_validation, parse_list_flags_default_off, usage_lists_flags, parse_config_default_missing, parse_config_default_loaded, parse_config_explicit_missing, parse_config_path_precedence, parse_config_theme_precedence, parse_config_file_errors, parse_config_keys_preserved, parse_config_split_layout, parse_config_split_width_negative, parse_version_skips_config_load, parse_init_config, parse_init_config_default_path, parse_init_config_unresolvable_path, parse_print_config, parse_print_config_theme_flag_wins, parse_print_config_missing_file, parse_print_config_invalid_file, parse_early_output_precedence}` (ruta inyectada) |
| `internal/config/file.go` (281 líneas) | `file_test.go:25-152`: `TestKeyListUnmarshalJSON` (25), `TestKeyListEmptyListPreserved` (63), `TestLoadFile` (77), `TestLoadFileValid` (117), `TestDefaultConfigPath` (145); `security_test.go:10-67`: `TestWriteDefaultDoesNotFollowSymlink` (10), `TestWriteDefaultCreatesAPrivateDirectory` (50), `FuzzDecodeFile` (69-87); `security_linux_test.go:14-45`: `TestLoadFileRejectsFIFO` (14), `TestLoadFileRejectsDevice` (36); `config_test.go:772-1031`: `TestWriteDefault` (772), `TestWriteDefaultEmptyPath` (859), `TestWriteDefaultDirectoryTarget` (865), `TestSaveSplitCreatesFile` (899), `TestSaveSplitPreservesThemeAndKeys` (959), `TestSaveSplitInvalidFileNotOverwritten` (996), `TestSaveSplitRejectsInvalidArgs` (1014) | `crates/portview-core/src/config/file.rs` | 0.1.5 | Los 17 tests: `config::file::tests::{write_default, write_default_empty_path, write_default_directory_target, save_split_creates_file, save_split_preserves_theme_and_keys, save_split_invalid_file_not_overwritten, save_split_rejects_invalid_args, key_list_unmarshal_json, key_list_empty_list_preserved, load_file, load_file_valid, default_config_path, decode_file_fuzz_seeds, write_default_does_not_follow_symlink, write_default_creates_a_private_directory, load_file_rejects_fifo, load_file_rejects_device}` (seeds de `FuzzDecodeFile` como test normal; `load_file` rechaza symlink por `symlink_metadata`) |
| `internal/tui/keymap/keymap.go` (394 líneas) + `parse.go` (164 líneas) | `keymap_test.go:8-166`: `TestCanonicalKey` (8), `TestParseKey` (31), `TestDefaultRegistryCoversEveryScope` (49), `TestRegistryMatch` (60), `TestRegistryApply` (98), `TestRegistryApplyRejects` (121), `TestRegistryApplyDeduplicates` (143), `TestRegistryKeysUsesFixedKeys` (156) | `crates/portview-core/src/keymap/{mod.rs,parse.rs}`; adaptador de eventos Iced en `portview-app` | 0.1.6 / 0.1.8 | `keymap::tests::{canonical_key, parse_key, default_registry_covers_every_scope, registry_match, registry_apply, registry_apply_rejects, registry_apply_deduplicates, registry_keys_uses_fixed_keys, registry_apply_rejects_conflicts, registry_apply_validates_actions_in_alphabetical_order, default_registry_has_every_catalog_action}` (11: los 8 portados en 0.1.6 + 3 nuevos) y `app::keymap::tests::iced_events_map_to_canonical_keys` (1 en 0.1.8) |
| `internal/tui/styles/styles.go` (283 líneas) | `styles_test.go:9-117`: `TestCatalog` (9), `TestThemeByNameRejectsUnknown` (28), `TestApplyBuildsTokens` (36), `TestApplyBuildsTheRedesignTokens` (55) | `crates/portview-app/src/theme.rs` | 0.1.7 | `theme::tests::{catalog, theme_by_name_rejects_unknown, apply_builds_tokens, apply_builds_the_redesign_tokens, contrast_meets_wcag_aa, unknown_theme_lists_valid_names}` (6): catálogo/orden, lookup con trim, tokens puros sin estado global, colores exactos de los 24 pares del rediseño, `readable` AA en las 4 paletas y error con nombres válidos |
| `internal/tui/app/model.go` (694), `layout.go` (611), `keymap.go` (33) | `app/model_test.go:173-642`: `TestNewDefaults` (173), `TestConfiguredLayout` (195), `TestTabsSwitchScope` (210), `TestTabClick` (231), `TestFocusToggles` (249), `TestToggleInspectorPersists` (275), `TestSplitResizePersists` (302), `TestCollapseButton` (327), `TestSplitterDrag` (345), `TestHelpOverlay` (383), `TestConfigOverlay` (419), `TestQuitKeys` (441), `TestFilterCapturesInput` (459), `TestRenderShape` (485), `TestToastLifecycle` (508), `TestCollapsedLayoutUsesFullWidth` (524), `TestChromeRendering` (540), `TestLayoutFitAtHundredColumns` (583), `TestStatusKeepsTheModuleAtEightyColumns` (629); `app/security_test.go:10-45`: `TestConfigOverlayNeutralizesThePath` (10), `TestToastNeutralizesTerminalSequences` (31) | `crates/portview-app/src/{app.rs,app/keymap.rs,app/tasks.rs,view.rs}` | 0.1.7–0.1.9 | 0.1.7: `view::tests::{shell_shows_title_version_tabs_and_headers, empty_states_show_expected_texts, detail_has_sections_and_placeholder, layout_computes_panel_geometry_and_split_clamp, collapsed_detail_keeps_hidden_geometry, hit_testing_maps_tabs_collapse_splitter_and_panels, headless_shell_finds_title_and_headers}` (7: geometría + shell estática headless); 0.1.8 implementado: `app::tests::{new_defaults, configured_layout, tabs_switch_scope, tab_click, focus_toggles, toggle_inspector_persists, split_resize_persists, collapse_button, splitter_drag, help_overlay, config_overlay, quit_keys, filter_captures_input, render_shape, toast_lifecycle, collapsed_layout_uses_full_width, chrome_rendering, layout_fit_at_hundred_columns, status_keeps_the_module_at_eighty_columns, config_overlay_neutralizes_the_path, toast_neutralizes_terminal_sequences}` (21), `app::keymap::tests::iced_events_map_to_canonical_keys` (1) y 6 headless (`headless_row_click_selects_and_never_signals`, `headless_tab_click_switches_scope_and_focus`, `headless_filter_typewrite_apply_and_clear`, `headless_collapse_and_split_controls`, `headless_overlays_block_mouse_and_close_with_key`, `headless_keyboard_event_adapter_drives_app`) = 28 con filtro `app::`; 0.1.9: modal de confirmación |
| `internal/tui/components/porttable/model.go` (834), `update.go` (393), `view.go` (295) | `model_test.go:285-870`: `TestNewDefaults` (285), `TestSnapshotAppliesTheScope` (332), `TestEndpointKeepsThePortWhenTruncated` (363), `TestRowsAreOrderedByPort` (374), `TestSelectionIsCachedAndKeepsTheIDAcrossRefreshes` (428), `TestSetScopeKeepsTheSelectedSocket` (477), `TestSortCyclesTheOrder` (509), `TestFilterNarrowsAndEscapeClears` (554), `TestFilterMatchesEveryField` (598), `TestCountsSummariseTheWholeSnapshot` (651), `TestStateLinesExplainEveryEmptyTable` (674), `TestClickSelectsTheRowUnderThePointer` (714), `TestWheelScrollsTheWindow` (747), `TestViewKeepsTheLineAndWidthInvariants` (785), `TestViewPadsEveryRowToTheWidth` (823), `TestSelectedRowUsesTheGutterAndNoReverseVideo` (843); `update_test.go:38-475`: `TestInitSchedulesALoadAndATick` (38), `TestInitWithoutMonitorReportsUnavailable` (75), `TestTickReloadsAndRearms` (99), `TestTickSkipsWhileALoadIsInFlight` (138), `TestStaleSnapshotIsDropped` (166), `TestRefreshRetriesAfterAFailure` (184), `TestKillKeySignalsAndNotifies` (211), `TestTermKeySendsSIGTERM` (258), `TestSignalGuards` (284), `TestSignalFailureIsReported` (348), `TestStaleActionIsDropped` (387), `TestKeymapDrivesTheTable` (409), `TestCommandsUseABoundedContext` (475); `security_test.go:12-115`: `TestProcessNameCannotInjectTerminalSequences` (12), `TestUnverifiedProcessIsNotSignaled` (56), `TestRecycledProcessIsReported` (80), `TestFilterAndErrorsCannotInjectTerminalSequences` (103) | `crates/portview-app/src/components/porttable/{mod.rs,model.rs,update.rs,view.rs}` | 0.1.7–0.1.9 | 0.1.7: shell estática de tabla en `view::tests::{shell_shows_title_version_tabs_and_headers, empty_states_show_expected_texts, headless_shell_finds_title_and_headers}`; 0.1.8 implementado: `components::porttable::model::tests::{new_defaults, snapshot_applies_the_scope, endpoint_keeps_the_port_when_truncated, rows_are_ordered_by_port, selection_is_cached_and_keeps_the_id_across_refreshes, set_scope_keeps_the_selected_socket, sort_cycles_the_order, filter_narrows_and_escape_clears, filter_matches_every_field, counts_summarise_the_whole_snapshot, state_lines_explain_every_empty_table, click_selects_the_row_under_the_pointer, wheel_scrolls_the_window, view_keeps_the_line_and_width_invariants, view_pads_every_row_to_the_width, selected_row_uses_the_gutter_and_no_reverse_video}` (16) y `components::porttable::update::tests::{init_schedules_a_load_and_a_tick, init_without_monitor_reports_unavailable, tick_reloads_and_rearms, tick_skips_while_a_load_is_in_flight, stale_snapshot_is_dropped, refresh_retries_after_a_failure, kill_key_signals_and_notifies, term_key_sends_sigterm, signal_guards, signal_failure_is_reported, stale_action_is_dropped, keymap_drives_the_table, commands_use_a_bounded_context, process_name_cannot_inject_terminal_sequences, unverified_process_is_not_signaled, recycled_process_is_reported, filter_and_errors_cannot_inject_terminal_sequences}` (17) = 33 con filtro `porttable`; 0.1.9: tests nuevos del modal de confirmación (cancelar/confirmar) |
| `internal/tui/components/inspector/model.go` (224), `view.go` (557) | `model_test.go:139-492`: `TestViewAttributed` (139), `TestViewLayout` (187), `TestViewUnattributed` (211), `TestViewEmpty` (236), `TestSetSelectionKeepsAndResetsScroll` (266), `TestUpdateScrollsTheViewport` (309), `TestMouseWheelScrolls` (345), `TestWindowSizeIsIgnored` (357), `TestNewFallsBackToDefaults` (368), `TestCustomBindingScrolls` (377), `TestCmdlineWrapping` (393), `TestHumanBytes` (447), `TestUptimeLabel` (467); `security_test.go:10-29`: `TestViewNeutralizesProcessMetadata` (10) | `crates/portview-app/src/components/inspector/{mod.rs,model.rs,view.rs}` | 0.1.7–0.1.9 | 0.1.7: shell estática del detalle en `view::tests::detail_has_sections_and_placeholder` (secciones y placeholder); 0.1.8 implementado: `components::inspector::tests::{view_attributed, view_layout, view_unattributed, view_empty, set_selection_keeps_and_resets_scroll, update_scrolls_the_viewport, mouse_wheel_scrolls, window_size_is_ignored, new_falls_back_to_defaults, custom_binding_scrolls, cmdline_wrapping, human_bytes, uptime_label, view_neutralizes_process_metadata}` (14) |
| `cmd/tui-port/main.go` (216 líneas) | `cmd/tui-port/main_test.go:23-144`: `TestPrintThemes` (23), `TestPrintKeys` (55), `TestPrintConfig` (77), `TestPrintConfigDefaults` (110), `TestPrintConfigRejectsUnknownTheme` (124), `TestVersionLine` (131) | `crates/portview-app/src/main.rs` + `crates/portview-app/src/cli.rs` | 0.1.9 | Los 6 tests portados con salida `portview` y las rutas/env renombradas de §3; casos CLI de exit code 0/1 |
| Fuera de port: `Dockerfile`, `compose.yaml`, `Makefile`, `.air.toml`, `.goreleaser.yaml`, `.github/workflows/release.yml`, `scripts/install.*`, `bin/` | — | No aplica | — | — |

Cobertura de la matriz: 20 archivos `*_test.go` de `tui-port` v0.2.0, con 181
funciones `Test*` (más `TestMain` en `config_test.go`) y 7 `Fuzz*` (los fuzz se
portan como seeds normales salvo el target formal de `textsafe` en 0.1.10). No
se omite ningún paquete con tests; los paquetes sin test propio
(`internal/ports`, `service_other.go`) indican su cobertura indirecta o el test
nuevo previsto.

## 6. Decisión de workspace y dependencias

### 6.1 Layout

Workspace Cargo con dos crates; el binario público es `portview`:

```text
portview/
├── Cargo.toml                     # [workspace] members = ["crates/portview-core", "crates/portview-app"]
└── crates/
    ├── portview-core/             # dominio puro, sin Iced ni SO en domain
    │   └── src/
    │       ├── lib.rs
    │       ├── domain/{socket, process, snapshot, errors, limits}.rs
    │       ├── textsafe.rs
    │       ├── ports/             # MonitorService, CancelToken (0.1.2)
    │       ├── adapters/procfs/   # Linux + UnsupportedService (0.1.2–0.1.4)
    │       ├── config/            # 0.1.5
    │       └── keymap/            # 0.1.6
    └── portview-app/              # binario `portview`
        └── src/
            ├── main.rs            # 0.1.9
            ├── cli.rs             # 0.1.9
            ├── theme.rs           # 0.1.7
            ├── app.rs / view.rs   # 0.1.7–0.1.9
            └── components/        # porttable, inspector (0.1.7–0.1.9)
```

- `portview-core`: sin Iced y sin acceso al sistema operativo en `domain`; en
  0.1.1 solo depende de `thiserror` y `unicode-general-category`. Los módulos
  `ports`, `adapters::procfs` (solo Linux), `config` y `keymap` se añaden en
  0.1.2–0.1.6. `textsafe` es puro y queda en core.
- `portview-app`: binario `portview`, sin Iced hasta 0.1.7; contiene `theme`,
  `app`, `components`, `view`, `cli.rs` y `main.rs`. El adaptador de eventos
  Iced del keymap llega en 0.1.8.
- El scaffold actual de 0.1.0 (paquete raíz + `src/main.rs`) se convierte en
  workspace en 0.1.1; no se conserva un segundo binario en la raíz.

### 6.2 Dependencias previstas por fase (según plan maestro)

| Fase | Crate | Dependencia | Uso |
| :---: | :--- | :--- | :--- |
| 0.1.1 | `portview-core` | `thiserror` `2.0.28` | Errores de dominio con las 8 variantes y su `Display`/fuente |
| 0.1.1 | `portview-core` | `unicode-general-category` `1.1.0` | Clasificación Cc/Cf en `textsafe` |
| 0.1.2 | `portview-core` | Sin dependencias nuevas | `ports`: `MonitorService` y `CancelToken` propios |
| 0.1.2–0.1.4 | `portview-core` | `nix` `0.32.0` (solo `cfg(target_os = "linux")`), features `fs`, `user`, `signal`, `process` (`signal` implica `process`; `fs` solo para `mkfifo` del test Linux de `config`) | `User::from_uid` (caché de usuarios), `kill` + `Signal::{SIGKILL, SIGTERM}` + `Pid::from_raw` (señales), `Errno` (clasificación) y `mkfifo` (test de FIFO); sin `unsafe` propio |
| 0.1.2–0.1.5 | `portview-core` | `tempfile` (dev-dependency) | Fixtures de `/proc` en directorios temporales y tests de archivos/permisos |
| 0.1.5 | `portview-core` | `serde` `1.0.230` (feature `derive`), `serde_json` `1.0.158` | Config JSON estricto y `BaseFile`/`SaveSplit` |
| 0.1.5 | `portview-core` | `directories` `6.0.0` | Ruta de configuración XDG (`$XDG_CONFIG_HOME/portview/config.json`) vía `BaseDirs` |
| 0.1.6 | `portview-core` | Sin dependencias nuevas | Catálogo, parser y `Apply` del keymap; `is_printable` reutiliza `unicode-general-category` 1.1.0 fijada en 0.1.1 |
| 0.1.7 | `portview-app` | `portview-core` (path interno `../portview-core`) | `textsafe::sanitize` en la shell y teclas efectivas del keymap; no es dependencia externa |
| 0.1.7–0.1.9 | `portview-app` | `iced` `0.14.0` con feature `tokio` (features default) | GUI de escritorio; fijado en 0.1.7 (`Cargo.lock`: `iced 0.14.0`, `iced_core 0.14.0`, `iced_widget 0.14.2`, `iced_renderer 0.14.0`, `iced_runtime 0.14.0`, `iced_wgpu 0.14.0`, `iced_tiny_skia 0.14.1`, `iced_winit 0.14.1`, `iced_selector 0.14.0`) |
| 0.1.7–0.1.9 | `portview-app` | `iced_test` `0.14.0` (dev-dependency) | Tests headless de widgets/vistas con `Simulator`/`find`; sin `ICED_TEST_BACKEND` obligatorio (fallback `tiny-skia`) |
| 0.1.8 | `portview-app` | Sin dependencias nuevas (`Cargo.toml`/`Cargo.lock` sin cambios) | Adaptador de eventos Iced → `portview-core::keymap` (`app/keymap.rs`), shell dinámica (`view.rs`), `app.rs`/`app/tasks.rs` y componentes `porttable`/`inspector`; `Task::perform` + `std::thread`/`oneshot` y `iced::time::every`/`keyboard::listen`/`window::resize_events` ya re-exportados por Iced |
| 0.1.9 | `portview-app` | Sin dependencias nuevas | `cli.rs`/`main.rs`; parseo con biblioteca estándar |
| 0.1.10 | — | Infraestructura de fuzz según plan | Target formal de `textsafe` |

No se añaden dependencias fuera de esta tabla sin decisión explícita. No aplica
`pnpm`/`npm`: el proyecto es Rust y usa Cargo. `thiserror`, `unicode-general-category`,
`nix`, `tempfile`, `serde`, `serde_json` y `directories` quedan fijadas en 0.1.5
y 0.1.6 no añade ninguna (`is_printable` reutiliza `unicode-general-category`
1.1.0); `iced` e `iced_test` quedan fijadas en 0.1.7 (`0.14.0`), según el plan
maestro, y `portview-app` enlaza `portview-core` por path interno sin
dependencias externas adicionales. En 0.1.8 no se modifican `Cargo.toml` ni
`Cargo.lock` (tampoco se habilita la feature `advanced` de Iced: el adaptador de
teclado usa `keyboard::listen` y las tareas bloqueantes `Task::perform` +
`std::thread`).

## 7. Fuera de alcance

- **macOS y Windows reales:** solo compilan con `UnsupportedService`, que
  devuelve `ErrUnsupported` en `Snapshot` y `Kill`; no hay adaptador de sistema
  ni permisos/UI específicos de plataforma.
- **Instaladores, empaquetado y release automation:** `scripts/install.sh`,
  `scripts/install.ps1`, GoReleaser, workflow de release y publicación de
  artefactos.
- **API HTTP:** el port no expone API; no aplica Scalar, Scribe ni Swagger.
- **Notas de fase no solicitadas:** no se crean notas de seguimiento en
  ZenNotes ni se actualizan documentos de estado derivados de la fase sin
  instrucción explícita.
- **Modificar `tui-port`:** el repositorio origen solo se lee.
- **Docker/Compose/Dockerfile:** no se añaden al port por decisión del usuario
  (ver §8).

## 8. Tooling de esta fase

| Dato | Valor verificado |
| :--- | :--- |
| Host | Linux; Rust `1.101.0` (`rustc 1.101.0`, `cargo 1.101.0`) en `~/.cargo/bin` |
| Contenedores | Sin `Dockerfile`, `compose.yaml` ni dependencia de Docker por decisión del usuario; la validación se ejecuta en el host |
| MSRV | `rust-version = "1.88"` declarado en el `Cargo.toml` raíz (`[workspace.package]`) y heredado por ambos crates; edición 2024 |
| CI | GitHub Actions, `ubuntu-latest`, Rust stable con `rustfmt` y `clippy`; ejecuta `make fmt-check`, `make lint`, `make test`, `make build` |
| Flujo local | `Makefile` del repo: `make fmt-check`, `make lint`, `make test`, `make build`, `make doc`; por fase `make lint-pkg PKG=…`, `make test-pkg PKG=… TEST=…`, `make test-run PKG=… TEST=…` |
| Validación 0.1.1 | En 0.1.1 (host, `PATH="$HOME/.cargo/bin:$PATH"`, sin Docker): `make fmt-check`, `make test-pkg PKG=portview-core TEST='domain::'` (16 passed), `make test-pkg PKG=portview-core TEST='textsafe::'` (4 passed), `make lint-pkg PKG=portview-core`, `make build` y `./target/debug/portview` → `portview 0.1.0`. No se ejecutaron `make test`, `make lint` global ni `make doc` (reservados a 0.1.10/CI). En 0.1.0 se ejecutaron `make fmt-check` y `make build` |
| Validación 0.1.2 | En 0.1.2 (host, sin Docker): `make test-pkg PKG=portview-core TEST='procfs::sockets'` (8 passed), `make test-pkg PKG=portview-core TEST='procfs::read_capped'` (3 passed), `make test-pkg PKG=portview-core TEST='ports::'` (4 passed), `make lint-pkg PKG=portview-core`, `make fmt-check` y `make build` |
| Validación 0.1.3 | En 0.1.3 (host, `PATH="$HOME/.cargo/bin:$PATH"`, sin Docker): `make fmt-check`, `make test-pkg PKG=portview-core TEST='procfs::processes'` (18 passed), `make test-pkg PKG=portview-core TEST='procfs::service'` (7 passed), `make lint-pkg PKG=portview-core` y `make build`; `Cargo.lock` actualizado con `nix 0.32.0` y `cfg_aliases 0.2.2`. No se ejecutaron `make test`, `make lint` global ni `make doc` |
| Validación 0.1.4 | En 0.1.4 (host, `PATH="$HOME/.cargo/bin:$PATH"`, sin Docker): `make fmt`, `make fmt-check`, `make test-pkg PKG=portview-core TEST='ports::'` (7 passed), `make test-pkg PKG=portview-core TEST='procfs::service'` (15 passed), `make test-pkg PKG=portview-core TEST='procfs::stub'` (4 passed), `make lint-pkg PKG=portview-core`, `make build`; cross-platform: `cargo tree -p portview-core --target x86_64-unknown-linux-gnu --depth 1` muestra `nix v0.32.0`, `cargo tree -p portview-core --target x86_64-pc-windows-msvc --depth 1` no lo muestra y `rustup target add x86_64-pc-windows-gnu` + `cargo check -p portview-core --target x86_64-pc-windows-gnu` compila la librería (warnings de `dead-code` en módulos solo Linux, sin errores). No se ejecutaron `make test`, `make lint` global ni `make doc` |
| Validación 0.1.5 | En 0.1.5 (host, `PATH="$HOME/.cargo/bin:$PATH"`, sin Docker): `make fmt`, `make fmt-check`, `make test-pkg PKG=portview-core TEST='config::'` (47 passed), `make lint-pkg PKG=portview-core`, `make build`, `cargo check -p portview-core --target x86_64-pc-windows-gnu` (0 errores; 36 warnings `dead-code` preexistentes de módulos solo Linux, ninguno de `config`) y `Cargo.lock` actualizado con `serde 1.0.230`, `serde_json 1.0.158`, `directories 6.0.0` y transitivas (`dirs-sys`, `serde_core`, `serde_derive`, `itoa`, `memchr`, `zmij`, `libredox`, `redox_users`, `option-ext`). No se ejecutaron `make test`, `make lint` global, `make doc` ni `make test-run` |
| Validación 0.1.6 | En 0.1.6 (host, `PATH="$HOME/.cargo/bin:$PATH"`, sin Docker): `make fmt`, `make fmt-check`, `make test-pkg PKG=portview-core TEST='keymap::'` (11 passed, 122 filtered out), `make lint-pkg PKG=portview-core`, `make build` y `cargo check -p portview-core --target x86_64-pc-windows-gnu` (0 errores; 36 warnings `dead-code` preexistentes de módulos solo Linux, ninguno de `keymap`); sin cambios en `Cargo.toml`/`Cargo.lock` (0 dependencias nuevas). No se ejecutaron `make test`, `make lint` global, `make doc` ni `make test-run` |
| Validación 0.1.7 | En 0.1.7 (host, `PATH="$HOME/.cargo/bin:$PATH"`, sin Docker): `make fmt`, `make fmt-check`, `make test-pkg PKG=portview-app TEST='theme::'` (6 passed, 7 filtered out), `make test-pkg PKG=portview-app TEST='view::'` (7 passed, 6 filtered out; headless con `iced_test` sin `ICED_TEST_BACKEND`), `make lint-pkg PKG=portview-app`, `make build`; `Cargo.lock` actualizado con `iced 0.14.0` y su árbol (`iced_test 0.14.0`, `iced_widget 0.14.2`, `iced_winit 0.14.1`, `iced_tiny_skia 0.14.1`, `iced_wgpu 0.14.0`, `iced_renderer 0.14.0`, `iced_runtime 0.14.0`, `iced_core 0.14.0`, `iced_graphics 0.14.0`, `iced_futures 0.14.0`, `iced_program 0.14.0`, `iced_selector 0.14.0`, `iced_debug 0.14.0`, más transitivas de render/fuentes). No se ejecutaron `make test`, `make lint` global, `make doc`, `make test-run`, tests de `portview-core` ni `cargo check` Windows (fuera del alcance de esta subfase) |
| Validación 0.1.8 | En 0.1.8 (host, `PATH="$HOME/.cargo/bin:$PATH"`, sin Docker): `make fmt`, `make fmt-check`, `make test-pkg PKG=portview-app TEST='porttable'` (33 passed, 55 filtered out), `make test-pkg PKG=portview-app TEST='app::'` (28 passed, 60 filtered out), `make lint-pkg PKG=portview-app` y `make build`. `make test-pkg PKG=portview-app TEST='inspector'` ejecuta 15 tests: los 14 `components::inspector::tests::*` más `app::tests::toggle_inspector_persists` por coincidencia del subfiltro `inspector` con el nombre del test de app; el total del crate sigue siendo 221 (14 inspector reales). Sin cambios en `Cargo.toml`/`Cargo.lock`; sin `unsafe`, `Command`, `set_var` ni `time::sleep` en `crates/portview-app/src` (grep vacío); sin `unwrap`/`expect` en código de producción; headless sin `ICED_TEST_BACKEND`. No se ejecutaron `make test`, `make lint` global, `make doc`, `make test-run` ni tests de `portview-core` |

## 9. Cambios de este contrato

| Fecha | Cambio | Motivo |
| :--- | :--- | :--- |
| 2026-12-31 | Versión inicial | Subfase 0.1.0; baseline `tui-port` v0.2.0 (`497d67d`) |
| 2026-12-31 | Estado tras 0.1.1 | Workspace con `portview-core`/`portview-app`; `domain` y `textsafe` implementados en el árbol de trabajo; 20 tests unitarios filtrados (`domain::` 16, `textsafe::` 4); §5.2 actualizada con los nombres reales |
| 2026-12-31 | Estado tras 0.1.2 y 0.1.3 | `ports`, `sockets` y `read_capped` (commit `26f44ae`); `processes` y `service_linux` sin `Kill`/`UnsupportedService` en la rama `feature/procfs-core`; 60 tests unitarios (18 `procfs::processes`, 7 `procfs::service`); §3 añade el error de `close` no propagado por `read_capped`; §5.2 actualizada con archivos y tests reales |
| 2026-12-31 | Estado tras 0.1.4 | `MonitorError` ampliado y `service_linux` con `impl MonitorService` (`snapshot` + `kill`), `stub.rs` con `UnsupportedService` y `nix 0.32.0` con features `user`/`signal`/`process` en la rama `feature/procfs-signals`; 75 tests unitarios (7 `ports::`, 15 `procfs::service`, 4 `procfs::stub`); §3 añade las diferencias datadas de `MonitorError`, señal inválida y `nix`; §5.2 actualizada con tests reales; validación cruzada Windows en §8 |
| 2026-12-31 | Estado tras 0.1.5 | `config` implementado en la rama `feature/config-keymap` (`config/mod.rs`, `config/file.rs` y `config.example.json`): deps `serde 1.0.230`, `serde_json 1.0.158`, `directories 6.0.0` y feature `fs` de `nix` para el test de FIFO; 47 tests `config::` (30 `config::tests` + 17 `config::file::tests`, total 122); §3 añade las diferencias datadas de lectura sin symlinks (`symlink_metadata`), tests con ruta inyectada en lugar de `set_var`, tipos/`USAGE`/entorno y deps; §5.1/§5.2/§6.2/§8 actualizadas; validación filtrada y cruzada Windows en §8 |
| 2026-12-31 | Estado tras 0.1.6 | `keymap` implementado en la rama `feature/config-keymap` (`keymap/mod.rs`, `keymap/parse.rs`) sin dependencias nuevas: `Scope`/`Action` enums, `Registry` (`apply`, `match_key`, getters), parser canónico con `is_printable` sobre `unicode-general-category` y `KeymapError`; 11 tests `keymap::` (8 portados + 3 nuevos, total 133); §3 añade las diferencias datadas de enums/`match_key`/`KeymapError`/`is_printable`; §2.1/§2.4/§5.1/§5.2/§6.2/§8 actualizadas; validación filtrada y cruzada Windows en §8 |
| 2026-12-31 | Estado tras 0.1.7 | `theme` y `view` implementados en la rama `feature/iced-ui` (base `63c0e6c`): catálogo/tokens exactos con `Tokens::apply` puro y `readable` AA, geometría pura en celdas lógicas equivalente a `app/layout.go`, shell estática Iced renderizable con `iced_test` (sin ventana real ni datos de host) y `docs/ui-spec.md`; deps `iced 0.14.0` (feature `tokio`), `iced_test 0.14.0` (dev) y `portview-core` por path interno; 6 tests `theme::` + 7 `view::` (13 nuevos, total 146); §3 añade tokens/readable, `view`/shell estática y dependencia interna; §2.1/§2.4/§5.1/§5.2/§6.2/§8/§9 actualizadas; validación filtrada en §8 |
| 2026-12-31 | Estado tras 0.1.8 | En la rama `feature/iced-ui` sobre `5715b9e` se implementan `app.rs` (`App`, `Deps`, `Message`, `Effect`, `update` puro, `update_iced`, `init`, `subscription`), `app/keymap.rs`, `app/tasks.rs` (tareas bloqueantes con watchdog `CancelToken`), `components/porttable` y `components/inspector`, y la shell dinámica en `view.rs` con overlays/toast/divisor; sin dependencias nuevas (`Cargo.toml`/`Cargo.lock` intactos), `main.rs` sigue stub y el modal de confirmación queda para 0.1.9; 33 tests `porttable` + 14 `inspector` + 28 `app::` (75 nuevos, total 221); §3 añade `Effect`/Tasks, `Task::perform`+watchdog, `Option<Arc<dyn MonitorService>>`, `SaveSplit`, ticker por subscription, modal diferido, tests TUI→GUI y runas/fechas sin deps; §2.1/§2.4/§5.1/§5.2/§6.2/§8/§9 actualizadas; validación filtrada en §8 (nota: el subfiltro `inspector` corre 15 por colisión con `app::tests::toggle_inspector_persists`) |
