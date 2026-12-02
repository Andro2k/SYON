//! Páginas de overlay incrustadas en el binario. Las catorce llegan con las tareas 7 y 8 del plan de F6;
//! mientras tanto ninguna ruta de página existe y el servidor responde `404`.

/// Texto de la página de una ruta (`rewards`, `chat`, `music` o `widgets/<slug>`), si existe.
pub(crate) fn lookup(_route: &str) -> Option<&'static str> {
    None
}
