//! Alta, edición y baja de las asociaciones recompensa → medio (diseño 008, sección 8, y diseño 016, sección 2).
//!
//! Son las reglas que antes vivían solo en `syon rewards add|edit|remove`. Quien las usa (el binario y la interfaz)
//! solo les pasa datos y cuenta el resultado a su manera; ninguno repite la validación ni la carga del almacén.
//! Cada función lee el almacén, cambia lo pedido y lo guarda entero, así que si algo falla antes de guardar el
//! contenido anterior queda como estaba.

use crate::{
    MediaKind, RewardBook, RewardDisplay, RewardError, RewardKey, RewardMapping, RewardPosition,
    RewardReplaceError, RewardStore, RewardStoreError,
};
use std::{fmt, io, path::PathBuf, time::Duration};
use syon_domain::Platform;

/// Qué hacer con la duración de una imagen al editar una asociación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationChange {
    /// Dejar la que tiene.
    Keep,
    /// Poner esta.
    Set(Duration),
    /// Quitarla: se usa la de por defecto.
    Clear,
}

/// Una asociación nueva. Lo que no se indica toma el valor por defecto de [`RewardDisplay`].
#[derive(Debug, Clone, PartialEq)]
pub struct NewMapping {
    /// Plataforma de la recompensa.
    pub platform: Platform,
    /// Título de la recompensa tal como lo ve quien canjea.
    pub title: String,
    /// Archivo del medio. Una ruta relativa se completa con la carpeta actual.
    pub media: PathBuf,
    /// Volumen, de 0.0 a 1.0.
    pub volume: Option<f32>,
    /// Escala del medio.
    pub scale: Option<f32>,
    /// Posición en el overlay.
    pub position: Option<RewardPosition>,
    /// Cuánto se muestra una imagen.
    pub duration: Option<Duration>,
}

/// Un cambio sobre una asociación que ya existe. Lo que no se indica se queda como está.
#[derive(Debug, Clone, PartialEq)]
pub struct MappingEdit {
    /// Plataforma de la recompensa.
    pub platform: Platform,
    /// Título con el que se la nombra hoy.
    pub title: String,
    /// Título nuevo.
    pub rename: Option<String>,
    /// Medio nuevo. Una ruta relativa se completa con la carpeta actual.
    pub media: Option<PathBuf>,
    /// Volumen nuevo.
    pub volume: Option<f32>,
    /// Escala nueva.
    pub scale: Option<f32>,
    /// Posición nueva.
    pub position: Option<RewardPosition>,
    /// Qué hacer con la duración.
    pub duration: DurationChange,
}

/// Algo que el resultado quiere que se sepa y que no impidió guardar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminNote {
    /// El archivo no existe ahora mismo: el canje no mostrará nada hasta que exista.
    MediaMissing,
    /// Se quitó la duración porque el medio nuevo no es una imagen.
    DurationDropped,
}

/// Resultado de [`add_mapping`].
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    /// La asociación guardada.
    pub mapping: RewardMapping,
    /// `true` si sustituyó la que ya había para esa recompensa.
    pub replaced: bool,
    /// Avisos que no impidieron guardar.
    pub notes: Vec<AdminNote>,
}

/// Resultado de [`edit_mapping`].
#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    /// Cómo era antes.
    pub before: RewardMapping,
    /// Cómo quedó.
    pub after: RewardMapping,
    /// Avisos que no impidieron guardar.
    pub notes: Vec<AdminNote>,
}

/// Por qué no se pudo cambiar el almacén. Nunca se guardó nada.
#[derive(Debug)]
pub enum AdminError {
    /// El título de la recompensa no vale.
    Key(RewardError),
    /// Los datos de la asociación no valen.
    Invalid(RewardError),
    /// No se pudo resolver la ruta del archivo.
    Path(io::Error),
    /// No se pudo leer el almacén.
    Unreadable(RewardStoreError),
    /// Guardar perdería asociaciones que `load` descartó por inválidas o repetidas, porque guardar sustituye todo
    /// el contenido.
    WouldLose {
        /// Qué asociaciones inválidas se descartaron y por qué.
        warnings: Vec<String>,
        /// Claves que estaban repetidas.
        repeated: Vec<RewardKey>,
    },
    /// No hay asociación para esa recompensa.
    NotFound(RewardKey),
    /// No se pudo sustituir la asociación (el título nuevo ya es el de otra).
    Replace(RewardReplaceError),
    /// No se pudo guardar.
    Save(RewardStoreError),
}

impl AdminError {
    /// Cuántas asociaciones se perderían, si este error es [`AdminError::WouldLose`].
    pub fn lost(&self) -> usize {
        match self {
            Self::WouldLose { warnings, repeated } => warnings.len() + repeated.len(),
            _ => 0,
        }
    }
}

impl fmt::Display for AdminError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(error) | Self::Invalid(error) => error.fmt(f),
            Self::Path(error) => write!(f, "no se pudo resolver la ruta del archivo: {error}"),
            Self::Unreadable(error) => write!(f, "no se pudieron leer las recompensas: {error}"),
            Self::WouldLose { .. } => write!(
                f,
                "no se modificó nada: guardar perdería {} asociaciones inválidas o repetidas; corrígelas o \
                 bórralas en la tabla reward_mappings de syon.sqlite3 y vuelve a intentarlo",
                self.lost()
            ),
            Self::NotFound(key) => write!(
                f,
                "no hay ninguna asociación para «{}» de esa plataforma",
                key.title()
            ),
            Self::Replace(error) => error.fmt(f),
            Self::Save(error) => write!(f, "no se pudieron guardar las recompensas: {error}"),
        }
    }
}

impl std::error::Error for AdminError {}

/// Lee las asociaciones para modificarlas. Falla, y por tanto no se guarda, si el almacén no se puede leer o si
/// guardar haría perder asociaciones inválidas o repetidas que `load` descartó.
pub fn load_editable(store: &dyn RewardStore) -> Result<RewardBook, AdminError> {
    let load = store.load().map_err(AdminError::Unreadable)?;
    let (book, repeated) = RewardBook::from_mappings(load.mappings);
    if load.warnings.is_empty() && repeated.is_empty() {
        Ok(book)
    } else {
        Err(AdminError::WouldLose {
            warnings: load.warnings,
            repeated,
        })
    }
}

/// Crea la asociación de una recompensa, o sustituye entera la que ya tenía (lo que no se indica vuelve al valor
/// por defecto; para cambiar solo una parte, [`edit_mapping`]).
pub fn add_mapping(store: &dyn RewardStore, new: NewMapping) -> Result<Added, AdminError> {
    let key = RewardKey::new(new.platform, &new.title).map_err(AdminError::Key)?;
    // Una ruta relativa dependería de la carpeta desde la que se lance el programa.
    let media = std::path::absolute(&new.media).map_err(AdminError::Path)?;
    let mut display = RewardDisplay::default();
    if let Some(volume) = new.volume {
        display.volume = volume;
    }
    if let Some(scale) = new.scale {
        display.scale = scale;
    }
    if let Some(position) = new.position {
        display.position = position;
    }
    display.duration = new.duration;
    let mapping = RewardMapping::new(key, media, display).map_err(AdminError::Invalid)?;
    let mut book = load_editable(store)?;
    let mut notes = Vec::new();
    if !mapping.media().is_file() {
        notes.push(AdminNote::MediaMissing);
    }
    let replaced = book.upsert(mapping.clone());
    store.save(book.mappings()).map_err(AdminError::Save)?;
    Ok(Added {
        mapping,
        replaced,
        notes,
    })
}

/// Cambia solo lo indicado de una asociación que ya existe y deja el resto como estaba.
pub fn edit_mapping(store: &dyn RewardStore, edit: MappingEdit) -> Result<Edited, AdminError> {
    let key = RewardKey::new(edit.platform, &edit.title).map_err(AdminError::Key)?;
    // Sin `rename` la asociación conserva su título tal como se guardó, aunque se la nombre con otras mayúsculas.
    let renamed = match &edit.rename {
        Some(title) => Some(RewardKey::new(edit.platform, title).map_err(AdminError::Key)?),
        None => None,
    };
    let mut book = load_editable(store)?;
    let before = book
        .find(&key)
        .cloned()
        .ok_or_else(|| AdminError::NotFound(key.clone()))?;
    let new_key = renamed.unwrap_or_else(|| before.key().clone());
    let media = match &edit.media {
        Some(media) => std::path::absolute(media).map_err(AdminError::Path)?,
        None => before.media().to_path_buf(),
    };
    let mut display = before.display();
    if let Some(volume) = edit.volume {
        display.volume = volume;
    }
    if let Some(scale) = edit.scale {
        display.scale = scale;
    }
    if let Some(position) = edit.position {
        display.position = position;
    }
    match edit.duration {
        DurationChange::Keep => {}
        DurationChange::Set(duration) => display.duration = Some(duration),
        DurationChange::Clear => display.duration = None,
    }
    let mut notes = Vec::new();
    // La duración solo vale para imágenes: si el medio nuevo no lo es, se quita en lugar de fallar, y se avisa.
    if edit.media.is_some()
        && edit.duration == DurationChange::Keep
        && display.duration.is_some()
        && MediaKind::from_path(&media) != Some(MediaKind::Image)
    {
        display.duration = None;
        notes.push(AdminNote::DurationDropped);
    }
    let after = RewardMapping::new(new_key, media, display).map_err(AdminError::Invalid)?;
    if edit.media.is_some() && !after.media().is_file() {
        notes.push(AdminNote::MediaMissing);
    }
    book.replace(&key, after.clone())
        .map_err(AdminError::Replace)?;
    store.save(book.mappings()).map_err(AdminError::Save)?;
    Ok(Edited {
        before,
        after,
        notes,
    })
}

/// Quita la asociación de una recompensa y devuelve cómo era.
pub fn remove_mapping(
    store: &dyn RewardStore,
    platform: Platform,
    title: &str,
) -> Result<RewardMapping, AdminError> {
    let key = RewardKey::new(platform, title).map_err(AdminError::Key)?;
    let mut book = load_editable(store)?;
    let existing = book
        .find(&key)
        .cloned()
        .ok_or(AdminError::NotFound(key.clone()))?;
    book.remove(&key);
    store.save(book.mappings()).map_err(AdminError::Save)?;
    Ok(existing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RewardsLoad;
    use std::{
        fs,
        sync::{
            Mutex,
            atomic::{AtomicUsize, Ordering},
        },
    };

    /// Almacén en memoria que cuenta las escrituras.
    #[derive(Default)]
    struct MemoryStore {
        mappings: Mutex<Vec<RewardMapping>>,
        warnings: Vec<String>,
        unreadable: bool,
        saves: AtomicUsize,
    }

    impl RewardStore for MemoryStore {
        fn load(&self) -> Result<RewardsLoad, RewardStoreError> {
            if self.unreadable {
                return Err(RewardStoreError::Invalid {
                    path: PathBuf::from("/datos/syon.sqlite3"),
                    detail: "ilegible".to_owned(),
                });
            }
            Ok(RewardsLoad {
                mappings: self.mappings.lock().unwrap().clone(),
                warnings: self.warnings.clone(),
            })
        }

        fn save(&self, mappings: &[RewardMapping]) -> Result<(), RewardStoreError> {
            self.saves.fetch_add(1, Ordering::SeqCst);
            *self.mappings.lock().unwrap() = mappings.to_vec();
            Ok(())
        }
    }

    fn saves(store: &MemoryStore) -> usize {
        store.saves.load(Ordering::SeqCst)
    }

    fn media_file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("syon-app-reward-admin-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(name);
        fs::write(&file, b"x").unwrap();
        file
    }

    fn new_mapping(platform: Platform, title: &str, media: &std::path::Path) -> NewMapping {
        NewMapping {
            platform,
            title: title.to_owned(),
            media: media.to_path_buf(),
            volume: None,
            scale: None,
            position: None,
            duration: None,
        }
    }

    fn edit(platform: Platform, title: &str) -> MappingEdit {
        MappingEdit {
            platform,
            title: title.to_owned(),
            rename: None,
            media: None,
            volume: None,
            scale: None,
            position: None,
            duration: DurationChange::Keep,
        }
    }

    #[test]
    fn anadir_guarda_con_los_valores_por_defecto_de_lo_que_no_se_indica() {
        let store = MemoryStore::default();
        let file = media_file("baile.mp4");
        let mut new = new_mapping(Platform::Twitch, "  Baile  ", &file);
        new.volume = Some(0.5);
        let added = add_mapping(&store, new).unwrap();
        assert!(!added.replaced && added.notes.is_empty());
        assert_eq!(added.mapping.key().title(), "Baile");
        assert_eq!(added.mapping.display().volume, 0.5);
        assert_eq!(added.mapping.display().scale, 1.0);
        assert_eq!(saves(&store), 1);
        assert_eq!(store.load().unwrap().mappings, [added.mapping]);
    }

    #[test]
    fn anadir_otra_vez_sustituye_entera_la_asociacion() {
        let store = MemoryStore::default();
        let file = media_file("risa.mp4");
        let mut first = new_mapping(Platform::Kick, "Risa", &file);
        first.scale = Some(3.0);
        add_mapping(&store, first).unwrap();
        let again = add_mapping(&store, new_mapping(Platform::Kick, "risa", &file)).unwrap();
        assert!(again.replaced);
        assert_eq!(again.mapping.display().scale, 1.0);
        assert_eq!(store.load().unwrap().mappings.len(), 1);
    }

    #[test]
    fn anadir_avisa_si_el_archivo_no_existe_pero_guarda() {
        let store = MemoryStore::default();
        let missing = std::env::temp_dir().join("syon-app-no-existe.png");
        let added = add_mapping(&store, new_mapping(Platform::Kick, "Foto", &missing)).unwrap();
        assert_eq!(added.notes, [AdminNote::MediaMissing]);
        assert_eq!(saves(&store), 1);
    }

    #[test]
    fn anadir_con_datos_invalidos_no_toca_el_almacen() {
        let store = MemoryStore::default();
        let file = media_file("a.mp4");
        let empty = add_mapping(&store, new_mapping(Platform::Kick, "   ", &file)).unwrap_err();
        assert!(matches!(empty, AdminError::Key(RewardError::EmptyTitle)));
        let mut loud = new_mapping(Platform::Kick, "Alta", &file);
        loud.volume = Some(1.5);
        let loud = add_mapping(&store, loud).unwrap_err();
        assert!(matches!(
            loud,
            AdminError::Invalid(RewardError::InvalidVolume)
        ));
        let text = add_mapping(
            &store,
            new_mapping(Platform::Kick, "Texto", &media_file("a.txt")),
        )
        .unwrap_err();
        assert!(matches!(
            text,
            AdminError::Invalid(RewardError::UnsupportedMedia { .. })
        ));
        assert_eq!(saves(&store), 0);
    }

    #[test]
    fn no_se_guarda_si_se_perderian_asociaciones_descartadas() {
        let store = MemoryStore {
            warnings: vec!["una asociación sin título".to_owned()],
            ..MemoryStore::default()
        };
        let file = media_file("b.mp4");
        let error = add_mapping(&store, new_mapping(Platform::Kick, "Nueva", &file)).unwrap_err();
        assert_eq!(error.lost(), 1);
        assert!(error.to_string().contains("no se modificó nada"), "{error}");
        assert_eq!(saves(&store), 0);
        let removing = remove_mapping(&store, Platform::Kick, "Nueva").unwrap_err();
        assert!(matches!(removing, AdminError::WouldLose { .. }));
    }

    #[test]
    fn un_almacen_ilegible_no_se_sobrescribe() {
        let store = MemoryStore {
            unreadable: true,
            ..MemoryStore::default()
        };
        let file = media_file("c.mp4");
        let error = add_mapping(&store, new_mapping(Platform::Kick, "X", &file)).unwrap_err();
        assert!(matches!(error, AdminError::Unreadable(_)));
        assert!(error.to_string().contains("ilegible"), "{error}");
        assert_eq!(saves(&store), 0);
    }

    #[test]
    fn editar_cambia_solo_lo_indicado() {
        let store = MemoryStore::default();
        let file = media_file("d.png");
        let mut new = new_mapping(Platform::Twitch, "Risa", &file);
        new.volume = Some(0.4);
        new.duration = Some(Duration::from_secs(5));
        add_mapping(&store, new).unwrap();

        let mut change = edit(Platform::Twitch, "RISA");
        change.scale = Some(2.0);
        let edited = edit_mapping(&store, change).unwrap();
        assert_eq!(edited.before.display().scale, 1.0);
        assert_eq!(edited.after.display().scale, 2.0);
        assert_eq!(edited.after.display().volume, 0.4);
        assert_eq!(
            edited.after.display().duration,
            Some(Duration::from_secs(5))
        );
        // Sin `rename` conserva el título como se guardó.
        assert_eq!(edited.after.key().title(), "Risa");
    }

    #[test]
    fn editar_puede_renombrar_y_quitar_la_duracion() {
        let store = MemoryStore::default();
        let file = media_file("e.png");
        let mut new = new_mapping(Platform::Kick, "Foto", &file);
        new.duration = Some(Duration::from_secs(5));
        add_mapping(&store, new).unwrap();

        let mut change = edit(Platform::Kick, "Foto");
        change.rename = Some("Foto épica".to_owned());
        change.duration = DurationChange::Clear;
        let edited = edit_mapping(&store, change).unwrap();
        assert_eq!(edited.after.key().title(), "Foto épica");
        assert_eq!(edited.after.display().duration, None);
        assert!(remove_mapping(&store, Platform::Kick, "Foto").is_err());
    }

    #[test]
    fn cambiar_a_un_medio_que_no_es_imagen_quita_la_duracion_y_lo_avisa() {
        let store = MemoryStore::default();
        let image = media_file("f.png");
        let mut new = new_mapping(Platform::Kick, "Foto", &image);
        new.duration = Some(Duration::from_secs(5));
        add_mapping(&store, new).unwrap();

        let mut change = edit(Platform::Kick, "Foto");
        change.media = Some(media_file("f.mp4"));
        let edited = edit_mapping(&store, change).unwrap();
        assert_eq!(edited.after.display().duration, None);
        assert_eq!(edited.notes, [AdminNote::DurationDropped]);
    }

    #[test]
    fn editar_algo_que_no_existe_o_que_choca_con_otra_falla_sin_guardar() {
        let store = MemoryStore::default();
        let file = media_file("g.mp4");
        add_mapping(&store, new_mapping(Platform::Kick, "Una", &file)).unwrap();
        add_mapping(&store, new_mapping(Platform::Kick, "Otra", &file)).unwrap();
        let saved = saves(&store);

        let missing = edit_mapping(&store, edit(Platform::Kick, "Ninguna")).unwrap_err();
        assert!(matches!(missing, AdminError::NotFound(_)));
        let mut clash = edit(Platform::Kick, "Una");
        clash.rename = Some("otra".to_owned());
        let clash = edit_mapping(&store, clash).unwrap_err();
        assert!(matches!(
            clash,
            AdminError::Replace(RewardReplaceError::Taken)
        ));
        assert_eq!(saves(&store), saved);
    }

    #[test]
    fn quitar_devuelve_la_asociacion_y_falla_si_no_existe() {
        let store = MemoryStore::default();
        let file = media_file("h.mp4");
        add_mapping(&store, new_mapping(Platform::Twitch, "Baile", &file)).unwrap();
        let removed = remove_mapping(&store, Platform::Twitch, "baile").unwrap();
        assert_eq!(removed.key().title(), "Baile");
        assert!(store.load().unwrap().mappings.is_empty());
        let again = remove_mapping(&store, Platform::Twitch, "Baile").unwrap_err();
        assert!(matches!(again, AdminError::NotFound(_)));
    }
}
