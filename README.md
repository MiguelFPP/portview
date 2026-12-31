# portview

Port en **Rust** de [`tui-port`](https://github.com/MiguelFPP/tui-port) con una
interfaz gráfica de escritorio. La pregunta que responde es la misma: "¿quién
tiene este puerto?". Cada fila es un socket del kernel, la columna de proceso es
su dueño y el detalle concentra el resto (usuario, ppid, RSS, hilos, hora de
arranque, cmdline y todos los puertos del proceso). Desde la interfaz se podrá
terminar el proceso con las mismas guardas de seguridad de `tui-port`.

Estado actual: **scaffold inicial (pre-alpha)**. Todavía no está implementada la
GUI ni la lectura de `/proc`; el binario solo imprime su versión. Esta etapa
deja la base del proyecto, la documentación pública, las ramas y el CI básico.

## Por qué

`htop` ordena por CPU y memoria; los puertos quedan escondidos en `ss`, `lsof`,
`netstat` o `fuser`. `tui-port` resuelve eso en la terminal; `portview` lleva la
misma unidad de trabajo —el socket— a una ventana de escritorio, manteniendo la
atribución al proceso dueño y las señales verificadas.

## Alcance del port

Pendiente de implementar, portando las reglas de `tui-port`:

- **Tabla de puertos:** una fila por socket con `PROTO`, `ENDPOINT`, `ESTADO`,
  `PROCESO` y `RSS`. El endpoint usa `*` para el comodín y corchetes para IPv6;
  cuando no cabe, se recorta por la izquierda para no perder el puerto.
- **Vistas:** sockets a la escucha, con peer y todos, filtrando el mismo
  snapshot sin volver a leer `/proc`.
- **Orden y filtro en vivo:** por puerto, RSS, proceso y PID; búsqueda por
  puerto, proceso, pid, protocolo, endpoint, estado y usuario, sin distinguir
  mayúsculas.
- **Detalle:** socket (proto, local, remoto, estado, uid, inode), proceso dueño
  (nombre, usuario, ppid, RSS, hilos, inicio con antigüedad y cmdline ajustada) y
  la lista completa de puertos del proceso, con el socket seleccionado marcado.
- **Señales con guardas:** `SIGKILL` y `SIGTERM` rechazan `pid <= 0`, `pid 1` y
  el propio pid, exigen un socket con dueño resuelto y vuelven a comprobar el
  `starttime` del kernel antes de cada señal. La identidad viaja como
  `ProcessRef` (PID + ticks de arranque), no como PID suelto.
- **Salida saneada:** nombres, usuarios, cmdlines, filtros, rutas y errores que
  vienen de `/proc` o de la configuración se neutralizan antes de renderizarse;
  ninguna secuencia de control debe llegar a la terminal ni a la GUI.
- **Refresco de 1 s con guarda de vuelo:** una sola lectura en vuelo; una
  respuesta tardía se descarta y un fallo conserva el último snapshot bueno.
- **Escaneos acotados:** límites para sockets, procesos, descriptores por
  proceso, bytes de `cmdline`/`status` y tamaño de cada tabla de `/proc/net`.
- **Configuración y temas:** catálogo de temas y configuración JSON equivalente
  a la de `tui-port`, con escritura atómica y permisos `0600`.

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

Los sockets sin dueño resuelto se mostrarán con `?` en `PROCESO`, `-` en `RSS` y
un aviso en el detalle explicando cómo resolverlo.

Dentro de un contenedor solo se ve el espacio de nombres de red y de procesos
del contenedor; para uso real conviene ejecutar el binario en el host.

## Plataforma

| Sistema | Estado |
| :--- | :--- |
| Linux | Objetivo del adaptador sobre `/proc` (pendiente de implementar) |
| macOS, Windows y cualquier sistema no Linux | Compilará con un stub que devuelve `ErrUnsupported` (pendiente de implementar) |

## Stack

| Componente | Uso |
| :--- | :--- |
| Rust | Lenguaje del port (edición 2024, `rust-version` en `Cargo.toml`) |
| GUI de escritorio | Por definir al iniciar la implementación |
| GitHub Actions | CI básico: formato, clippy y tests |

## Estructura del proyecto

```text
portview/
├── .github/workflows/ci.yml   # CI en push y PR a main y develop
├── crates/
│   ├── portview-core/         # dominio puro y saneamiento de texto
│   └── portview-app/          # stub del binario `portview`
├── Makefile                   # targets oficiales (fmt, lint, test, build, doc)
├── Cargo.toml                 # metadatos del workspace
├── LICENSE
├── README.md
└── SECURITY.md
```

El dominio (`socket`, `process`, `snapshot`, `errors`, `limits`) y `textsafe`
ya viven en `portview-core`; el puerto de monitor, el adaptador `/proc` y la
capa gráfica se añadirán en fases posteriores, manteniendo la separación
hexagonal del proyecto original.

## Requisitos

- Para desarrollar: Rust estable con soporte para la edición 2024.
- Para ejecutar: todavía no hay binario funcional ni releases publicadas.

## Uso actual

```bash
cargo run
```

El stub imprime `portview 0.1.0` y termina; no abre ventana ni lee `/proc`.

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

`CARGO` se puede sobrescribir (`make build CARGO=cargo`). Si `cargo` no está en el
`PATH` de la shell no interactiva, exporta primero `PATH="$HOME/.cargo/bin:$PATH"`
(o instala Rust estable con soporte para la edición 2024).

## Ramas, CI y flujo

- `main` es la rama estable y está protegida en GitHub.
- `develop` es la rama de integración y la base de desarrollo.
- El workflow `.github/workflows/ci.yml` corre en cada push y pull request a
  `main` y `develop`; su job `test` es el check requerido para mergear.
- Convención de ramas: `feat/...`, `fix/...`, `chore/...`, `release/vX.Y.Z`,
  `hotfix/...`. Los cambios entran por PR a `develop`; `main` solo recibe PR
  desde `release/*` o `hotfix/*`.
- Commits con [Conventional Commits](https://www.conventionalcommits.org/):
  `feat:`, `fix:`, `docs:`, `chore:`, `test:`, `ci:`.
- Los tags `vX.Y.Z` los crea el mantenedor; el release se definirá más adelante.

## Licencia

MIT. Ver [`LICENSE`](LICENSE). Copyright (c) 2026 Miguel Perdomo.
