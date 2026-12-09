//! Tipo de imagen según sus primeros bytes. No se fía de la cabecera `Content-Type` ni de la extensión de la dirección.

/// Extensiones con las que se guardan las imágenes, en el orden en que se buscan en la caché.
pub(crate) const EXTENSIONS: [&str; 4] = ["png", "gif", "webp", "jpg"];

/// Extensión que corresponde a `bytes`; `None` si no empiezan como PNG, GIF, WebP o JPEG.
pub(crate) fn extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_los_cuatro_formatos() {
        assert_eq!(extension(b"\x89PNG\r\n\x1a\n...."), Some("png"));
        assert_eq!(extension(b"GIF89a...."), Some("gif"));
        assert_eq!(extension(b"GIF87a...."), Some("gif"));
        assert_eq!(extension(b"RIFF\x10\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(extension(&[0xFF, 0xD8, 0xFF, 0xE0, 0]), Some("jpg"));
    }

    #[test]
    fn rechaza_lo_que_no_es_imagen() {
        for bytes in [
            &b""[..],
            b"<html>no soy una imagen</html>",
            b"RIFF\x10\0\0\0WAVEfmt ",
            b"RIFF",
            b"GIF",
            b"\x89PNG",
        ] {
            assert_eq!(extension(bytes), None, "{bytes:?}");
        }
    }

    #[test]
    fn las_extensiones_buscadas_cubren_las_que_se_guardan() {
        for bytes in [
            &b"\x89PNG\r\n\x1a\n"[..],
            b"GIF89a",
            b"RIFF\0\0\0\0WEBP",
            &[0xFF, 0xD8, 0xFF],
        ] {
            let ext = extension(bytes).expect("formato conocido");
            assert!(EXTENSIONS.contains(&ext), "{ext}");
        }
    }
}
