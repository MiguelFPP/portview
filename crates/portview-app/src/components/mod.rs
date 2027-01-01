//! Componentes de la UI: tabla de puertos y detalle del socket.

pub mod inspector;
pub mod porttable;

/// Dirección de la rueda del ratón.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WheelDirection {
    #[default]
    Up,
    Down,
}
