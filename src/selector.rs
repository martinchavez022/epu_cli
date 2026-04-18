use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    DefaultTerminal, Frame,
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
};
use std::time::Duration;

use crate::library::LibraryEntry;
use crate::state::LibraryState;

#[derive(Clone, Copy, PartialEq)]
pub enum SortOrder {
    Title,
    LastRead,
}

pub struct SelectorEntry {
    pub entry: LibraryEntry,
    pub progress: usize, // 0-100
}

pub enum SelectorResult {
    Open(String),
    Quit,
}

struct State {
    entries: Vec<SelectorEntry>,
    selected: usize,
    sort: SortOrder,
}

pub fn run(
    all_entries: Vec<LibraryEntry>,
    lib_state: &LibraryState,
) -> Result<SelectorResult> {
    let entries = build_entries(all_entries, lib_state, SortOrder::Title);
    let mut state = State {
        entries,
        selected: 0,
        sort: SortOrder::Title,
    };

    let mut terminal = ratatui::try_init().context("initializing terminal")?;
    let result = run_loop(&mut terminal, &mut state, lib_state);
    ratatui::restore();
    result
}

fn run_loop(
    terminal: &mut DefaultTerminal,
    state: &mut State,
    lib_state: &LibraryState,
) -> Result<SelectorResult> {
    loop {
        terminal.draw(|f| draw(f, state))?;

        if !event::poll(Duration::from_millis(250))? {
            continue;
        }

        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                let count = state.entries.len();
                match (key.code, key.modifiers) {
                    (KeyCode::Char('q') | KeyCode::Esc, _)
                    | (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                        return Ok(SelectorResult::Quit);
                    }
                    (KeyCode::Down | KeyCode::Char('j'), _) => {
                        if count > 0 {
                            state.selected = (state.selected + 1).min(count - 1);
                        }
                    }
                    (KeyCode::Up | KeyCode::Char('k'), _) => {
                        state.selected = state.selected.saturating_sub(1);
                    }
                    (KeyCode::Home | KeyCode::Char('g'), _) => state.selected = 0,
                    (KeyCode::End | KeyCode::Char('G'), _) => {
                        state.selected = count.saturating_sub(1);
                    }
                    (KeyCode::Enter, _) => {
                        if let Some(se) = state.entries.get(state.selected) {
                            return Ok(SelectorResult::Open(se.entry.path.clone()));
                        }
                    }
                    (KeyCode::Char('s'), _) => {
                        state.sort = match state.sort {
                            SortOrder::Title => SortOrder::LastRead,
                            SortOrder::LastRead => SortOrder::Title,
                        };
                        let entries = std::mem::take(&mut state.entries);
                        let raw: Vec<LibraryEntry> = entries.into_iter().map(|e| e.entry).collect();
                        state.entries = build_entries(raw, lib_state, state.sort);
                        state.selected = 0;
                    }
                    _ => {}
                }
            }
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn draw(f: &mut Frame, state: &State) {
    let layout = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(f.area());
    let list_area = layout[0];
    let status_area = layout[1];

    if state.entries.is_empty() {
        let msg = Paragraph::new(Line::from(
            "  No EPUB files found. Use 'epub_cli library add <path>' to set a library folder.",
        ))
        .block(Block::default().title(" Library ").borders(Borders::ALL));
        f.render_widget(msg, list_area);
    } else {
        let items: Vec<ListItem> = state
            .entries
            .iter()
            .enumerate()
            .map(|(i, se)| {
                let progress_str = if se.progress > 0 {
                    format!("{:>3}%", se.progress)
                } else {
                    "    ".to_string()
                };
                let author_str = if se.entry.author.is_empty() {
                    String::new()
                } else {
                    format!("  — {}", se.entry.author)
                };
                let label = format!("  {} {}{}  ", progress_str, se.entry.title, author_str);

                let style = if i == state.selected {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                ListItem::new(Line::styled(label, style))
            })
            .collect();

        let sort_label = match state.sort {
            SortOrder::Title => "título",
            SortOrder::LastRead => "última lectura",
        };
        let title = format!(" Library ({} libros, orden: {}) ", state.entries.len(), sort_label);
        let list = List::new(items).block(Block::default().title(title).borders(Borders::ALL));
        f.render_widget(list, list_area);
    }

    let status = " [↑↓/jk] navegar  [Enter] abrir  [s] cambiar orden  [q] salir ";
    let status_line = Line::from(Span::styled(
        status,
        Style::default().add_modifier(Modifier::REVERSED),
    ));
    f.render_widget(Paragraph::new(status_line), status_area);
}

fn build_entries(
    mut raw: Vec<LibraryEntry>,
    lib_state: &LibraryState,
    sort: SortOrder,
) -> Vec<SelectorEntry> {
    match sort {
        SortOrder::Title => {
            raw.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        }
        SortOrder::LastRead => {
            raw.sort_by(|a, b| {
                let pos_a = lib_state.book_state(&a.book_id).last_position;
                let pos_b = lib_state.book_state(&b.book_id).last_position;
                // Books with any progress come first (by position descending), unread last
                pos_b.cmp(&pos_a)
            });
        }
    }

    raw.into_iter()
        .map(|entry| {
            let book_st = lib_state.book_state(&entry.book_id);
            let progress = if book_st.total_lines > 0 {
                (book_st.last_position * 100 / book_st.total_lines).min(100)
            } else {
                0
            };
            SelectorEntry { progress, entry }
        })
        .collect()
}
