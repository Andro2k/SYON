//! Reportes (diseño 019): arma el reporte con lo que pide la pantalla y lo guarda como `.zip` o lo envía.

use crate::{log_reader::read_log, report_pack};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use syon_app::{MAX_REPORT_IMAGES, Report, ReportError, ReportFile, ReportKind, ReportSink};
use tokio::runtime::Handle;

/// Lo máximo que se adjunta del registro, en bytes. Si la ejecución es más larga se queda con el final, que es lo
/// más reciente.
const MAX_LOG_BYTES: usize = 2 * 1024 * 1024;
/// Una captura más grande que esto ni se abre.
const MAX_SOURCE_IMAGE_BYTES: u64 = 25 * 1024 * 1024;
/// Aviso que encabeza un registro recortado.
const TRIMMED_NOTE: &str = "[… se recortó el principio del registro …]\n";

/// Lo que la persona dejó en el formulario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportDraft {
    /// De qué trata.
    pub kind: ReportKind,
    /// Qué pasó.
    pub description: String,
    /// Cómo contestarle; vacío si no quiso dejarlo.
    pub contact: String,
    /// Si se adjunta la ejecución actual del registro.
    pub include_log: bool,
    /// Archivos de imagen elegidos como capturas.
    pub images: Vec<PathBuf>,
}

/// Acceso desde un hilo que no corre en el runtime asíncrono. Se puede clonar para llevarlo a otro hilo.
#[derive(Clone)]
pub struct Reports {
    runtime: Handle,
    log_file: PathBuf,
    save_dir: PathBuf,
    sink: Option<Arc<dyn ReportSink>>,
}

impl Reports {
    pub(crate) fn new(
        runtime: Handle,
        log_file: PathBuf,
        save_dir: PathBuf,
        sink: Option<Arc<dyn ReportSink>>,
    ) -> Self {
        Self {
            runtime,
            log_file,
            save_dir,
            sink,
        }
    }

    /// Carpeta con la que se abre el cuadro de guardar el `.zip`: la personal, si se conoce.
    #[must_use]
    pub fn save_dir(&self) -> &Path {
        &self.save_dir
    }

    /// Si hay a dónde enviar los reportes; sin destino solo se pueden guardar como `.zip`.
    #[must_use]
    pub fn can_send(&self) -> bool {
        self.sink.is_some()
    }

    /// Arma el reporte: lee la ejecución actual del registro y reduce las capturas. Bloquea el hilo: nunca desde el
    /// de dibujo.
    ///
    /// # Errors
    ///
    /// Si falta la descripción, no se puede leer el registro o una captura, o el reporte pasa de los límites.
    pub fn build_blocking(&self, draft: &ReportDraft) -> Result<Report, ReportError> {
        if draft.images.len() > MAX_REPORT_IMAGES {
            return Err(ReportError::TooManyImages);
        }
        let log = if draft.include_log {
            current_run(&self.log_file)?
        } else {
            None
        };
        let images = draft
            .images
            .iter()
            .enumerate()
            .map(|(index, path)| load_image(path, index + 1))
            .collect::<Result<Vec<_>, _>>()?;
        let contact = draft.contact.trim();
        let report = Report {
            kind: draft.kind,
            description: draft.description.trim().to_owned(),
            contact: (!contact.is_empty()).then(|| contact.to_owned()),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            log,
            images,
        };
        report.validate()?;
        Ok(report)
    }

    /// Guarda `report` como `.zip` en `path`. Bloquea el hilo: nunca desde el de dibujo.
    ///
    /// # Errors
    ///
    /// Si el reporte no cumple los límites o no se puede escribir el archivo. Queda también en el log.
    pub fn save_zip_blocking(&self, report: &Report, path: &Path) -> Result<(), ReportError> {
        report.validate()?;
        let bytes = report_pack::pack(report)?;
        fs::write(path, bytes)
            .map_err(|error| ReportError::Io(error.to_string()))
            .inspect_err(|error| log::warn!("reportes: {error}"))
    }

    /// Envía `report` al destino. Bloquea el hilo: nunca desde el de dibujo.
    ///
    /// # Errors
    ///
    /// [`ReportError::NotConfigured`] si todavía no hay destino; si no, lo que conteste el adaptador. Queda también
    /// en el log, sin el contenido del reporte.
    pub fn send_blocking(&self, report: &Report) -> Result<(), ReportError> {
        let sink = self.sink.as_ref().ok_or(ReportError::NotConfigured)?;
        report.validate()?;
        self.runtime
            .block_on(sink.send(report))
            .inspect(|()| log::info!("reportes: enviado ({} bytes)", report.size()))
            .inspect_err(|error| log::warn!("reportes: no se pudo enviar: {error}"))
    }
}

/// La última ejecución del registro como texto, recortada por el principio si es muy larga; `None` si no hay.
fn current_run(log_file: &Path) -> Result<Option<String>, ReportError> {
    let runs = read_log(log_file).map_err(|error| ReportError::Io(error.to_string()))?;
    let text = runs
        .last()
        .map(|run| {
            run.iter()
                .map(|entry| entry.to_text())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    Ok((!text.is_empty()).then(|| tail(text, MAX_LOG_BYTES)))
}

/// Deja a lo sumo `max` bytes del final de `text`, empezando en una línea entera, y avisa del recorte.
fn tail(text: String, max: usize) -> String {
    if text.len() <= max {
        return text;
    }
    let mut start = text.len() - max;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let start = text[start..]
        .find('\n')
        .map_or(start, |newline| start + newline + 1);
    format!("{TRIMMED_NOTE}{}", &text[start..])
}

/// Lee y reduce la captura `path`; es la número `number` del reporte.
fn load_image(path: &Path, number: usize) -> Result<ReportFile, ReportError> {
    let label = path.file_name().map_or_else(
        || "captura".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let bad = |reason: String| ReportError::BadImage(format!("{label}: {reason}"));
    let size = fs::metadata(path)
        .map_err(|error| bad(error.to_string()))?
        .len();
    if size > MAX_SOURCE_IMAGE_BYTES {
        return Err(bad("pesa demasiado".to_owned()));
    }
    let bytes = fs::read(path).map_err(|error| bad(error.to_string()))?;
    let bytes = report_pack::shrink_image(&bytes).map_err(bad)?;
    Ok(ReportFile {
        name: format!("captura-{number}.jpg"),
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{future::ready, sync::Mutex};
    use syon_app::ReportFuture;

    /// Dos ejecuciones: la marca de arranque es la línea `INFO  [syon::arranque]`.
    const LOG: &str = "T1 INFO  [syon::arranque] inicio\n\
        T2 WARN  [syon_platform_kick::feed] kick: reconectando\n\
        T3 INFO  [syon::arranque] inicio\n\
        T4 ERROR [syon_tts_rodio] voz: sin salida\n";

    /// Destino de prueba que recuerda lo que recibe.
    struct Recording(Mutex<Vec<String>>);

    impl ReportSink for Recording {
        fn send<'a>(&'a self, report: &'a Report) -> ReportFuture<'a> {
            self.0.lock().unwrap().push(report.description.clone());
            Box::pin(ready(Ok(())))
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("syon-reports-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn draft() -> ReportDraft {
        ReportDraft {
            kind: ReportKind::Bug,
            description: "  No suena la voz \n".to_owned(),
            contact: "   ".to_owned(),
            include_log: true,
            images: Vec::new(),
        }
    }

    fn reports(
        dir: &Path,
        sink: Option<Arc<dyn ReportSink>>,
    ) -> (tokio::runtime::Runtime, Reports) {
        let log = dir.join("syon.log");
        fs::write(&log, LOG).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let reports = Reports::new(runtime.handle().clone(), log, dir.to_path_buf(), sink);
        (runtime, reports)
    }

    #[test]
    fn arma_el_reporte_con_la_ejecucion_actual_y_sin_espacios_de_mas() {
        let dir = scratch("arma");
        let (_runtime, reports) = reports(&dir, None);
        let report = reports.build_blocking(&draft()).unwrap();
        assert_eq!(report.description, "No suena la voz");
        assert_eq!(report.contact, None);
        assert_eq!(report.version, env!("CARGO_PKG_VERSION"));
        let log = report.log.unwrap();
        assert!(log.contains("voz: sin salida"), "{log}");
        // La ejecución anterior no viaja.
        assert!(!log.contains("kick: reconectando"), "{log}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sin_marcar_el_registro_no_lo_adjunta() {
        let dir = scratch("sin-log");
        let (_runtime, reports) = reports(&dir, None);
        let draft = ReportDraft {
            include_log: false,
            ..draft()
        };
        assert_eq!(reports.build_blocking(&draft).unwrap().log, None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn una_descripcion_vacia_no_arma_nada() {
        let dir = scratch("vacia");
        let (_runtime, reports) = reports(&dir, None);
        let draft = ReportDraft {
            description: " ".to_owned(),
            ..draft()
        };
        assert_eq!(
            reports.build_blocking(&draft),
            Err(ReportError::EmptyDescription)
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn una_captura_que_no_existe_se_nombra_sin_su_ruta() {
        let dir = scratch("captura");
        let (_runtime, reports) = reports(&dir, None);
        let draft = ReportDraft {
            images: vec![dir.join("no-existe.png")],
            ..draft()
        };
        let Err(ReportError::BadImage(reason)) = reports.build_blocking(&draft) else {
            panic!("debía fallar con BadImage");
        };
        assert!(reason.starts_with("no-existe.png:"), "{reason}");
        assert!(!reason.contains(dir.to_str().unwrap()), "{reason}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn el_recorte_empieza_en_una_linea_entera_y_avisa() {
        let text = "uno\ndos\ntres\ncuatro\n".to_owned();
        let trimmed = tail(text.clone(), 12);
        assert_eq!(trimmed, format!("{TRIMMED_NOTE}cuatro\n"));
        assert_eq!(tail(text.clone(), 1000), text);
    }

    #[test]
    fn el_recorte_no_parte_un_caracter() {
        let text = "ñ".repeat(10);
        let trimmed = tail(text, 5);
        assert!(trimmed.starts_with(TRIMMED_NOTE));
        assert!(trimmed.ends_with('ñ'));
    }

    #[test]
    fn guarda_el_zip_en_disco() {
        let dir = scratch("zip");
        let (_runtime, reports) = reports(&dir, None);
        let report = reports.build_blocking(&draft()).unwrap();
        let path = dir.join("reporte.zip");
        reports.save_zip_blocking(&report, &path).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], b"PK");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sin_destino_el_envio_dice_que_no_esta_disponible() {
        let dir = scratch("sin-destino");
        let (_runtime, reports) = reports(&dir, None);
        let report = reports.build_blocking(&draft()).unwrap();
        assert!(!reports.can_send());
        assert_eq!(
            reports.send_blocking(&report),
            Err(ReportError::NotConfigured)
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn con_destino_entrega_el_reporte() {
        let dir = scratch("con-destino");
        let sink = Arc::new(Recording(Mutex::new(Vec::new())));
        let (_runtime, reports) = reports(&dir, Some(sink.clone()));
        let report = reports.build_blocking(&draft()).unwrap();
        assert!(reports.can_send());
        reports.send_blocking(&report).unwrap();
        assert_eq!(*sink.0.lock().unwrap(), ["No suena la voz"]);
        fs::remove_dir_all(dir).unwrap();
    }
}
