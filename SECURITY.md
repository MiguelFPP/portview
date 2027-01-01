# Política de seguridad

## Reportar una vulnerabilidad

Reporta las vulnerabilidades sospechosas en privado mediante las
[security advisories](https://github.com/MiguelFPP/portview/security/advisories/new)
de GitHub, no en un issue público.

Incluye la versión afectada (`portview --version`), una descripción del problema
y, cuando sea posible, una reproducción mínima. Recibirás una respuesta inicial
cuando el reporte sea triageado.

## Versiones soportadas

| Versión | Soportada |
| :--- | :--- |
| 0.1.x (en desarrollo) | Sí |
| anteriores | No |

Todavía no hay releases publicadas. Solo la última línea de release recibirá
correcciones de seguridad en cuanto exista; mientras tanto, el objetivo es la
rama `develop` y la versión `0.1.0` en desarrollo.

## Alcance: terminar procesos es la funcionalidad

`portview` porta la funcionalidad de `tui-port`: enviar `SIGKILL` y `SIGTERM`
al proceso dueño del socket seleccionado. **Eso es intencionado** y no es una
vulnerabilidad por sí mismo. Desde la interfaz, además, la señal siempre exige
confirmación explícita en un modal.

Lo que sí es materia de seguridad es todo lo que pueda ampliar ese poder o
saltarse las guardas:

- Que una señal alcance un proceso distinto del dueño del socket seleccionado,
  incluido un PID reciclado entre el snapshot y la acción del usuario.
- Que se pueda enviar una señal sin selección, con un `pid` inventado, sin
  identidad de instancia verificada o a un proceso protegido (`pid <= 0`,
  `pid 1`, el propio pid).
- Que una lectura de `/proc` sin límites permita agotar memoria o bloquear la
  interfaz.
- Que una secuencia de control elegida por un proceso llegue a la interfaz, a
  los logs o a `stderr` a través de su nombre, usuario o línea de comandos.
- Que un archivo de configuración hostil (FIFO, dispositivo, symlink, tamaño
  ilimitado) bloquee o agote memoria.

## Guardas implementadas

Todas las guardas siguientes están implementadas y cubiertas por la suite de
tests (`make test`):

- **Confirmación explícita:** `x` (`SIGKILL`), `t` (`SIGTERM`) y los botones
  contextuales del detalle abren el modal `confirmar señal`; el foco inicial está
  en `cancelar` y cancelar no emite ningún comando. El modal bloquea teclado,
  clics y rueda del fondo salvo `ctrl+c`, que sale siempre.
- **Revalidación de identidad:** al confirmar se revalida `ProcessRef`
  (`pid` + `start_ticks`) y `socket_id` contra el prompt mostrado inmediatamente
  antes de enviar la señal. El adaptador Linux relee `/proc/<pid>/stat` antes de
  la syscall y, si el `starttime` no coincide, devuelve `ErrProcessChanged`; la
  UI no llama al puerto y muestra `error: el proceso cambió; refresca la tabla`.
- **Rechazos previos al kernel:** `pid <= 0` (o señal desconocida) →
  `ErrInvalidArgument`; `pid == 1` o `pid == self` → `ErrProcessProtected`;
  `start_ticks == 0` → `ErrProcessChanged`. La UI aplica las mismas guardas
  antes de abrir el modal: socket con dueño atribuido, `pid > 1` y distinto del
  propio, `start_ticks != 0`.
- **Sin shell ni `kill(1)`:** la señal se envía con `nix::sys::signal::kill` y
  el número de señal mapeado en el dominio; no se invocan comandos externos.
  La identidad viaja siempre como `ProcessRef`, nunca como PID suelto.
- **Sin señales concurrentes:** mientras hay una señal en curso (`writing`) se
  rechaza una segunda y se muestra `enviando señal…`.
- **Límites exactos:** `MAX_SOCKETS` 8192, `MAX_PROCESSES` 8192,
  `MAX_FD_LINKS_PER_PROCESS` 4096, `MAX_CMDLINE_BYTES` 4096,
  `MAX_PROCESS_NAME_BYTES` 256, `MAX_USER_LOOKUPS` 512 (además de las tablas
  `/proc/net` a 4 MiB, `status` a 64 KiB y `stat` a 8 KiB). `read_capped` lee
  como máximo `límite + 1` bytes, devuelve el corte y un flag, y
  `Snapshot.truncated` se propaga cuando se cortan tablas o se alcanzan los
  topes.
- **Saneamiento:** `textsafe::sanitize` neutraliza controles C0/C1, formato
  Unicode/bidi y separadores de línea (`\t` → 4 espacios; el resto de
  imprimibles se preserva; idempotente). Se aplica a nombres y usuarios,
  cmdline, filtro mostrado, rutas y valores de configuración, errores, toasts,
  contenido del modal y errores de la CLI en `stderr`.
- **Configuración acotada:** solo se acepta un archivo regular de hasta 1 MiB;
  se rechazan symlinks, FIFOs y dispositivos (`symlink_metadata`), campos
  desconocidos, datos extra y `split_width` negativo. La escritura es atómica
  (temporal en el directorio destino + `rename`), con permisos `0600` y
  directorios `0750`; no sigue symlinks y no sobrescribe un archivo inválido.
- **Sin red y sin telemetría:** no abre conexiones de red y no escribe fuera de
  la ruta de configuración resuelta. Los únicos datos personales que toca son
  los que ya están en `/proc` (pid, usuario, línea de comandos) y solo los
  muestra en pantalla.
- **Sin `unsafe` propio:** el código de `crates/` no usa `unsafe`; las
  dependencias que lo necesiten quedan fijadas en `Cargo.lock`.
- **Solo Linux con `nix`:** la dependencia `nix 0.32.0` se declara bajo
  `cfg(target_os = "linux")`; en macOS, Windows y otros sistemas el proyecto
  compila con `UnsupportedService`, que devuelve `ErrUnsupported` en `snapshot`
  y `kill`.

## El binario no necesita root

`portview` arranca sin privilegios. Lo que cambia es cuánto puede atribuir:
leer `/proc/<pid>/fd` para resolver el inode de un socket solo está permitido
para procesos propios, así que sin privilegios el resto de filas quedan con `?`
en `PROCESO` y `-` en `RSS`.

Con root, o con la capacidad `CAP_SYS_PTRACE`, se atribuyen todos los procesos
del sistema. Es la misma comprobación de acceso que usa `ptrace`.

> **Advertencia:** ejecutar la aplicación con `sudo` da a un programa
> interactivo acceso de lectura a los descriptores de todos los procesos y
> capacidad de terminarlos. Úsalo solo en máquinas propias y con el binario
> compilado desde una fuente verificada.

## Pruebas y CI

- El CI (job `test` en push y PR a `main` y `develop`) ejecuta
  `make fmt-check`, `make lint`, `cargo check --workspace --all-targets --locked`,
  `make test`, `make build`, `cargo build --workspace --release --locked`, un
  smoke CLI con `XDG_CONFIG_HOME` temporal, `cargo check` del stub no Linux para
  `x86_64-pc-windows-gnu` y `make doc` con `RUSTDOCFLAGS="-D warnings"`.
- Los tests de `/proc` construyen montajes falsos en directorios temporales y
  nunca leen el `/proc` del host; los de UI usan un monitor falso. Los tests de
  config y CLI inyectan la ruta y el entorno en lugar de mutar variables de
  entorno o leer `$HOME`/XDG reales. La base verificada es de 257 tests unitarios
  (134 en `portview-core` + 123 en `portview-app`; 0.1.10 añadió 1 test de
  hardening H1 en `security_tests`, que pasa de 9 a 10); el gate final de la
  fase se ejecutó el 2027-01-01 con 257 tests verdes y se registra en
  `docs/parity-contract.md` §8.
- El fuzzing es **manual y fuera de CI**: el workspace separado `fuzz/` usa
  `libfuzzer-sys 0.4.13` con 7 targets y 43 seeds iniciales (`parse_net_file`,
  `parse_status`, `parse_cmdline`, `parse_start_time`, `parse_boot_time`,
  `decode_config_file`, `sanitize`) y se ejecuta con toolchain nightly y
  `cargo-fuzz`:

  ```bash
  export PATH="$HOME/.cargo/bin:$PATH"
  cargo +nightly fuzz run <target> fuzz/corpus/<target> -- -max_total_time=10
  ```

  El smoke manual acotado de los 7 targets se ejecutó sin crashes (registro en
  `docs/parity-contract.md` §8); no se publican cifras de fuzz en este documento
  y `fuzz/` no forma parte del gate ni del CI.

## Historial de avisos

| Fecha | Aviso | Severidad | Versión corregida |
| :--- | :--- | :--- | :--- |
| — | Sin avisos registrados todavía | — | — |

## Actualizaciones de dependencias

Las dependencias se fijan en `Cargo.toml`/`Cargo.lock` y se actualizan por el
flujo de revisión. Reporta una dependencia vulnerable igual que cualquier otro
hallazgo.
