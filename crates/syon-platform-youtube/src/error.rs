use std::{error::Error, fmt};

/// Fallo al leer el chat.
#[derive(Debug)]
pub enum ChatError {
    /// El texto no es un enlace ni un identificador de vídeo.
    InvalidVideo,
    /// Fallo de red.
    Network(String),
    /// YouTube respondió con un código de error.
    Status(u16),
    /// La respuesta supera el tamaño admitido.
    TooLarge,
    /// El vídeo no tiene un chat en directo abierto.
    NoChat,
    /// El chat terminó.
    Ended,
    /// La respuesta no tiene la forma esperada: probablemente YouTube la cambió.
    Unexpected(&'static str),
}

impl fmt::Display for ChatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVideo => f.write_str("no es un enlace ni un identificador de vídeo"),
            Self::Network(detail) => write!(f, "no se pudo hablar con YouTube: {detail}"),
            Self::Status(status) => write!(f, "YouTube respondió {status}"),
            Self::TooLarge => f.write_str("la respuesta de YouTube es demasiado grande"),
            Self::NoChat => f.write_str("el vídeo no tiene un chat en directo abierto"),
            Self::Ended => f.write_str("el chat terminó"),
            Self::Unexpected(what) => write!(f, "respuesta inesperada de YouTube: {what}"),
        }
    }
}

impl Error for ChatError {}
