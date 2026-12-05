use std::{
    error::Error,
    fmt,
    future::Future,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    pin::Pin,
    time::Duration,
};
use syon_domain::Platform;

/// Lado máximo, en píxeles, de una miniatura de recompensa.
pub const THUMBNAIL_MAX_SIZE: u32 = 128;

/// Recompensa de una plataforma, identificada por su título. La comparación recorta los espacios y no
/// distingue mayúsculas (diseño 008, D6); el título se conserva como lo escribió la persona.
#[derive(Debug, Clone)]
pub struct RewardKey {
    platform: Platform,
    title: String,
    folded: String,
}

impl RewardKey {
    /// Recorta el título y valida que no quede vacío.
    pub fn new(platform: Platform, title: &str) -> Result<Self, RewardError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(RewardError::EmptyTitle);
        }
        Ok(Self {
            platform,
            title: title.to_owned(),
            folded: title.to_lowercase(),
        })
    }

    /// Plataforma de la recompensa.
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// Título tal como se escribió, sin espacios en los extremos.
    pub fn title(&self) -> &str {
        &self.title
    }
}

impl PartialEq for RewardKey {
    fn eq(&self, other: &Self) -> bool {
        self.platform == other.platform && self.folded == other.folded
    }
}

impl Eq for RewardKey {}

impl Hash for RewardKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.platform.hash(state);
        self.folded.hash(state);
    }
}

/// Tipo de medio de una recompensa, deducido de la extensión del archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    /// Imagen fija o animada.
    Image,
    /// Vídeo.
    Video,
    /// Solo sonido.
    Audio,
}

impl MediaKind {
    /// Tipo de medio según la extensión de la ruta, sin distinguir mayúsculas. `None` si no tiene
    /// extensión o no es una de las admitidas.
    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "avif" => Some(Self::Image),
            "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "wma" => Some(Self::Audio),
            "mp4" | "webm" | "mov" | "mkv" | "avi" | "m4v" => Some(Self::Video),
            _ => None,
        }
    }
}

/// Dónde se coloca el medio en la pantalla del overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardPosition {
    /// Esquina superior izquierda en píxeles, como en MiniKick.
    At {
        /// Distancia al borde izquierdo.
        x: i32,
        /// Distancia al borde superior.
        y: i32,
    },
    /// Una posición aleatoria cada vez.
    Random,
}

/// Cómo se muestra el medio. Sus valores se validan en [`RewardMapping::new`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RewardDisplay {
    /// Volumen, de 0.0 a 1.0.
    pub volume: f32,
    /// Escala del medio, mayor que cero.
    pub scale: f32,
    /// Posición en la pantalla.
    pub position: RewardPosition,
    /// Cuánto se muestra una imagen. Solo vale para imágenes; el vídeo y el audio duran lo que duran.
    pub duration: Option<Duration>,
}

impl Default for RewardDisplay {
    fn default() -> Self {
        Self {
            volume: 1.0,
            scale: 1.0,
            position: RewardPosition::At { x: 0, y: 0 },
            duration: None,
        }
    }
}

/// Qué medio se muestra cuando se canjea una recompensa, y cómo.
#[derive(Debug, Clone, PartialEq)]
pub struct RewardMapping {
    key: RewardKey,
    media: PathBuf,
    kind: MediaKind,
    display: RewardDisplay,
}

impl RewardMapping {
    /// Valida una asociación. La ruta puede no existir: eso se comprueba al canjear.
    pub fn new(
        key: RewardKey,
        media: PathBuf,
        display: RewardDisplay,
    ) -> Result<Self, RewardError> {
        let kind = MediaKind::from_path(&media).ok_or_else(|| RewardError::UnsupportedMedia {
            path: media.clone(),
        })?;
        if !(0.0..=1.0).contains(&display.volume) {
            return Err(RewardError::InvalidVolume);
        }
        if !display.scale.is_finite() || display.scale <= 0.0 {
            return Err(RewardError::InvalidScale);
        }
        match display.duration {
            Some(duration) if duration.is_zero() => return Err(RewardError::InvalidDuration),
            Some(_) if kind != MediaKind::Image => return Err(RewardError::DurationNotForMedia),
            _ => {}
        }
        Ok(Self {
            key,
            media,
            kind,
            display,
        })
    }

    /// Recompensa a la que pertenece.
    pub fn key(&self) -> &RewardKey {
        &self.key
    }

    /// Ruta del archivo del medio.
    pub fn media(&self) -> &Path {
        &self.media
    }

    /// Tipo del medio.
    pub fn kind(&self) -> MediaKind {
        self.kind
    }

    /// Volumen, escala, posición y duración.
    pub fn display(&self) -> RewardDisplay {
        self.display
    }

    /// Lo que recibe el overlay al canjear esta recompensa.
    pub fn alert(&self) -> RewardAlert {
        RewardAlert {
            title: self.key.title.clone(),
            media: self.media.clone(),
            kind: self.kind,
            display: self.display,
        }
    }
}

/// Lo que recibe el overlay. Lleva la ruta resuelta y el tipo, y no el usuario ni el texto que escribió
/// quien canjeó: es dato de terceros.
#[derive(Debug, Clone, PartialEq)]
pub struct RewardAlert {
    /// Título de la recompensa, para el registro y el overlay.
    pub title: String,
    /// Archivo del medio.
    pub media: PathBuf,
    /// Tipo del medio.
    pub kind: MediaKind,
    /// Volumen, escala, posición y duración.
    pub display: RewardDisplay,
}

/// Las asociaciones cargadas, en el orden en que se guardaron. Con una clave repetida gana la primera.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RewardBook {
    mappings: Vec<RewardMapping>,
}

impl RewardBook {
    /// Reúne las asociaciones. Devuelve también las claves repetidas, cuya segunda aparición se descarta.
    pub fn from_mappings(mappings: Vec<RewardMapping>) -> (Self, Vec<RewardKey>) {
        let mut book = Self::default();
        let mut duplicated = Vec::new();
        for mapping in mappings {
            if book.find(mapping.key()).is_some() {
                duplicated.push(mapping.key().clone());
            } else {
                book.mappings.push(mapping);
            }
        }
        (book, duplicated)
    }

    /// Asociación de una recompensa, si la hay.
    pub fn find(&self, key: &RewardKey) -> Option<&RewardMapping> {
        self.mappings.iter().find(|mapping| mapping.key() == key)
    }

    /// Añade la asociación o sustituye la de la misma clave, conservando su sitio. Devuelve `true` si
    /// sustituyó una anterior.
    pub fn upsert(&mut self, mapping: RewardMapping) -> bool {
        match self.mappings.iter_mut().find(|m| m.key() == mapping.key()) {
            Some(existing) => {
                *existing = mapping;
                true
            }
            None => {
                self.mappings.push(mapping);
                false
            }
        }
    }

    /// Sustituye la asociación de `old` por `mapping`, conservando su sitio. `mapping` puede tener otra
    /// clave (cambiar el título de la recompensa), siempre que no sea la de otra asociación.
    pub fn replace(
        &mut self,
        old: &RewardKey,
        mapping: RewardMapping,
    ) -> Result<(), RewardReplaceError> {
        if mapping.key() != old && self.find(mapping.key()).is_some() {
            return Err(RewardReplaceError::Taken);
        }
        match self.mappings.iter_mut().find(|m| m.key() == old) {
            Some(existing) => {
                *existing = mapping;
                Ok(())
            }
            None => Err(RewardReplaceError::Missing),
        }
    }

    /// Quita la asociación de una recompensa. Devuelve `true` si existía.
    pub fn remove(&mut self, key: &RewardKey) -> bool {
        let before = self.mappings.len();
        self.mappings.retain(|mapping| mapping.key() != key);
        self.mappings.len() != before
    }

    /// Todas las asociaciones, en orden.
    pub fn mappings(&self) -> &[RewardMapping] {
        &self.mappings
    }

    /// Cuántas asociaciones hay.
    pub fn len(&self) -> usize {
        self.mappings.len()
    }

    /// Si no hay ninguna.
    pub fn is_empty(&self) -> bool {
        self.mappings.is_empty()
    }
}

/// Por qué no se pudo sustituir una asociación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardReplaceError {
    /// No hay ninguna asociación con la clave que se quería sustituir.
    Missing,
    /// La clave nueva ya es la de otra asociación.
    Taken,
}

impl fmt::Display for RewardReplaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("no hay ninguna asociación para esa recompensa"),
            Self::Taken => f.write_str("ya hay otra asociación con ese título en esa plataforma"),
        }
    }
}

impl Error for RewardReplaceError {}

/// Un dato de una asociación que no es válido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RewardError {
    /// El título quedó vacío tras recortar espacios.
    EmptyTitle,
    /// El archivo no tiene una extensión de imagen, vídeo o audio admitida.
    UnsupportedMedia {
        /// Ruta rechazada.
        path: PathBuf,
    },
    /// El volumen no está entre 0.0 y 1.0.
    InvalidVolume,
    /// La escala no es un número mayor que cero.
    InvalidScale,
    /// La duración es cero.
    InvalidDuration,
    /// Se indicó una duración para un medio que no es una imagen.
    DurationNotForMedia,
}

impl fmt::Display for RewardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => f.write_str("el título de la recompensa está vacío"),
            Self::UnsupportedMedia { path } => write!(
                f,
                "{} no es una imagen, un vídeo ni un audio admitidos",
                path.display()
            ),
            Self::InvalidVolume => f.write_str("el volumen debe estar entre 0 y 1"),
            Self::InvalidScale => f.write_str("la escala debe ser un número mayor que cero"),
            Self::InvalidDuration => f.write_str("la duración debe ser mayor que cero"),
            Self::DurationNotForMedia => {
                f.write_str("la duración solo se puede indicar para una imagen")
            }
        }
    }
}

impl Error for RewardError {}

/// Resultado de leer el almacén: las asociaciones válidas y un aviso por cada una descartada.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RewardsLoad {
    /// Asociaciones válidas, en el orden del almacén.
    pub mappings: Vec<RewardMapping>,
    /// Qué asociaciones se descartaron y por qué, en español y sin rutas privadas.
    pub warnings: Vec<String>,
}

/// Puerto de lectura y escritura de las asociaciones de recompensas (`rewards.sqlite3`, ADR-0023).
pub trait RewardStore: Send + Sync {
    /// Lee las asociaciones. Si todavía no hay archivo devuelve una carga vacía sin escribir nada. Una
    /// asociación inválida se descarta con un aviso y no impide cargar las demás; un contenido ilegible
    /// es un error y nunca se sobrescribe.
    fn load(&self) -> Result<RewardsLoad, RewardStoreError>;

    /// Guarda las asociaciones. Si falla, el contenido anterior queda intacto.
    fn save(&self, mappings: &[RewardMapping]) -> Result<(), RewardStoreError>;
}

/// Error de un [`RewardStore`].
#[derive(Debug)]
pub enum RewardStoreError {
    /// No se pudo leer o escribir el almacén.
    Io {
        /// Ruta del archivo afectado.
        path: PathBuf,
        /// Error del sistema operativo.
        source: std::io::Error,
    },
    /// El contenido existe pero no se puede interpretar.
    Invalid {
        /// Ruta del archivo afectado.
        path: PathBuf,
        /// Qué falló.
        detail: String,
    },
}

impl fmt::Display for RewardStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(
                f,
                "no se pudo acceder a las recompensas en {}: {source}",
                path.display()
            ),
            Self::Invalid { path, detail } => {
                write!(f, "recompensas inválidas en {}: {detail}", path.display())
            }
        }
    }
}

impl Error for RewardStoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Invalid { .. } => None,
        }
    }
}

/// Puerto hacia la pantalla de overlay que muestra el medio (lo implementa el servidor de F6).
pub trait AlertOverlay: Send + Sync {
    /// Manda la alerta al overlay. No espera a que termine de mostrarse: la cola y el fin del vídeo son
    /// del overlay.
    fn show(&self, alert: &RewardAlert) -> Result<(), OverlayError>;
}

/// El overlay no pudo recibir la alerta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayError {
    /// No hay un overlay al que mandarla.
    Unavailable,
    /// Otro fallo, sin datos privados.
    Failed(String),
}

impl fmt::Display for OverlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("no hay un overlay disponible"),
            Self::Failed(detail) => write!(f, "el overlay no pudo mostrar la alerta: {detail}"),
        }
    }
}

impl Error for OverlayError {}

/// Futuro en caja que devuelve [`ThumbnailGenerator::generate`] para que el trait sea un objeto.
pub type ThumbnailFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(), ThumbnailError>> + Send + 'a>>;

/// Puerto de generación de miniaturas. Define el contrato de F5; sus implementaciones llegan con la
/// interfaz (F9, diseño 008, D4).
pub trait ThumbnailGenerator: Send + Sync {
    /// Escribe en `output` un PNG de hasta [`THUMBNAIL_MAX_SIZE`] píxeles de lado con la miniatura de
    /// `media`. Un audio no tiene miniatura y devuelve [`ThumbnailError::Unsupported`].
    fn generate<'a>(
        &'a self,
        media: &'a Path,
        kind: MediaKind,
        output: &'a Path,
    ) -> ThumbnailFuture<'a>;
}

/// No se pudo generar una miniatura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThumbnailError {
    /// Este tipo de medio no tiene miniatura.
    Unsupported,
    /// El archivo no se pudo leer o decodificar.
    Decode,
    /// Otro fallo, sin rutas privadas.
    Failed(String),
}

impl fmt::Display for ThumbnailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => f.write_str("este medio no tiene miniatura"),
            Self::Decode => f.write_str("no se pudo leer el medio"),
            Self::Failed(detail) => write!(f, "no se pudo generar la miniatura: {detail}"),
        }
    }
}

impl Error for ThumbnailError {}

/// Nombre del archivo de caché de la miniatura de un medio: 16 cifras hexadecimales de un hash FNV-1a
/// de la ruta, más `.png`. Es estable entre versiones, y borrar la caché es seguro porque se regenera.
pub fn thumbnail_file_name(media: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in media.as_os_str().as_encoded_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(title: &str) -> RewardKey {
        RewardKey::new(Platform::Kick, title).unwrap()
    }

    fn mapping(title: &str, file: &str) -> RewardMapping {
        RewardMapping::new(key(title), PathBuf::from(file), RewardDisplay::default()).unwrap()
    }

    #[test]
    fn la_clave_recorta_y_no_distingue_mayusculas_pero_si_la_plataforma() {
        assert_eq!(key("  Hidratarse "), key("hidratarse"));
        assert_eq!(key("ÁRBOL"), key("árbol"));
        assert_ne!(
            key("hidratarse"),
            RewardKey::new(Platform::Twitch, "hidratarse").unwrap()
        );
        assert_eq!(key("  Hidratarse ").title(), "Hidratarse");
    }

    #[test]
    fn un_titulo_en_blanco_no_es_una_clave() {
        assert_eq!(
            RewardKey::new(Platform::Kick, " \t"),
            Err(RewardError::EmptyTitle)
        );
    }

    #[test]
    fn el_tipo_de_medio_sale_de_la_extension_sin_distinguir_mayusculas() {
        let kind = |p: &str| MediaKind::from_path(Path::new(p));
        assert_eq!(kind("a/b.PNG"), Some(MediaKind::Image));
        assert_eq!(kind("clip.mp4"), Some(MediaKind::Video));
        assert_eq!(kind("clip.WebM"), Some(MediaKind::Video));
        assert_eq!(kind("sonido.Flac"), Some(MediaKind::Audio));
        assert_eq!(kind("sin_extension"), None);
        assert_eq!(kind("documento.pdf"), None);
    }

    #[test]
    fn una_extension_desconocida_se_rechaza_al_crear_la_asociacion() {
        let error = RewardMapping::new(key("a"), PathBuf::from("a.exe"), RewardDisplay::default())
            .unwrap_err();
        assert!(
            matches!(error, RewardError::UnsupportedMedia { .. }),
            "{error}"
        );
    }

    #[test]
    fn los_valores_fuera_de_rango_se_rechazan() {
        let build = |display: RewardDisplay, file: &str| {
            RewardMapping::new(key("a"), PathBuf::from(file), display).unwrap_err()
        };
        let base = RewardDisplay::default();
        for volume in [-0.1, 1.1, f32::NAN] {
            assert_eq!(
                build(RewardDisplay { volume, ..base }, "a.png"),
                RewardError::InvalidVolume
            );
        }
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                build(RewardDisplay { scale, ..base }, "a.png"),
                RewardError::InvalidScale
            );
        }
        let zero = Some(Duration::ZERO);
        assert_eq!(
            build(
                RewardDisplay {
                    duration: zero,
                    ..base
                },
                "a.png"
            ),
            RewardError::InvalidDuration
        );
        let five = Some(Duration::from_secs(5));
        assert_eq!(
            build(
                RewardDisplay {
                    duration: five,
                    ..base
                },
                "a.mp4"
            ),
            RewardError::DurationNotForMedia
        );
    }

    #[test]
    fn la_duracion_vale_para_una_imagen() {
        let display = RewardDisplay {
            duration: Some(Duration::from_secs(3)),
            ..RewardDisplay::default()
        };
        let mapping = RewardMapping::new(key("a"), PathBuf::from("a.gif"), display).unwrap();
        assert_eq!(mapping.display().duration, Some(Duration::from_secs(3)));
    }

    #[test]
    fn la_alerta_lleva_el_medio_el_tipo_y_la_presentacion() {
        let display = RewardDisplay {
            volume: 0.5,
            scale: 2.0,
            position: RewardPosition::Random,
            duration: None,
        };
        let mapping = RewardMapping::new(key(" Agua "), PathBuf::from("v.mp4"), display).unwrap();
        let alert = mapping.alert();
        assert_eq!(alert.title, "Agua");
        assert_eq!(alert.media, PathBuf::from("v.mp4"));
        assert_eq!(alert.kind, MediaKind::Video);
        assert_eq!(alert.display, display);
    }

    #[test]
    fn el_libro_busca_por_clave_y_con_una_repetida_gana_la_primera() {
        let (book, duplicated) = RewardBook::from_mappings(vec![
            mapping("Agua", "a.png"),
            mapping("Baile", "b.mp4"),
            mapping("  agua ", "otra.png"),
        ]);
        assert_eq!(book.len(), 2);
        assert_eq!(duplicated, vec![key("agua")]);
        assert_eq!(book.find(&key("AGUA")).unwrap().media(), Path::new("a.png"));
        assert!(book.find(&key("nada")).is_none());
    }

    #[test]
    fn upsert_sustituye_conservando_el_sitio_y_remove_quita() {
        let (mut book, _) =
            RewardBook::from_mappings(vec![mapping("Agua", "a.png"), mapping("Baile", "b.mp4")]);
        assert!(book.upsert(mapping("agua", "nueva.png")));
        assert!(!book.upsert(mapping("Risa", "r.mp3")));
        let titles: Vec<_> = book.mappings().iter().map(|m| m.key().title()).collect();
        // Sustituir cambia la asociación entera, también el título tal como se escribió.
        assert_eq!(titles, ["agua", "Baile", "Risa"]);
        assert_eq!(
            book.find(&key("agua")).unwrap().media(),
            Path::new("nueva.png")
        );
        assert!(book.remove(&key("BAILE")));
        assert!(!book.remove(&key("baile")));
        assert_eq!(book.len(), 2);
        assert!(!book.is_empty());
    }

    #[test]
    fn replace_conserva_el_sitio_y_permite_cambiar_el_titulo() {
        let (mut book, _) = RewardBook::from_mappings(vec![
            mapping("Agua", "a.png"),
            mapping("Baile", "b.mp4"),
            mapping("Risa", "r.mp3"),
        ]);
        // Mismo título: cambia el medio, no el sitio.
        book.replace(&key("agua"), mapping("Agua", "nueva.png"))
            .unwrap();
        // Otro título libre: la asociación cambia de clave y se queda donde estaba.
        book.replace(&key("Baile"), mapping("Danza", "b.mp4"))
            .unwrap();
        let titles: Vec<_> = book.mappings().iter().map(|m| m.key().title()).collect();
        assert_eq!(titles, ["Agua", "Danza", "Risa"]);
        assert!(book.find(&key("baile")).is_none());
        assert_eq!(
            book.find(&key("agua")).unwrap().media(),
            Path::new("nueva.png")
        );
    }

    #[test]
    fn replace_rechaza_una_clave_ajena_o_inexistente_sin_tocar_nada() {
        let (mut book, _) =
            RewardBook::from_mappings(vec![mapping("Agua", "a.png"), mapping("Baile", "b.mp4")]);
        let before = book.clone();
        assert_eq!(
            book.replace(&key("Agua"), mapping("baile", "x.png")),
            Err(RewardReplaceError::Taken)
        );
        assert_eq!(
            book.replace(&key("Nada"), mapping("Nueva", "x.png")),
            Err(RewardReplaceError::Missing)
        );
        assert_eq!(book, before);
    }

    #[test]
    fn el_nombre_de_la_miniatura_es_estable_y_distingue_rutas() {
        let a = thumbnail_file_name(Path::new("C:/medios/a.png"));
        assert_eq!(a, thumbnail_file_name(Path::new("C:/medios/a.png")));
        assert_ne!(a, thumbnail_file_name(Path::new("C:/medios/b.png")));
        assert!(a.ends_with(".png"));
        assert_eq!(a.len(), 16 + ".png".len());
        // Valor fijo: si cambia, la caché de miniaturas de quien ya la tiene deja de servir.
        assert_eq!(thumbnail_file_name(Path::new("")), "cbf29ce484222325.png");
    }

    #[test]
    fn los_errores_se_leen_en_espanol() {
        assert!(RewardError::InvalidVolume.to_string().contains("volumen"));
        assert!(OverlayError::Unavailable.to_string().contains("overlay"));
        assert!(
            ThumbnailError::Unsupported
                .to_string()
                .contains("miniatura")
        );
    }
}
