//! Reportes (diseño 019): lo que una persona manda cuando algo falla y el puerto por el que sale. Aquí solo hay el
//! modelo y sus reglas; armar el `.zip` o enviarlo es cosa del engine y de los adaptadores.

use std::{error::Error, fmt, future::Future, pin::Pin};

/// Cuántas capturas puede llevar un reporte.
pub const MAX_REPORT_IMAGES: usize = 3;
/// Tamaño máximo del reporte entero (texto, registro y capturas), en bytes. Es el mismo límite que pone el servidor.
pub const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;
/// Caracteres máximos de la descripción.
pub const MAX_REPORT_DESCRIPTION_CHARS: usize = 2_000;
/// Caracteres máximos del dato de contacto.
pub const MAX_REPORT_CONTACT_CHARS: usize = 120;

/// De qué trata el reporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReportKind {
    /// Algo no funciona como debería.
    Bug,
    /// Una idea o una mejora.
    Suggestion,
    /// Cualquier otra cosa.
    Other,
}

impl ReportKind {
    /// Los tipos, en el orden en que se ofrecen.
    pub const ALL: [Self; 3] = [Self::Bug, Self::Suggestion, Self::Other];

    /// Nombre corto y estable, para el archivo y el mensaje que recibe quien lo lee.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Bug => "error",
            Self::Suggestion => "sugerencia",
            Self::Other => "otro",
        }
    }
}

/// Un archivo que viaja con el reporte, ya listo para enviarse (una captura reducida, por ejemplo).
#[derive(Clone, PartialEq, Eq)]
pub struct ReportFile {
    /// Nombre dentro del reporte, sin carpetas.
    pub name: String,
    /// Contenido.
    pub bytes: Vec<u8>,
}

// A mano: un `Debug` derivado volcaría la imagen entera en el log.
impl fmt::Debug for ReportFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReportFile")
            .field("name", &self.name)
            .field("bytes", &format_args!("{} bytes", self.bytes.len()))
            .finish()
    }
}

/// Un reporte listo para revisarse y enviarse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// De qué trata.
    pub kind: ReportKind,
    /// Qué pasó, con las palabras de quien reporta.
    pub description: String,
    /// Cómo contestarle, si quiso dejarlo.
    pub contact: Option<String>,
    /// Versión de SYON.
    pub version: String,
    /// Sistema operativo y arquitectura.
    pub system: String,
    /// La ejecución actual del registro, que ya viene sin secretos; `None` si no se adjunta.
    pub log: Option<String>,
    /// Capturas, ya reducidas.
    pub images: Vec<ReportFile>,
}

impl Report {
    /// Bytes que ocupa todo el reporte, sin contar la compresión.
    #[must_use]
    pub fn size(&self) -> usize {
        self.description.len()
            + self.contact.as_ref().map_or(0, String::len)
            + self.version.len()
            + self.system.len()
            + self.log.as_ref().map_or(0, String::len)
            + self
                .images
                .iter()
                .map(|image| image.bytes.len())
                .sum::<usize>()
    }

    /// Comprueba que el reporte cumple los límites antes de guardarlo o enviarlo.
    ///
    /// # Errors
    ///
    /// El primer límite que incumple: descripción vacía o larga, contacto largo, demasiadas capturas o demasiado
    /// tamaño.
    pub fn validate(&self) -> Result<(), ReportError> {
        let description = self.description.trim().chars().count();
        if description == 0 {
            return Err(ReportError::EmptyDescription);
        }
        if description > MAX_REPORT_DESCRIPTION_CHARS {
            return Err(ReportError::DescriptionTooLong);
        }
        if self
            .contact
            .as_ref()
            .is_some_and(|contact| contact.chars().count() > MAX_REPORT_CONTACT_CHARS)
        {
            return Err(ReportError::ContactTooLong);
        }
        if self.images.len() > MAX_REPORT_IMAGES {
            return Err(ReportError::TooManyImages);
        }
        let size = self.size();
        if size > MAX_REPORT_BYTES {
            return Err(ReportError::TooLarge {
                size,
                max: MAX_REPORT_BYTES,
            });
        }
        Ok(())
    }
}

/// Por qué un reporte no se pudo armar, guardar o enviar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportError {
    /// No escribió qué pasó.
    EmptyDescription,
    /// La descripción pasa de [`MAX_REPORT_DESCRIPTION_CHARS`].
    DescriptionTooLong,
    /// El contacto pasa de [`MAX_REPORT_CONTACT_CHARS`].
    ContactTooLong,
    /// Hay más de [`MAX_REPORT_IMAGES`] capturas.
    TooManyImages,
    /// El reporte pasa del tamaño permitido.
    TooLarge {
        /// Lo que ocupa.
        size: usize,
        /// Lo permitido.
        max: usize,
    },
    /// Una captura no se pudo leer o no es una imagen que se entienda.
    BadImage(String),
    /// Todavía no hay a dónde enviarlo.
    NotConfigured,
    /// Sin red o sin respuesta del servidor.
    Unreachable(String),
    /// El servidor contestó con un error.
    Rejected(u16),
    /// No se pudo leer el registro o escribir el archivo.
    Io(String),
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDescription => write!(f, "falta contar qué pasó"),
            Self::DescriptionTooLong => write!(
                f,
                "la descripción pasa de {MAX_REPORT_DESCRIPTION_CHARS} caracteres"
            ),
            Self::ContactTooLong => {
                write!(
                    f,
                    "el contacto pasa de {MAX_REPORT_CONTACT_CHARS} caracteres"
                )
            }
            Self::TooManyImages => write!(f, "solo caben {MAX_REPORT_IMAGES} capturas"),
            Self::TooLarge { size, max } => {
                write!(f, "el reporte ocupa {size} bytes y el máximo es {max}")
            }
            Self::BadImage(reason) => write!(f, "no se pudo usar una captura: {reason}"),
            Self::NotConfigured => write!(f, "el envío de reportes todavía no está disponible"),
            Self::Unreachable(reason) => {
                write!(
                    f,
                    "no se pudo conectar con el servidor de reportes: {reason}"
                )
            }
            Self::Rejected(status) => write!(f, "el servidor de reportes contestó {status}"),
            Self::Io(reason) => write!(f, "no se pudo leer o guardar el reporte: {reason}"),
        }
    }
}

impl Error for ReportError {}

/// Futuro de [`ReportSink::send`].
pub type ReportFuture<'a> = Pin<Box<dyn Future<Output = Result<(), ReportError>> + Send + 'a>>;

/// A dónde llegan los reportes.
pub trait ReportSink: Send + Sync {
    /// Envía `report`. Quien llama ya lo validó con [`Report::validate`].
    fn send<'a>(&'a self, report: &'a Report) -> ReportFuture<'a>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> Report {
        Report {
            kind: ReportKind::Bug,
            description: "No suena la voz".to_owned(),
            contact: None,
            version: "0.10.1".to_owned(),
            system: "linux x86_64".to_owned(),
            log: Some("linea".to_owned()),
            images: Vec::new(),
        }
    }

    fn image(len: usize) -> ReportFile {
        ReportFile {
            name: "captura-1.jpg".to_owned(),
            bytes: vec![0; len],
        }
    }

    #[test]
    fn un_reporte_normal_es_valido() {
        assert_eq!(report().validate(), Ok(()));
    }

    #[test]
    fn la_descripcion_no_puede_estar_vacia_ni_ser_solo_espacios() {
        for text in ["", "   \n\t"] {
            let report = Report {
                description: text.to_owned(),
                ..report()
            };
            assert_eq!(report.validate(), Err(ReportError::EmptyDescription));
        }
    }

    #[test]
    fn cuenta_caracteres_y_no_bytes() {
        let at_limit = Report {
            description: "ñ".repeat(MAX_REPORT_DESCRIPTION_CHARS),
            ..report()
        };
        assert_eq!(at_limit.validate(), Ok(()));
        let over = Report {
            description: "ñ".repeat(MAX_REPORT_DESCRIPTION_CHARS + 1),
            ..report()
        };
        assert_eq!(over.validate(), Err(ReportError::DescriptionTooLong));
    }

    #[test]
    fn limita_el_contacto() {
        let report = Report {
            contact: Some("a".repeat(MAX_REPORT_CONTACT_CHARS + 1)),
            ..report()
        };
        assert_eq!(report.validate(), Err(ReportError::ContactTooLong));
    }

    #[test]
    fn limita_las_capturas() {
        let report = Report {
            images: vec![image(1); MAX_REPORT_IMAGES + 1],
            ..report()
        };
        assert_eq!(report.validate(), Err(ReportError::TooManyImages));
    }

    #[test]
    fn limita_el_tamano_total_contando_registro_e_imagenes() {
        let base = report().size();
        let report = Report {
            images: vec![image(MAX_REPORT_BYTES - base + 1)],
            ..report()
        };
        assert_eq!(
            report.validate(),
            Err(ReportError::TooLarge {
                size: MAX_REPORT_BYTES + 1,
                max: MAX_REPORT_BYTES
            })
        );
    }

    #[test]
    fn el_debug_de_un_archivo_no_vuelca_su_contenido() {
        let text = format!("{:?}", image(5000));
        assert!(text.contains("5000 bytes"), "{text}");
        assert!(text.len() < 100, "{text}");
    }

    #[test]
    fn cada_tipo_tiene_un_nombre_distinto() {
        let mut slugs: Vec<_> = ReportKind::ALL.iter().map(|kind| kind.slug()).collect();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), ReportKind::ALL.len());
    }
}
