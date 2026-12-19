//! Empaquetado del reporte (diseño 019): el `.zip` que se guarda en disco y la reducción de las capturas.

use image::{ExtendedColorType, ImageEncoder as _, codecs::jpeg::JpegEncoder};
use std::io::{Cursor, Write};
use syon_app::{Report, ReportError};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// Lado más largo de una captura reducida, en píxeles.
const IMAGE_MAX_SIDE: u32 = 1280;
/// Calidad del JPEG de las capturas reducidas.
const JPEG_QUALITY: u8 = 80;

/// Reduce una captura (PNG o JPEG) a un JPEG de a lo sumo [`IMAGE_MAX_SIDE`] píxeles de lado. Una imagen que ya
/// cabe no se agranda.
///
/// # Errors
///
/// Si `bytes` no es una imagen que se pueda leer o no se puede volver a codificar.
pub(crate) fn shrink_image(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut image = image::load_from_memory(bytes)
        .map_err(|error| format!("no es una imagen que SYON entienda ({error})"))?;
    if image.width() > IMAGE_MAX_SIDE || image.height() > IMAGE_MAX_SIDE {
        image = image.thumbnail(IMAGE_MAX_SIDE, IMAGE_MAX_SIDE);
    }
    // El JPEG no tiene transparencia: se aplana a RGB.
    let rgb = image.to_rgb8();
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|error| format!("no se pudo reducir la imagen ({error})"))?;
    Ok(out)
}

/// El `.zip` del reporte: `reporte.txt` con los datos, `syon.log` si se adjuntó y las capturas en `capturas/`.
///
/// # Errors
///
/// Si no se puede escribir el archivo comprimido.
pub(crate) fn pack(report: &Report) -> Result<Vec<u8>, ReportError> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let text = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    // Los JPEG ya van comprimidos: volver a comprimirlos solo gasta tiempo.
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    add(&mut zip, "reporte.txt", summary(report).as_bytes(), text)?;
    if let Some(log) = &report.log {
        add(&mut zip, "syon.log", log.as_bytes(), text)?;
    }
    for image in &report.images {
        add(
            &mut zip,
            &format!("capturas/{}", image.name),
            &image.bytes,
            stored,
        )?;
    }
    zip.finish()
        .map(Cursor::into_inner)
        .map_err(|error| ReportError::Io(error.to_string()))
}

/// El contenido de `reporte.txt`: lo que hay que saber para atender el reporte sin abrir lo demás.
fn summary(report: &Report) -> String {
    let mut text = format!(
        "Tipo: {}\nVersión: {}\nSistema: {}\n",
        report.kind.slug(),
        report.version,
        report.system
    );
    if let Some(contact) = &report.contact {
        text.push_str(&format!("Contacto: {contact}\n"));
    }
    text.push_str(&format!("\nDescripción:\n{}\n", report.description));
    text
}

fn add(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    name: &str,
    bytes: &[u8],
    options: SimpleFileOptions,
) -> Result<(), ReportError> {
    zip.start_file(name, options)
        .map_err(|error| ReportError::Io(error.to_string()))?;
    zip.write_all(bytes)
        .map_err(|error| ReportError::Io(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;
    use syon_app::{ReportFile, ReportKind};

    fn report() -> Report {
        Report {
            kind: ReportKind::Suggestion,
            description: "Que se pueda mover el chat".to_owned(),
            contact: Some("@alguien".to_owned()),
            version: "0.10.1".to_owned(),
            system: "linux x86_64".to_owned(),
            log: Some("T1 INFO  [syon::arranque] inicio\n".to_owned()),
            images: vec![ReportFile {
                name: "captura-1.jpg".to_owned(),
                bytes: vec![1, 2, 3],
            }],
        }
    }

    fn read(zip: &[u8], name: &str) -> Vec<u8> {
        let mut archive = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
        let mut bytes = Vec::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        bytes
    }

    fn names(archive: &zip::ZipArchive<Cursor<&[u8]>>) -> Vec<String> {
        archive
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .collect()
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(width, height)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn el_zip_lleva_el_resumen_el_registro_y_las_capturas() {
        let zip = pack(&report()).unwrap();
        let archive = zip::ZipArchive::new(Cursor::new(zip.as_slice())).unwrap();
        let mut names = names(&archive);
        names.sort_unstable();
        assert_eq!(names, ["capturas/captura-1.jpg", "reporte.txt", "syon.log"]);
        assert_eq!(read(&zip, "capturas/captura-1.jpg"), [1, 2, 3]);
        let summary = String::from_utf8(read(&zip, "reporte.txt")).unwrap();
        assert!(summary.contains("Tipo: sugerencia"), "{summary}");
        assert!(summary.contains("Contacto: @alguien"), "{summary}");
        assert!(summary.contains("Que se pueda mover el chat"), "{summary}");
        assert_eq!(archive.len(), 3);
    }

    #[test]
    fn sin_registro_ni_contacto_no_hay_syon_log_ni_linea_de_contacto() {
        let report = Report {
            log: None,
            contact: None,
            images: Vec::new(),
            ..report()
        };
        let zip = pack(&report).unwrap();
        let archive = zip::ZipArchive::new(Cursor::new(zip.as_slice())).unwrap();
        assert_eq!(names(&archive), ["reporte.txt"]);
        let summary = String::from_utf8(read(&zip, "reporte.txt")).unwrap();
        assert!(!summary.contains("Contacto"), "{summary}");
    }

    #[test]
    fn reduce_una_captura_grande_a_jpeg_dentro_del_limite() {
        let jpeg = shrink_image(&png(3000, 1500)).unwrap();
        let shrunk = image::load_from_memory(&jpeg).unwrap();
        assert_eq!(
            image::guess_format(&jpeg).unwrap(),
            image::ImageFormat::Jpeg
        );
        assert_eq!((shrunk.width(), shrunk.height()), (1280, 640));
    }

    #[test]
    fn no_agranda_una_captura_pequena() {
        let jpeg = shrink_image(&png(200, 100)).unwrap();
        let shrunk = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((shrunk.width(), shrunk.height()), (200, 100));
    }

    #[test]
    fn rechaza_lo_que_no_es_una_imagen() {
        assert!(shrink_image(b"esto no es una imagen").is_err());
    }
}
