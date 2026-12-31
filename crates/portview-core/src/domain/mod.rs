//! Dominio puro de portview: sockets, procesos, snapshots y errores.

pub mod errors;
pub mod limits;
pub mod process;
pub mod snapshot;
pub mod socket;

pub use errors::Error;
pub use process::{Process, ProcessRef, Signal};
pub use snapshot::{Counts, Snapshot};
pub use socket::{Endpoint, Protocol, Scope, Socket, SocketState};
