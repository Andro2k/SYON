use crate::{
    commands::{VERSION, platform_label},
    tui::{
        commands::{SlashSpec, matching_commands},
        state::{FeedKind, TuiState},
    },
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
};
use syon_app::ConnectionStatus;
use syon_engine::Engine;

/// Dibuja la pantalla completa de la TUI (barra de estado, feed, entrada y menú `/`).
pub fn draw(frame: &mut Frame<'_>, engine: &Engine, state: &TuiState) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(3),
        ])
        .split(area);

    draw_status_bar(frame, chunks[0], engine, state);
    draw_feed(frame, chunks[1], state);
    draw_input(frame, chunks[2], state);

    if state.is_slash_mode() {
        let matches = matching_commands(&state.input);
        if !matches.is_empty() {
            draw_autocomplete(frame, chunks[2], &matches, state.autocomplete_idx);
        }
    }
}

fn draw_status_bar(frame: &mut Frame<'_>, area: Rect, engine: &Engine, state: &TuiState) {
    let mut spans = vec![
        Span::styled(
            format!(" SYON v{VERSION} "),
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
    ];

    for (platform, status) in engine.connection_status() {
        let label = platform_label(platform);
        let (badge, color) = match status {
            ConnectionStatus::Connected => ("conectada", Color::Green),
            ConnectionStatus::Connecting => ("conectando", Color::Yellow),
            ConnectionStatus::Reconnecting { .. } => ("reconectando", Color::Yellow),
            ConnectionStatus::Disconnected => ("desconectada", Color::Red),
        };
        spans.push(Span::styled(
            format!("{label}: {badge}"),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::raw("  │  "));
    }

    match engine.tts() {
        Some(tts) => {
            spans.push(Span::styled(
                format!("TTS: activo ({})", tts.queued()),
                Style::default().fg(Color::Green),
            ));
        }
        None if engine.settings().tts.enabled => {
            spans.push(Span::styled(
                "TTS: sin modelo",
                Style::default().fg(Color::Yellow),
            ));
        }
        None => {
            spans.push(Span::styled(
                "TTS: off",
                Style::default().fg(Color::DarkGray),
            ));
        }
    }

    spans.push(Span::raw("  │  "));
    match engine.overlay_addr() {
        Some(addr) => spans.push(Span::styled(
            format!("Overlays: http://{addr}"),
            Style::default().fg(Color::Cyan),
        )),
        None => spans.push(Span::styled(
            "Overlays: off",
            Style::default().fg(Color::DarkGray),
        )),
    }

    let scroll_hint = if state.scroll_from_bottom > 0 {
        format!(
            "  │  ↑{} líneas (PgDn para volver)",
            state.scroll_from_bottom
        )
    } else {
        String::new()
    };
    let help_line = Line::from(vec![
        Span::styled(
            " / comandos · Tab autocompletar · ↑↓ historial/menú · PgUp/PgDn scroll · @kick/@twitch chat · Ctrl+C salir",
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(scroll_hint, Style::default().fg(Color::Yellow)),
    ]);

    let status = Paragraph::new(vec![Line::from(spans), help_line]).block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(Color::DarkGray)),
    );
    frame.render_widget(status, area);
}

fn draw_feed(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let block = Block::default()
        .title(" Eventos y Chat ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner = block.inner(area);
    let height = usize::from(inner.height);
    let total = state.feed.len();

    let end = total.saturating_sub(state.scroll_from_bottom);
    let start = end.saturating_sub(height);

    let items: Vec<ListItem<'_>> = state
        .feed
        .range(start..end)
        .map(|entry| {
            let style = match entry.kind {
                FeedKind::Chat => Style::default().fg(Color::White),
                FeedKind::Event => Style::default().fg(Color::Cyan),
                FeedKind::System => Style::default().fg(Color::Gray),
                FeedKind::Success => Style::default().fg(Color::Green),
                FeedKind::Warning => Style::default().fg(Color::Yellow),
                FeedKind::Error => Style::default().fg(Color::Red),
            };
            ListItem::new(Line::from(Span::styled(entry.text.as_str(), style)))
        })
        .collect();

    let list = List::new(items).block(block);
    frame.render_widget(list, area);
}

fn draw_input(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let border_color = if state.is_slash_mode() {
        Color::Cyan
    } else {
        Color::Blue
    };
    let title = if state.is_slash_mode() {
        " Comando (Tab completa · Enter ejecuta) "
    } else {
        " Mensaje (@kick / @twitch) o /comando "
    };
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));
    let inner = block.inner(area);
    let prompt_prefix = "> ";
    let display = format!("{prompt_prefix}{}", state.input);

    let paragraph = Paragraph::new(display);
    frame.render_widget(paragraph.block(block), area);

    let char_offset = state.input[..state.cursor].chars().count();
    let max_x = inner.x + inner.width.saturating_sub(1);
    let cursor_x =
        (inner.x + u16::try_from(prompt_prefix.len() + char_offset).unwrap_or(0)).min(max_x);
    frame.set_cursor_position(Position::new(cursor_x, inner.y));
}

fn draw_autocomplete(
    frame: &mut Frame<'_>,
    input_area: Rect,
    matches: &[&SlashSpec],
    selected: usize,
) {
    let max_visible = 8usize;
    let count = matches.len().min(max_visible);
    let popup_height = u16::try_from(count + 2).unwrap_or(10);
    if input_area.y < popup_height {
        return;
    }

    let popup_width = input_area.width.min(96);
    let popup_area = Rect::new(
        input_area.x,
        input_area.y - popup_height,
        popup_width,
        popup_height,
    );

    let selected = selected.min(matches.len().saturating_sub(1));
    let start = selected.saturating_sub(max_visible - 1);
    let end = (start + max_visible).min(matches.len());

    let items: Vec<ListItem<'_>> = matches[start..end]
        .iter()
        .enumerate()
        .map(|(offset, spec)| {
            let is_selected = start + offset == selected;
            let name_style = if is_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            };
            let desc_style = if is_selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::Gray)
            };
            ListItem::new(Line::from(vec![
                Span::styled(format!(" {:<30} ", spec.usage), name_style),
                Span::styled(spec.description, desc_style),
            ]))
        })
        .collect();

    let popup = List::new(items).block(
        Block::default()
            .title(" Comandos / ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan)),
    );
    frame.render_widget(Clear, popup_area);
    frame.render_widget(popup, popup_area);
}
