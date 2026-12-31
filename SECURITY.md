# Política de seguridad

## Reportar una vulnerabilidad

Reporta las vulnerabilidades sospechosas en privado mediante las
[security advisories](https://github.com/MiguelFPP/portview/security/advisories/new)
de GitHub, no en un issue público.

Incluye la versión afectada (`portview --version` cuando exista un binario), una
descripción del problema y, cuando sea posible, una reproducción mínima.
Recibirás una respuesta inicial cuando el reporte sea triageado.

## Versiones soportadas

| Versión | Soportada |
| :--- | :--- |
| 0.1.x (en desarrollo) | Sí |
| anteriores | No |

Todavía no hay releases publicadas. Solo la última línea de release recibirá
correcciones de seguridad en cuanto exista; mientras tanto, el objetivo es la
rama `develop`.

## Alcance: terminar procesos es la funcionalidad

`portview` portará la funcionalidad de `tui-port`: enviar `SIGKILL` y `SIGTERM`
al proceso dueño del socket seleccionado. **Eso es intencionado** y no es una
vulnerabilidad por sí mismo.

Lo que sí es materia de seguridad es todo lo que puede ampliar ese poder o
saltarse las guardas:

- Que una señal alcance un proceso distinto del dueño del socket seleccionado,
  incluido un PID reciclado entre el snapshot y la acción del usuario.
- Que se pueda enviar una señal sin selección, con un `pid` inventado, sin
  identidad de instancia verificada o a un proceso protegido (`pid <= 0`,
  `pid 1`, el propio pid).
- Que una lectura de `/proc` sin límites permita agotar memoria o bloquear la
  interfaz.
- Que una secuencia de control elegida por un proceso llegue a la terminal, a
  los logs o a la GUI a través de su nombre, usuario o línea de comandos.
- Que un archivo de configuración hostil (FIFO, dispositivo, symlink, tamaño
  ilimitado) bloquee o agote memoria.

## Estado de las guardas

El repositorio está en scaffold inicial (pre-alpha): la GUI y el adaptador
`/proc` aún no están implementados. Las guardas son **compromisos de diseño del
port**, copiados de `tui-port`, y deberán aplicarse antes de la primera
funcionalidad:

- Las señales pasan por el puerto del monitor con un `ProcessRef` (PID +
  `starttime` del kernel); antes de llamar a `kill` se relee
  `/proc/<pid>/stat` y si el `starttime` no coincide se rechaza con
  `ErrProcessChanged`.
- Se rechazan `pid <= 0`, `pid 1` y el propio pid antes de llegar al kernel.
- La tabla no intenta la señal cuando el socket no tiene dueño resuelto ni
  cuando el proceso no tiene identidad verificada.
- No se invocan comandos de shell ni `kill(1)`; la señal se envía por la API
  del sistema con el número de señal mapeado en dominio.
- Todo lo que se lee de `/proc` está acotado en número de sockets, procesos,
  descriptores por proceso y bytes de `status`/`stat`/`cmdline` y de cada tabla
  de red.
- Todo texto derivado de `/proc` o de la configuración se neutraliza (controles
  C0/C1, formato Unicode/bidi, separadores de línea) antes de renderizarse.
- La configuración solo se acepta si es un archivo regular, con lectura acotada
  a 1 MiB, directorio `0750` y escritura atómica con permisos `0600`.

## El binario no necesita root

`portview` arrancará sin privilegios. Lo que cambia es cuánto puede atribuir:
leer `/proc/<pid>/fd` para resolver el inode de un socket solo está permitido
para procesos propios, así que sin privilegios el resto de filas quedan con `?`
en `PROCESO` y `-` en `RSS`.

Con root, o con la capacidad `CAP_SYS_PTRACE`, se atribuyen todos los procesos
del sistema. Es la misma comprobación de acceso que usa `ptrace`.

> **Advertencia:** ejecutar la aplicación con `sudo` da a un programa
> interactivo acceso de lectura a los descriptores de todos los procesos y
> capacidad de terminarlos. Úsalo solo en máquinas propias y con el binario
> descargado de una fuente verificada.

## Sin red y sin telemetría

`portview` no abrirá conexiones de red, no enviará telemetría y no escribirá
fuera de la ruta de configuración resuelta. Los únicos datos personales que
toca son los que ya están en `/proc` (pid, usuario, línea de comandos) y solo
los muestra en pantalla.

## Pruebas y CI

El CI ejecuta `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D
warnings` y `cargo test --all-targets` dentro del job `test`. Los tests de
`/proc` construirán montajes falsos en directorios temporales y nunca leerán el
`/proc` del host; los de UI usarán un monitor falso. El fuzzing de los parsers
y el análisis de dependencias se añadirán cuando exista código que los consuma.

## Historial de avisos

| Fecha | Aviso | Severidad | Versión corregida |
| :--- | :--- | :--- | :--- |
| — | Sin avisos registrados todavía | — | — |

## Actualizaciones de dependencias

Las dependencias se fijan en `Cargo.toml`/`Cargo.lock` y se actualizan por el
flujo de revisión. Reporta una dependencia vulnerable igual que cualquier otro
hallazgo.
