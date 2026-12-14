//! Lectura de `syon.log` para mostrarlo: lo separa en ejecuciones y entradas y las filtra. El formato
//! que entiende es el que escribe `logging`: `<hora> <NIVEL> [<destino>] <mensaje>`.

use crate::log_file::is_run_marker;
use log::{Level, LevelFilter};
use std::{fs, io, path::Path};

/// Sangría de las líneas de continuación de un mensaje.
const INDENT: &str = "    ";

/// Un registro del archivo; el mensaje puede tener varias líneas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Marca de tiempo tal como está escrita.
    pub time: String,
    /// Nivel.
    pub level: Level,
    /// Destino (módulo que lo escribió).
    pub target: String,
    /// Mensaje sin la sangría de continuación.
    pub message: String,
}

impl LogEntry {
    /// Primer tramo del destino: el crate que escribió la entrada.
    pub fn origin(&self) -> &str {
        self.target.split("::").next().unwrap_or_default()
    }

    /// La entrada en una sola cadena, para copiarla.
    pub fn to_text(&self) -> String {
        format!(
            "{} {:<5} [{}] {}",
            self.time,
            self.level,
            self.target,
            self.message.replace('\n', &format!("\n{INDENT}"))
        )
    }
}

/// Criterios que debe cumplir una entrada para mostrarse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogFilter {
    /// Nivel menos grave que se muestra.
    pub level: LevelFilter,
    /// Crate de origen; `None` muestra todos.
    pub origin: Option<String>,
    /// Texto buscado en el destino y el mensaje, sin distinguir mayúsculas.
    pub text: String,
}

impl Default for LogFilter {
    fn default() -> Self {
        Self {
            level: LevelFilter::Trace,
            origin: None,
            text: String::new(),
        }
    }
}

impl LogFilter {
    /// Indica si `entry` cumple todos los criterios.
    pub fn matches(&self, entry: &LogEntry) -> bool {
        let text = self.text.to_lowercase();
        entry.level <= self.level
            && self.origin.as_deref().is_none_or(|o| o == entry.origin())
            && (text.is_empty()
                || entry.message.to_lowercase().contains(&text)
                || entry.target.to_lowercase().contains(&text))
    }
}

/// Lee el registro rotado (`<current>.1`) y el actual, y devuelve las ejecuciones de la más antigua a
/// la más reciente. Un archivo que no existe cuenta como vacío.
pub fn read_log(current: &Path) -> io::Result<Vec<Vec<LogEntry>>> {
    let mut rotated = current.as_os_str().to_owned();
    rotated.push(".1");
    let mut bytes = read_or_empty(Path::new(&rotated))?;
    bytes.extend(read_or_empty(current)?);
    Ok(parse_log(&String::from_utf8_lossy(&bytes)))
}

/// Separa `text` en ejecuciones. Una línea que no es un registro se une al anterior.
pub fn parse_log(text: &str) -> Vec<Vec<LogEntry>> {
    let mut runs: Vec<Vec<LogEntry>> = Vec::new();
    for line in text.lines() {
        if let Some(entry) = parse_line(line) {
            if runs.is_empty() || is_run_marker(line.as_bytes()) {
                runs.push(Vec::new());
            }
            if let Some(run) = runs.last_mut() {
                run.push(entry);
            }
        } else if let Some(last) = runs.last_mut().and_then(|run| run.last_mut()) {
            last.message.push('\n');
            last.message
                .push_str(line.strip_prefix(INDENT).unwrap_or(line));
        }
    }
    runs
}

fn parse_line(line: &str) -> Option<LogEntry> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let (time, rest) = line.split_once(' ')?;
    let (level, rest) = rest.split_once(' ')?;
    let level: Level = level.parse().ok()?;
    let (target, message) = rest.trim_start().strip_prefix('[')?.split_once(']')?;
    Some(LogEntry {
        time: time.to_owned(),
        level,
        target: target.to_owned(),
        message: message.strip_prefix(' ').unwrap_or(message).to_owned(),
    })
}

fn read_or_empty(path: &Path) -> io::Result<Vec<u8>> {
    match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "resto suelto\n\
        T1 INFO  [syon::arranque] inicio\n\
        T2 WARN  [syon_platform_kick::feed] kick: reconectando\n    detalle\n\
        T3 INFO  [syon::arranque] inicio\n\
        T4 ERROR [syon_tts_rodio] voz: sin salida\n";

    #[test]
    fn separa_ejecuciones_y_une_las_continuaciones() {
        let runs = parse_log(SAMPLE);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0][1].message, "kick: reconectando\ndetalle");
        assert_eq!(runs[0][1].origin(), "syon_platform_kick");
        assert_eq!(runs[1][1].level, Level::Error);
    }

    #[test]
    fn una_entrada_copiada_se_vuelve_a_leer_igual() {
        let entry = parse_log(SAMPLE)[0][1].clone();
        assert_eq!(parse_log(&entry.to_text())[0][0], entry);
    }

    #[test]
    fn filtra_por_nivel_origen_y_texto() {
        let runs = parse_log(SAMPLE);
        let entry = &runs[0][1];
        let mut filter = LogFilter {
            level: LevelFilter::Warn,
            origin: Some("syon_platform_kick".to_owned()),
            text: "DETALLE".to_owned(),
        };
        assert!(filter.matches(entry));
        filter.level = LevelFilter::Error;
        assert!(!filter.matches(entry));
    }
}
