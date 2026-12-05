use std::collections::{HashMap, VecDeque};
use syon_app::PlatformReward;
use syon_domain::Platform;

/// Máximo de líneas conservadas en el historial visual del feed.
const MAX_FEED_ENTRIES: usize = 2000;
/// Máximo de entradas conservadas en el historial del cuadro de texto.
const MAX_INPUT_HISTORY: usize = 100;

/// Categoría visual de una línea del feed de la TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedKind {
    /// Mensaje de chat de alguna plataforma.
    Chat,
    /// Evento de plataforma (seguidor, suscripción, canje, conexión).
    Event,
    /// Mensaje informativo del sistema o salida de un comando `/`.
    System,
    /// Confirmación de una acción (envío, recarga, TTS completado).
    Success,
    /// Aviso no fatal.
    Warning,
    /// Error al ejecutar un comando o enviar un mensaje.
    Error,
}

/// Entrada individual mostrada en el panel principal de la TUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedEntry {
    pub kind: FeedKind,
    pub text: String,
}

/// Estado completo de la interfaz interactiva en memoria.
#[derive(Debug, Default)]
pub struct TuiState {
    pub feed: VecDeque<FeedEntry>,
    /// Líneas desplazadas hacia arriba respecto al final (`0` = anclado abajo).
    pub scroll_from_bottom: usize,
    pub input: String,
    /// Índice de byte válido en frontera UTF-8 dentro de `input`.
    pub cursor: usize,
    pub history: Vec<String>,
    pub history_pos: Option<usize>,
    pub autocomplete_idx: usize,
    pub should_quit: bool,
    /// Última lista de recompensas que devolvió cada plataforma con `/rewards available`: lo que
    /// significa `#N` en `/rewards add|edit|remove`.
    pub reward_lists: HashMap<Platform, Vec<PlatformReward>>,
}

impl TuiState {
    /// Crea un estado vacío listo para recibir eventos y entrada de teclado.
    pub fn new() -> Self {
        Self::default()
    }

    /// Añade una o varias líneas al feed, respetando el límite de memoria.
    pub fn push_feed(&mut self, kind: FeedKind, text: impl Into<String>) {
        let text = text.into();
        for line in text.lines() {
            self.push_single_line(kind, line.to_owned());
        }
        if text.is_empty() {
            self.push_single_line(kind, String::new());
        }
    }

    /// Limpia todas las líneas visibles del feed y reinicia el desplazamiento.
    pub fn clear_feed(&mut self) {
        self.feed.clear();
        self.scroll_from_bottom = 0;
    }

    /// Desplaza el feed hacia arriba `lines` líneas.
    pub fn scroll_up(&mut self, lines: usize) {
        let max_scroll = self.feed.len().saturating_sub(1);
        self.scroll_from_bottom = self
            .scroll_from_bottom
            .saturating_add(lines)
            .min(max_scroll);
    }

    /// Desplaza el feed hacia abajo `lines` líneas hasta volver al final.
    pub fn scroll_down(&mut self, lines: usize) {
        self.scroll_from_bottom = self.scroll_from_bottom.saturating_sub(lines);
    }

    /// Inserta un carácter en la posición actual del cursor.
    pub fn insert_char(&mut self, ch: char) {
        self.input.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
        self.history_pos = None;
        self.autocomplete_idx = 0;
    }

    /// Borra el carácter anterior al cursor.
    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let prev = prev_char_boundary(&self.input, self.cursor);
        self.input.drain(prev..self.cursor);
        self.cursor = prev;
        self.history_pos = None;
        self.autocomplete_idx = 0;
    }

    /// Borra el carácter situado bajo el cursor.
    pub fn delete(&mut self) {
        if self.cursor >= self.input.len() {
            return;
        }
        let next = next_char_boundary(&self.input, self.cursor);
        self.input.drain(self.cursor..next);
        self.history_pos = None;
        self.autocomplete_idx = 0;
    }

    /// Mueve el cursor un carácter a la izquierda.
    pub fn move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor = prev_char_boundary(&self.input, self.cursor);
        }
    }

    /// Mueve el cursor un carácter a la derecha.
    pub fn move_right(&mut self) {
        if self.cursor < self.input.len() {
            self.cursor = next_char_boundary(&self.input, self.cursor);
        }
    }

    /// Mueve el cursor al inicio de la línea.
    pub fn move_home(&mut self) {
        self.cursor = 0;
    }

    /// Mueve el cursor al final de la línea.
    pub fn move_end(&mut self) {
        self.cursor = self.input.len();
    }

    /// Retrocede en el historial de entradas enviadas.
    pub fn history_prev(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let next_pos = match self.history_pos {
            Some(pos) => pos.saturating_sub(1),
            None => self.history.len() - 1,
        };
        self.history_pos = Some(next_pos);
        self.input = self.history[next_pos].clone();
        self.cursor = self.input.len();
        self.autocomplete_idx = 0;
    }

    /// Avanza en el historial de entradas enviadas o limpia al llegar al final.
    pub fn history_next(&mut self) {
        let Some(pos) = self.history_pos else {
            return;
        };
        if pos + 1 < self.history.len() {
            let next_pos = pos + 1;
            self.history_pos = Some(next_pos);
            self.input = self.history[next_pos].clone();
        } else {
            self.history_pos = None;
            self.input.clear();
        }
        self.cursor = self.input.len();
        self.autocomplete_idx = 0;
    }

    /// Extrae el texto actual, lo guarda en el historial si no está vacío y limpia el cuadro.
    pub fn take_input(&mut self) -> String {
        let text = std::mem::take(&mut self.input);
        self.cursor = 0;
        self.history_pos = None;
        self.autocomplete_idx = 0;
        let trimmed = text.trim();
        if !trimmed.is_empty() && self.history.last().map(String::as_str) != Some(trimmed) {
            if self.history.len() >= MAX_INPUT_HISTORY {
                self.history.remove(0);
            }
            self.history.push(trimmed.to_owned());
        }
        text
    }

    /// Reemplaza el contenido del cuadro con el texto sugerido por el autocompletado.
    pub fn apply_autocomplete(&mut self, replacement: &str) {
        self.input = replacement.to_owned();
        self.cursor = self.input.len();
        self.history_pos = None;
        self.autocomplete_idx = 0;
    }

    /// Indica si el menú emergente de comandos `/` debe mostrarse.
    pub fn is_slash_mode(&self) -> bool {
        self.input.starts_with('/') && !self.input.starts_with("//")
    }

    fn push_single_line(&mut self, kind: FeedKind, line: String) {
        if self.feed.len() >= MAX_FEED_ENTRIES {
            self.feed.pop_front();
        }
        self.feed.push_back(FeedEntry { kind, text: line });
        if self.scroll_from_bottom > 0 {
            self.scroll_from_bottom = self
                .scroll_from_bottom
                .saturating_add(1)
                .min(self.feed.len().saturating_sub(1));
        }
    }
}

fn prev_char_boundary(text: &str, idx: usize) -> usize {
    let mut i = idx.saturating_sub(1);
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn next_char_boundary(text: &str, idx: usize) -> usize {
    let mut i = idx.saturating_add(1);
    while i < text.len() && !text.is_char_boundary(i) {
        i += 1;
    }
    i.min(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edicion_utf8_y_movimiento_de_cursor() {
        let mut state = TuiState::new();
        for ch in "holá".chars() {
            state.insert_char(ch);
        }
        assert_eq!(state.input, "holá");
        state.move_left();
        state.insert_char('!');
        assert_eq!(state.input, "hol!á");
        state.backspace();
        assert_eq!(state.input, "holá");
        state.move_home();
        state.delete();
        assert_eq!(state.input, "olá");
        state.move_end();
        assert_eq!(state.cursor, state.input.len());
    }

    #[test]
    fn historial_navega_sin_repetir_duplicados_seguidos() {
        let mut state = TuiState::new();
        state.input = "/status".into();
        let _ = state.take_input();
        state.input = "/status".into();
        let _ = state.take_input();
        state.input = "/tts hola".into();
        let _ = state.take_input();

        assert_eq!(state.history, vec!["/status", "/tts hola"]);
        state.history_prev();
        assert_eq!(state.input, "/tts hola");
        state.history_prev();
        assert_eq!(state.input, "/status");
        state.history_next();
        assert_eq!(state.input, "/tts hola");
        state.history_next();
        assert_eq!(state.input, "");
    }

    #[test]
    fn doble_barra_no_abre_el_modo_slash() {
        let mut state = TuiState::new();
        state.input = "/tts".into();
        assert!(state.is_slash_mode());
        state.input = "//comando".into();
        assert!(!state.is_slash_mode());
    }
}
