//! Dónde queda cada widget de una pantalla con rejilla, para recuperarlo al volver a abrir SYON.

use std::{error::Error, fmt};

/// Sitio y tamaño de un widget, en celdas de la rejilla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetPlacement {
    /// Identificador del widget dentro de su pantalla.
    pub id: String,
    /// Primera columna, desde 0.
    pub col: usize,
    /// Primera fila, desde 0.
    pub row: usize,
    /// Columnas que ocupa.
    pub col_span: usize,
    /// Filas que ocupa.
    pub row_span: usize,
}

/// No se pudo leer o guardar una disposición.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetLayoutError(pub String);

impl fmt::Display for WidgetLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for WidgetLayoutError {}

/// Almacén de disposiciones, una por pantalla.
pub trait WidgetLayoutStore: Send + Sync {
    /// La disposición guardada de `screen`; vacía si no hay ninguna.
    fn load(&self, screen: &str) -> Result<Vec<WidgetPlacement>, WidgetLayoutError>;

    /// Sustituye la disposición de `screen`. Una lista vacía la olvida.
    fn save(&self, screen: &str, widgets: &[WidgetPlacement]) -> Result<(), WidgetLayoutError>;
}
