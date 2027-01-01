//! Interfaz interactiva de terminal (TUI) para `syon run`.

pub mod commands;
pub mod state;
mod ui;

use crate::{
    chat_input,
    commands::{CONSOLE_QUEUE, overlay_line, platform_label, warning_line},
    credentials, events,
};
use crossterm::{
    event::{self, Event as TermEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    tty::IsTty,
};
use ratatui::{Terminal, backend::CrosstermBackend};
use state::{FeedKind, TuiState};
use std::{
    io::{self, Stdout},
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use syon_app::{CatalogError, PlatformReward};
use syon_domain::{Event, EventKind, Platform};
use syon_engine::{Engine, PlatformStartError};
use tokio::sync::mpsc;

/// Mensajes recibidos por el bucle principal de la TUI.
pub enum UiMsg {
    /// Evento del bus del engine.
    BusEvent(Arc<Event>),
    /// Línea informativa generada por comandos, observadores o tareas en segundo plano.
    Line { kind: FeedKind, text: String },
    /// Tecla pulsada por el usuario.
    Key(KeyEvent),
    /// Cambio de tamaño de la terminal.
    Resize,
    /// Solicitud de cierre (Ctrl+C del sistema).
    Quit,
    /// Respuesta de una plataforma a `/rewards available`.
    PlatformRewards {
        /// Plataforma consultada.
        platform: Platform,
        /// Sus recompensas de puntos, o por qué no se pudieron leer.
        result: Result<Vec<PlatformReward>, CatalogError>,
    },
}

/// Comprueba si entrada y salida estándar son una terminal interactiva.
pub fn is_tty() -> bool {
    io::stdin().is_tty() && io::stdout().is_tty()
}

/// Guarda RAII que restaura siempre la terminal al salir de la TUI.
struct TerminalGuard {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(err) = execute!(stdout, EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(err);
        }
        let backend = CrosstermBackend::new(stdout);
        match Terminal::new(backend) {
            Ok(terminal) => Ok(Self { terminal }),
            Err(err) => {
                let _ = disable_raw_mode();
                let mut out = io::stdout();
                let _ = execute!(out, LeaveAlternateScreen);
                Err(err)
            }
        }
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

/// Arranca la TUI interactiva sobre un `Engine` recién creado y ejecuta su bucle hasta salir.
pub fn run_tui(engine: &mut Engine) -> ExitCode {
    let mut state = TuiState::new();
    let (ui_tx, mut ui_rx) = mpsc::unbounded_channel::<UiMsg>();

    let reward_tx = ui_tx.clone();
    engine.observe_rewards(Arc::new(move |event, outcome| {
        if let Some(line) = crate::rewards::outcome_line(event, outcome) {
            let _ = reward_tx.send(UiMsg::Line {
                kind: FeedKind::Event,
                text: line,
            });
        }
    }));

    match engine.overlay_addr() {
        Some(addr) => state.push_feed(FeedKind::System, overlay_line(addr)),
        None if engine.settings().overlay.enabled => state.push_feed(
            FeedKind::Warning,
            "overlays: no arrancaron (puerto ocupado o token ilegible); el motivo está en el registro.",
        ),
        None => {}
    }

    let mut events_rx = engine.bus().subscribe("tui", CONSOLE_QUEUE);
    let bus_tx = ui_tx.clone();
    engine.runtime_handle().spawn(async move {
        while let Some(event) = events_rx.recv().await {
            if bus_tx.send(UiMsg::BusEvent(event)).is_err() {
                break;
            }
        }
    });

    let auth_tx = ui_tx.clone();
    let started = engine.start_platforms(&credentials::all(), move |platform, url| {
        let _ = auth_tx.send(UiMsg::Line {
            kind: FeedKind::Warning,
            text: format!(
                "{}: abre este enlace en el navegador y autoriza a SYON:\n{url}",
                platform_label(platform)
            ),
        });
    });

    if started.is_empty() {
        eprintln!(
            "No hay plataformas activadas. Edita {} y añade, por ejemplo:\n\n[kick]\nenabled = true\nchannel = \"tu_canal\"\n\n[twitch]\nenabled = true",
            engine.paths().settings_file().display()
        );
        return ExitCode::from(1);
    }

    let mut running = 0;
    for start in &started {
        let name = platform_label(start.platform);
        match &start.outcome {
            Ok(()) => {
                running += 1;
                state.push_feed(FeedKind::Success, format!("{name}: escuchando."));
                for warning in &start.warnings {
                    let missing = credentials::for_platform(start.platform).err();
                    state.push_feed(
                        FeedKind::Warning,
                        warning_line(name, warning, missing.as_ref()),
                    );
                }
            }
            Err(PlatformStartError::MissingCredentials) => {
                let detail = match credentials::for_platform(start.platform) {
                    Err(missing) => format!("{name}: no arrancó: {missing}."),
                    Ok(_) => format!("{name}: no arrancó: faltan credenciales."),
                };
                state.push_feed(FeedKind::Error, detail);
            }
            Err(error) => {
                state.push_feed(FeedKind::Error, format!("{name}: no arrancó: {error}"));
            }
        }
    }
    if running == 0 {
        for entry in &state.feed {
            eprintln!("{}", entry.text);
        }
        return ExitCode::from(1);
    }

    state.push_feed(
        FeedKind::System,
        "TUI lista. Escribe /help para ver comandos o un mensaje para enviarlo al chat.",
    );

    let mut guard = match TerminalGuard::enter() {
        Ok(guard) => guard,
        Err(error) => {
            eprintln!("No se pudo iniciar la TUI: {error}");
            engine.stop_platforms();
            return ExitCode::from(1);
        }
    };

    let stop_reader = Arc::new(AtomicBool::new(false));
    let reader_stop = Arc::clone(&stop_reader);
    let key_tx = ui_tx.clone();
    let reader_handle = thread::spawn(move || {
        while !reader_stop.load(Ordering::Relaxed) {
            if let Ok(true) = event::poll(Duration::from_millis(50)) {
                match event::read() {
                    Ok(TermEvent::Key(key)) if key.kind == KeyEventKind::Press => {
                        if key_tx.send(UiMsg::Key(key)).is_err() {
                            break;
                        }
                    }
                    Ok(TermEvent::Resize(_, _)) => {
                        if key_tx.send(UiMsg::Resize).is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        }
    });

    let signal_tx = ui_tx.clone();
    engine.runtime_handle().spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = signal_tx.send(UiMsg::Quit);
        }
    });

    let handle = engine.runtime_handle();
    let _ = guard.terminal.draw(|frame| ui::draw(frame, engine, &state));

    handle.block_on(async {
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        loop {
            tokio::select! {
                maybe_msg = ui_rx.recv() => {
                    let Some(msg) = maybe_msg else { break };
                    handle_message(msg, engine, &mut state, &ui_tx);
                    while let Ok(extra) = ui_rx.try_recv() {
                        handle_message(extra, engine, &mut state, &ui_tx);
                    }
                }
                _ = tick.tick() => {}
            }
            if state.should_quit {
                break;
            }
            let _ = guard.terminal.draw(|frame| ui::draw(frame, engine, &state));
        }
    });

    stop_reader.store(true, Ordering::Relaxed);
    drop(guard);
    let _ = reader_handle.join();
    engine.stop_platforms();
    ExitCode::SUCCESS
}

fn handle_message(
    msg: UiMsg,
    engine: &mut Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
) {
    match msg {
        UiMsg::BusEvent(event) => {
            let kind = match event.kind {
                EventKind::Chat { .. } => FeedKind::Chat,
                _ => FeedKind::Event,
            };
            state.push_feed(kind, events::format_event(&event));
        }
        UiMsg::Line { kind, text } => state.push_feed(kind, text),
        UiMsg::Key(key) => handle_key(key, engine, state, ui_tx),
        UiMsg::Resize => {}
        UiMsg::Quit => state.should_quit = true,
        UiMsg::PlatformRewards { platform, result } => {
            commands::show_platform_rewards(engine, state, platform, result);
        }
    }
}

fn handle_key(
    key: KeyEvent,
    engine: &mut Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
) {
    if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c' | 'C'))
    {
        state.should_quit = true;
        return;
    }

    let slash_matches = commands::matching_commands(&state.input);
    let menu_open = state.is_slash_mode() && !slash_matches.is_empty();

    match key.code {
        KeyCode::Up => {
            if menu_open {
                state.autocomplete_idx = state.autocomplete_idx.saturating_sub(1);
            } else {
                state.history_prev();
            }
        }
        KeyCode::Down => {
            if menu_open {
                let last = slash_matches.len().saturating_sub(1);
                state.autocomplete_idx = (state.autocomplete_idx + 1).min(last);
            } else {
                state.history_next();
            }
        }
        KeyCode::Tab => {
            if menu_open {
                let idx = state.autocomplete_idx.min(slash_matches.len() - 1);
                state.apply_autocomplete(slash_matches[idx].insert_text);
            }
        }
        KeyCode::PageUp => state.scroll_up(10),
        KeyCode::PageDown => state.scroll_down(10),
        KeyCode::Left => state.move_left(),
        KeyCode::Right => state.move_right(),
        KeyCode::Home => state.move_home(),
        KeyCode::End => state.move_end(),
        KeyCode::Backspace => state.backspace(),
        KeyCode::Delete => state.delete(),
        KeyCode::Esc => {
            if !state.input.is_empty() {
                state.input.clear();
                state.cursor = 0;
                state.autocomplete_idx = 0;
            }
        }
        KeyCode::Enter => {
            if menu_open {
                let idx = state.autocomplete_idx.min(slash_matches.len() - 1);
                let selected = slash_matches[idx];
                if should_autocomplete_on_enter(&state.input, selected) {
                    state.apply_autocomplete(selected.insert_text);
                } else {
                    submit_input(engine, state, ui_tx);
                }
            } else {
                submit_input(engine, state, ui_tx);
            }
        }
        KeyCode::Char(ch)
            if !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT) =>
        {
            state.insert_char(ch);
        }
        _ => {}
    }
}

fn submit_input(engine: &mut Engine, state: &mut TuiState, ui_tx: &mpsc::UnboundedSender<UiMsg>) {
    let raw = state.take_input();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Some(escaped) = trimmed.strip_prefix("//") {
        send_chat(engine, state, ui_tx, escaped);
        return;
    }
    if trimmed.starts_with('/') {
        commands::execute_slash(trimmed, engine, state, ui_tx);
    } else {
        send_chat(engine, state, ui_tx, trimmed);
    }
}

fn send_chat(
    engine: &Engine,
    state: &mut TuiState,
    ui_tx: &mpsc::UnboundedSender<UiMsg>,
    line: &str,
) {
    let Some(parsed) = chat_input::parse_line(line) else {
        return;
    };
    let available = engine.chat_platforms();
    let targets = if parsed.platforms.is_empty() {
        available
    } else {
        parsed.platforms
    };
    if targets.is_empty() {
        state.push_feed(
            FeedKind::Warning,
            "No hay plataformas con envío disponible (inicia sesión con `syon login`).",
        );
        return;
    }
    let chat = engine.chat_handle();
    let text = parsed.text.to_owned();
    let tx = ui_tx.clone();
    engine.runtime_handle().spawn_blocking(move || {
        for result in chat.send(&targets, &text) {
            let label = match result.platform {
                Platform::Kick => "Kick",
                Platform::Twitch => "Twitch",
                Platform::YouTube => "YouTube",
            };
            let msg = match result.outcome {
                Ok(_) => UiMsg::Line {
                    kind: FeedKind::Success,
                    text: format!("{label}: enviado."),
                },
                Err(error) => UiMsg::Line {
                    kind: FeedKind::Error,
                    text: format!("{label}: no se pudo enviar: {error}"),
                },
            };
            let _ = tx.send(msg);
        }
    });
}

fn should_autocomplete_on_enter(input: &str, selected: &commands::SlashSpec) -> bool {
    let trimmed = input.trim_start();
    if selected.insert_text.ends_with(' ') {
        !trimmed.starts_with(selected.insert_text)
    } else {
        !trimmed.eq_ignore_ascii_case(selected.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_autocompleta_prefijos_y_envia_comandos_completos() {
        let reload = commands::matching_commands("/rel")[0];
        assert!(should_autocomplete_on_enter("/", reload));
        assert!(should_autocomplete_on_enter("/rel", reload));
        assert!(!should_autocomplete_on_enter("/reload", reload));

        let tts = commands::matching_commands("/tts")[0];
        assert!(should_autocomplete_on_enter("/", tts));
        assert!(should_autocomplete_on_enter("/tts", tts));
        assert!(!should_autocomplete_on_enter("/tts hola", tts));
    }
}
