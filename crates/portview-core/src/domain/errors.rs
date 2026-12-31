/// Errores de dominio que los adaptadores traducen; la cancelación usa su
/// propio error, nunca `Unavailable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("argumento inválido")]
    InvalidArgument,
    #[error("no encontrado")]
    NotFound,
    #[error("permiso denegado")]
    PermissionDenied,
    #[error("monitor no disponible")]
    Unavailable,
    #[error("sistema no soportado")]
    Unsupported,
    #[error("proceso protegido")]
    ProcessProtected,
    #[error("el proceso cambió")]
    ProcessChanged,
    #[error("demasiados elementos")]
    TooLarge,
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn display_messages() {
        let cases = [
            (Error::InvalidArgument, "argumento inválido"),
            (Error::NotFound, "no encontrado"),
            (Error::PermissionDenied, "permiso denegado"),
            (Error::Unavailable, "monitor no disponible"),
            (Error::Unsupported, "sistema no soportado"),
            (Error::ProcessProtected, "proceso protegido"),
            (Error::ProcessChanged, "el proceso cambió"),
            (Error::TooLarge, "demasiados elementos"),
        ];
        for (error, want) in cases {
            assert_eq!(error.to_string(), want);
        }
    }
}
