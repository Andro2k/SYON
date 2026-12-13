//! Miniaturas de los vídeos de las recompensas. Se sacan con `ffmpeg`, si está en el `PATH`, y se
//! guardan en `<caché>/thumbnails`. Sin `ffmpeg` no hay miniatura y la interfaz enseña un icono.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// Ancho de la miniatura, en píxeles; el alto sale de la proporción del vídeo.
const WIDTH: u32 = 640;
/// Lo que se espera a `ffmpeg` antes de darlo por colgado.
const TIMEOUT: Duration = Duration::from_secs(20);

/// Nombre del archivo en caché. Cambia si cambia el vídeo (ruta, tamaño o fecha).
fn cache_name(media: &Path, size: u64, modified: Option<std::time::SystemTime>) -> String {
    let mut hasher = DefaultHasher::new();
    (media, size, modified).hash(&mut hasher);
    format!("{:016x}.png", hasher.finish())
}

/// Ejecuta `ffmpeg` para guardar en `output` el fotograma del segundo `second` de `media`.
fn extract(media: &Path, output: &Path, second: u32) -> Result<(), String> {
    let mut command = Command::new("ffmpeg");
    command
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
        .args(["-ss", &second.to_string(), "-i"])
        .arg(media)
        .args(["-frames:v", "1", "-vf", &format!("scale={WIDTH}:-2")])
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Sin esta marca, Windows abre una ventana de consola por cada miniatura.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("no se pudo ejecutar ffmpeg: {error}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("ffmpeg terminó con {status}")),
            Ok(None) if started.elapsed() < TIMEOUT => thread::sleep(Duration::from_millis(50)),
            outcome => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match outcome {
                    Err(error) => format!("no se pudo esperar a ffmpeg: {error}"),
                    Ok(_) => "ffmpeg tardó demasiado".to_owned(),
                });
            }
        }
    }
}

/// Devuelve la miniatura de `media`, generándola si no está en `cache_dir`. Bloquea.
pub(crate) fn video_thumbnail(cache_dir: &Path, media: &Path) -> Result<PathBuf, String> {
    let metadata =
        fs::metadata(media).map_err(|error| format!("no se pudo leer el vídeo: {error}"))?;
    let name = cache_name(media, metadata.len(), metadata.modified().ok());
    let thumbnail = cache_dir.join(&name);
    if thumbnail.is_file() {
        return Ok(thumbnail);
    }
    fs::create_dir_all(cache_dir).map_err(|error| format!("no se pudo crear la caché: {error}"))?;
    // Se escribe aparte y se renombra, para no dejar en la caché una imagen a medias.
    let partial = cache_dir.join(format!("tmp-{name}"));
    // El segundo 1 evita el fundido en negro del inicio; un vídeo más corto se toma desde el 0.
    for second in [1, 0] {
        extract(media, &partial, second)?;
        if partial.is_file() {
            fs::rename(&partial, &thumbnail)
                .map_err(|error| format!("no se pudo guardar la miniatura: {error}"))?;
            return Ok(thumbnail);
        }
    }
    Err("ffmpeg no sacó ningún fotograma".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_nombre_en_cache_cambia_con_el_video() {
        let video = Path::new("baile.mp4");
        assert_eq!(cache_name(video, 1, None), cache_name(video, 1, None));
        assert_ne!(cache_name(video, 1, None), cache_name(video, 2, None));
        assert_ne!(
            cache_name(video, 1, None),
            cache_name(Path::new("otro.mp4"), 1, None)
        );
    }

    #[test]
    fn un_video_que_no_existe_da_error() {
        let missing = Path::new("no-existe.mp4");
        assert!(video_thumbnail(Path::new("cache"), missing).is_err());
    }
}
