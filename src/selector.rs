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
    all_entries: Vec<SelectorEntry>,
    selected: usize,
    sort: SortOrder,
    query: String,
    searching: bool,
}

impl State {
    fn visible(&self) -> Vec<&SelectorEntry> {
        if self.query.is_empty() {
            self.all_entries.iter().collect()
        } else {
            let q = self.query.to_lowercase();
            self.all_entries
                .iter()
                .filter(|se| {
                    se.entry.title.to_lowercase().contains(&q)
                        || se.entry.author.to_lowercase().contains(&q)
                })
                .collect()
        }
    }
}

pub fn run(
    all_entries: Vec<LibraryEntry>,
    lib_state: &LibraryState,
) -> Result<SelectorResult> {
    let all_entries = build_entries(all_entries, lib_state, SortOrder::Title);
    let mut state = State {
        all_entries,
        selected: 0,
        sort: SortOrder::Title,
        query: String::new(),
        searching: false,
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
                if state.searching {
                    match (key.code, key.modifiers) {
                        (KeyCode::Esc, _) => {
                            state.query.clear();
                            state.searching = false;
                            state.selected = 0;
                        }
                        (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                            return Ok(SelectorResult::Quit);
                        }
                        (KeyCode::Backspace, _) => {
                            state.query.pop();
                            state.selected = 0;
                        }
                        (KeyCode::Enter, _) => {
                            let visible = state.visible();
                            if let Some(se) = visible.get(state.selected) {
                                return Ok(SelectorResult::Open(se.entry.path.clone()));
                            }
                        }
                        (KeyCode::Down | KeyCode::Char('j'), _) => {
                            let count = state.visible().len();
                            if count > 0 {
                                state.selected = (state.selected + 1).min(count - 1);
                            }
                        }
                        (KeyCode::Up | KeyCode::Char('k'), _) => {
                            state.selected = state.selected.saturating_sub(1);
                        }
                        (KeyCode::Char(c), KeyModifiers::NONE | KeyModifiers::SHIFT) => {
                            state.query.push(c);
                            state.selected = 0;
                        }
                        _ => {}
                    }
                } else {
                    let count = state.visible().len();
                    match (key.code, key.modifiers) {
                        (KeyCode::Char('q') | KeyCode::Esc, _)
                        | (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                            return Ok(SelectorResult::Quit);
                        }
                        (KeyCode::Char('/'), _) => {
                            state.searching = true;
                            state.query.clear();
                            state.selected = 0;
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
                            let visible = state.visible();
                            if let Some(se) = visible.get(state.selected) {
                                return Ok(SelectorResult::Open(se.entry.path.clone()));
                            }
                        }
                        (KeyCode::Char('s'), _) => {
                            state.sort = match state.sort {
                                SortOrder::Title => SortOrder::LastRead,
                                SortOrder::LastRead => SortOrder::Title,
                            };
                            let raw: Vec<LibraryEntry> = std::mem::take(&mut state.all_entries)
                                .into_iter()
                                .map(|e| e.entry)
                                .collect();
                            state.all_entries = build_entries(raw, lib_state, state.sort);
                            state.selected = 0;
                        }
                        _ => {}
                    }
                }
            }
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn draw(f: &mut Frame, state: &State) {
    let (list_area, search_area, status_area) = if state.searching {
        let areas = Layout::vertical([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(f.area());
        (areas[0], Some(areas[1]), areas[2])
    } else {
        let areas =
            Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(f.area());
        (areas[0], None, areas[1])
    };

    let visible = state.visible();

    if state.all_entries.is_empty() {
        let msg = Paragraph::new(Line::from(
            "  No EPUB files found. Use 'epub_cli library add <path>' to set a library folder.",
        ))
        .block(Block::default().title(" Library ").borders(Borders::ALL));
        f.render_widget(msg, list_area);
    } else {
        let items: Vec<ListItem> = visible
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
                let line = if i == state.selected {
                    let label = format!("  {} {}{}  ", progress_str, se.entry.title, author_str);
                    Line::styled(
                        label,
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    )
                } else {
                    Line::from(vec![
                        Span::raw(format!("  {} ", progress_str)),
                        Span::styled(
                            se.entry.title.clone(),
                            Style::default()
                                .fg(Color::Black)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::raw(format!("{}  ", author_str)),
                    ])
                };
                ListItem::new(line)
            })
            .collect();

        let sort_label = match state.sort {
            SortOrder::Title => "título",
            SortOrder::LastRead => "última lectura",
        };
        let count_label = if state.query.is_empty() {
            format!("{} libros", state.all_entries.len())
        } else {
            format!("{}/{} libros", visible.len(), state.all_entries.len())
        };
        let title = format!(" Library ({}, orden: {}) ", count_label, sort_label);
        let list = List::new(items).block(Block::default().title(title).borders(Borders::ALL));
        f.render_widget(list, list_area);
    }

    if let Some(area) = search_area {
        let search_line = Line::from(vec![
            Span::styled(" Buscar: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(state.query.as_str()),
            Span::styled("█", Style::default().fg(Color::Cyan)),
        ]);
        f.render_widget(Paragraph::new(search_line), area);
    }

    let status = if state.searching {
        " [↑↓/jk] navegar  [Enter] abrir  [Esc] cancelar búsqueda "
    } else {
        " [↑↓/jk] navegar  [Enter] abrir  [/] buscar  [s] orden  [q] salir "
    };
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
