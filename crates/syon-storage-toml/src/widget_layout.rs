//! Adaptador de [`WidgetLayoutStore`]: un archivo TOML por pantalla en una carpeta.

use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};
use syon_app::{WidgetLayoutError, WidgetLayoutStore, WidgetPlacement};

/// Guarda cada disposición en `<carpeta>/<pantalla>.toml`.
#[derive(Debug, Clone)]
pub struct TomlWidgetLayoutStore {
    dir: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
struct LayoutFile {
    #[serde(default)]
    widget: Vec<Placement>,
}

#[derive(Serialize, Deserialize)]
struct Placement {
    id: String,
    col: usize,
    row: usize,
    col_span: usize,
    row_span: usize,
}

impl TomlWidgetLayoutStore {
    /// Usa `dir`, que se crea al guardar por primera vez.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self, screen: &str) -> Result<PathBuf, WidgetLayoutError> {
        // El nombre forma parte de la ruta: solo letras, para que no salga de la carpeta.
        if screen.is_empty() || !screen.bytes().all(|byte| byte.is_ascii_lowercase()) {
            return Err(WidgetLayoutError(format!("pantalla no válida: {screen}")));
        }
        Ok(self.dir.join(format!("{screen}.toml")))
    }
}

fn io_error(error: io::Error) -> WidgetLayoutError {
    WidgetLayoutError(format!("no se pudo acceder a la disposición: {error}"))
}

impl WidgetLayoutStore for TomlWidgetLayoutStore {
    fn load(&self, screen: &str) -> Result<Vec<WidgetPlacement>, WidgetLayoutError> {
        let text = match fs::read_to_string(self.path(screen)?) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io_error(error)),
        };
        let file: LayoutFile = toml::from_str(&text)
            .map_err(|error| WidgetLayoutError(format!("disposición ilegible: {error}")))?;
        Ok(file
            .widget
            .into_iter()
            .map(|widget| WidgetPlacement {
                id: widget.id,
                col: widget.col,
                row: widget.row,
                col_span: widget.col_span,
                row_span: widget.row_span,
            })
            .collect())
    }

    fn save(&self, screen: &str, widgets: &[WidgetPlacement]) -> Result<(), WidgetLayoutError> {
        let path = self.path(screen)?;
        if widgets.is_empty() {
            return match fs::remove_file(path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(io_error(error)),
                _ => Ok(()),
            };
        }
        let file = LayoutFile {
            widget: widgets
                .iter()
                .map(|widget| Placement {
                    id: widget.id.clone(),
                    col: widget.col,
                    row: widget.row,
                    col_span: widget.col_span,
                    row_span: widget.row_span,
                })
                .collect(),
        };
        let text = toml::to_string(&file)
            .map_err(|error| WidgetLayoutError(format!("no se pudo escribir: {error}")))?;
        fs::create_dir_all(&self.dir).map_err(io_error)?;
        // Temporal y renombrado: un corte a medias no deja el archivo roto.
        let temp = path.with_extension("toml.tmp");
        fs::write(&temp, text)
            .and_then(|()| fs::rename(&temp, &path))
            .map_err(io_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_recupera_y_olvida_cada_pantalla_por_separado() {
        let dir = std::env::temp_dir().join(format!("syon-layouts-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = TomlWidgetLayoutStore::new(&dir);
        let widgets = vec![WidgetPlacement {
            id: "queue".to_owned(),
            col: 8,
            row: 0,
            col_span: 4,
            row_span: 16,
        }];

        assert!(store.load("music").unwrap().is_empty());
        store.save("music", &widgets).unwrap();
        assert_eq!(store.load("music").unwrap(), widgets);
        assert!(store.load("dashboard").unwrap().is_empty());
        store.save("music", &[]).unwrap();
        assert!(store.load("music").unwrap().is_empty());
        store.save("music", &[]).unwrap();
        assert!(store.load("../fuera").is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
