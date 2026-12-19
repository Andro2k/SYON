//! Aviso del sistema operativo al terminar una tarea larga (`cargo xtask verify --notify`). Solo usa la biblioteca
//! estándar: cada sistema trae su propia herramienta y, si falta o falla, el aviso se pierde sin romper la tarea.

use std::{
    io::Write as _,
    process::{Command, Stdio},
    time::Duration,
};

/// Título de la notificación.
const TITLE: &str = "SYON";

/// Script de PowerShell que muestra un aviso de Windows. Lee el título y el texto de variables de entorno para no
/// tener que escapar nada. El identificador largo es el de PowerShell: Windows solo enseña avisos de aplicaciones
/// registradas y así no hace falta registrar ninguna.
const WINDOWS_SCRIPT: &str = r#"
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime]
$template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent('ToastText02')
$text = $template.GetElementsByTagName('text')
$text.Item(0).AppendChild($template.CreateTextNode($env:SYON_NOTIFY_TITLE)) | Out-Null
$text.Item(1).AppendChild($template.CreateTextNode($env:SYON_NOTIFY_MESSAGE)) | Out-Null
$id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$toast = [Windows.UI.Notifications.ToastNotification]::new($template)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id).Show($toast)
"#;

/// Avisa de que `verify` terminó. Si no se puede enviar la notificación lo dice por la terminal y suena la campanilla,
/// pero no cambia el resultado de la verificación.
pub fn finished(success: bool, elapsed: Duration) {
    let message = message(success, elapsed);
    if let Err(error) = send(TITLE, &message) {
        eprintln!("verify: no se pudo enviar el aviso: {error}");
        // Sin notificación del sistema, al menos que suene la terminal.
        print!("\x07");
        let _ = std::io::stdout().flush();
    }
}

/// El texto del aviso.
fn message(success: bool, elapsed: Duration) -> String {
    let time = format_elapsed(elapsed);
    if success {
        format!("verify terminó bien en {time}")
    } else {
        format!("verify falló tras {time}")
    }
}

/// «45 s» o «3 min 12 s».
fn format_elapsed(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} min {} s", seconds / 60, seconds % 60)
    }
}

/// Manda la notificación con la herramienta del sistema.
fn send(title: &str, message: &str) -> Result<(), String> {
    let status = command()
        .env("SYON_NOTIFY_TITLE", title)
        .env("SYON_NOTIFY_MESSAGE", message)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("la herramienta de avisos terminó con {status}"))
    }
}

/// El comando que muestra la notificación en este sistema; título y texto van en `SYON_NOTIFY_TITLE` y
/// `SYON_NOTIFY_MESSAGE`.
fn command() -> Command {
    let mut command;
    if cfg!(windows) {
        command = Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", WINDOWS_SCRIPT]);
    } else if cfg!(target_os = "macos") {
        command = Command::new("osascript");
        command.args([
            "-e",
            "display notification (system attribute \"SYON_NOTIFY_MESSAGE\") with title (system attribute \"SYON_NOTIFY_TITLE\")",
        ]);
    } else {
        // `sh -c` lee las variables sin escapar nada; `notify-send` viene con casi todos los escritorios de Linux.
        command = Command::new("sh");
        command.args([
            "-c",
            "notify-send \"$SYON_NOTIFY_TITLE\" \"$SYON_NOTIFY_MESSAGE\"",
        ]);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::{format_elapsed, message};
    use std::time::Duration;

    #[test]
    fn el_tiempo_se_escribe_en_segundos_o_en_minutos_y_segundos() {
        assert_eq!(format_elapsed(Duration::from_secs(0)), "0 s");
        assert_eq!(format_elapsed(Duration::from_secs(59)), "59 s");
        assert_eq!(format_elapsed(Duration::from_secs(60)), "1 min 0 s");
        assert_eq!(format_elapsed(Duration::from_secs(192)), "3 min 12 s");
    }

    #[test]
    fn el_aviso_distingue_el_exito_del_fallo_y_lleva_el_tiempo() {
        assert_eq!(
            message(true, Duration::from_secs(252)),
            "verify terminó bien en 4 min 12 s"
        );
        assert_eq!(
            message(false, Duration::from_secs(7)),
            "verify falló tras 7 s"
        );
    }
}
