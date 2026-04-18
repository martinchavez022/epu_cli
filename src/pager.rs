use anyhow::{Context, Result};
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    MouseEventKind,
};
use crossterm::execute;
use ratatui::{
    DefaultTerminal, Frame,
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
};
use std::time::{Duration, Instant};

use crate::book::Book;
use crate::state::{Bookmark, LibraryState};

const AUTOSAVE_SECS: u64 = 30;

struct Rendered {
    lines: Vec<String>,
    chapter_starts: Vec<usize>,
    chapter_titles: Vec<String>,
}

enum Mode {
    Reading,
    NamingBookmark { input: String },
    SelectingBookmark { selected: usize },
}

struct State {
    rendered: Rendered,
    top: usize,
    width: u16,
    mode: Mode,
}

pub fn run(book: Book, book_id: String, mut lib_state: LibraryState) -> Result<()> {
    let mut terminal = ratatui::try_init().context("initializing terminal")?;
    execute!(std::io::stdout(), EnableMouseCapture)?;
    let result = run_loop(&mut terminal, &book, &book_id, &mut lib_state);
    execute!(std::io::stdout(), DisableMouseCapture)?;
    ratatui::restore();
    let _ = lib_state.save();
    result
}

fn run_loop(
    terminal: &mut DefaultTerminal,
    book: &Book,
    book_id: &str,
    lib_state: &mut LibraryState,
) -> Result<()> {
    let book_title = book.title.clone();
    let initial_width = terminal.size()?.width;
    let rendered = render_book(book, initial_width);

    let saved = lib_state.book_state(book_id);
    let page_hint = (terminal.size()?.height as usize).saturating_sub(1).max(1);
    let max_top = rendered.lines.len().saturating_sub(page_hint);
    let initial_top = saved.last_position.min(max_top);

    let mut state = State {
        rendered,
        top: initial_top,
        width: initial_width,
        mode: Mode::Reading,
    };
    let mut last_save = Instant::now();

    loop {
        terminal.draw(|f| draw(f, &state, &book_title, lib_state, book_id))?;

        if !event::poll(Duration::from_millis(250))? {
            if last_save.elapsed() >= Duration::from_secs(AUTOSAVE_SECS) {
                lib_state.set_position(book_id, state.top, state.rendered.lines.len());
                let _ = lib_state.save();
                last_save = Instant::now();
            }
            continue;
        }

        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                let size = terminal.size()?;
                let page = (size.height as usize).saturating_sub(1).max(1);
                let total = state.rendered.lines.len();
                let max_top = total.saturating_sub(page);

                match &mut state.mode {
                    Mode::NamingBookmark { input } => {
                        match key.code {
                            KeyCode::Esc => state.mode = Mode::Reading,
                            KeyCode::Enter => {
                                let name = input.trim().to_string();
                                let bm_name = if name.is_empty() {
                                    format!("line {}", state.top)
                                } else {
                                    name
                                };
                                lib_state.add_bookmark(
                                    book_id,
                                    Bookmark { name: bm_name, line: state.top },
                                );
                                let _ = lib_state.save();
                                last_save = Instant::now();
                                state.mode = Mode::Reading;
                            }
                            KeyCode::Backspace => {
                                input.pop();
                            }
                            KeyCode::Char(c) => {
                                input.push(c);
                            }
                            _ => {}
                        }
                    }
                    Mode::SelectingBookmark { selected } => {
                        let bm_count = lib_state.bookmarks(book_id).len();
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') => state.mode = Mode::Reading,
                            KeyCode::Up | KeyCode::Char('k') => {
                                *selected = selected.saturating_sub(1);
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if bm_count > 0 {
                                    *selected = (*selected + 1).min(bm_count - 1);
                                }
                            }
                            KeyCode::Enter => {
                                let bms = lib_state.bookmarks(book_id);
                                if let Some(bm) = bms.get(*selected) {
                                    state.top = bm.line.min(max_top);
                                }
                                state.mode = Mode::Reading;
                            }
                            KeyCode::Char('d') => {
                                if bm_count > 0 {
                                    lib_state.remove_bookmark(book_id, *selected);
                                    let new_count = lib_state.bookmarks(book_id).len();
                                    if new_count == 0 {
                                        state.mode = Mode::Reading;
                                    } else if *selected >= new_count {
                                        *selected = new_count - 1;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    Mode::Reading => match (key.code, key.modifiers) {
                        (KeyCode::Char('q') | KeyCode::Esc, _)
                        | (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                            lib_state.set_position(book_id, state.top, state.rendered.lines.len());
                            break;
                        }
                        (KeyCode::Char(' ') | KeyCode::PageDown, _)
                        | (KeyCode::Char('f'), KeyModifiers::CONTROL) => {
                            state.top = (state.top + page).min(max_top);
                        }
                        (KeyCode::Char('b') | KeyCode::PageUp, _) => {
                            state.top = state.top.saturating_sub(page);
                        }
                        (KeyCode::Char('j') | KeyCode::Down, _) => {
                            state.top = (state.top + 1).min(max_top);
                        }
                        (KeyCode::Char('k') | KeyCode::Up, _) => {
                            state.top = state.top.saturating_sub(1);
                        }
                        (KeyCode::Char('g') | KeyCode::Home, _) => state.top = 0,
                        (KeyCode::Char('G') | KeyCode::End, _) => state.top = max_top,
                        (KeyCode::Char('n'), _) => {
                            if let Some(&start) = state
                                .rendered
                                .chapter_starts
                                .iter()
                                .find(|&&s| s > state.top)
                            {
                                state.top = start.min(max_top);
                            }
                        }
                        (KeyCode::Char('p'), _) => {
                            let target = state
                                .rendered
                                .chapter_starts
                                .iter()
                                .rev()
                                .find(|&&s| s < state.top)
                                .copied()
                                .unwrap_or(0);
                            state.top = target;
                        }
                        (KeyCode::Char('m'), _) => {
                            state.mode = Mode::NamingBookmark {
                                input: String::new(),
                            };
                        }
                        (KeyCode::Char('\''), _) => {
                            state.mode = Mode::SelectingBookmark { selected: 0 };
                        }
                        _ => {}
                    },
                }
            }
            Event::Mouse(mouse) => {
                let size = terminal.size()?;
                let page = (size.height as usize).saturating_sub(1).max(1);
                let max_top = state.rendered.lines.len().saturating_sub(page);
                match mouse.kind {
                    MouseEventKind::ScrollDown => {
                        state.top = (state.top + 3).min(max_top);
                    }
                    MouseEventKind::ScrollUp => {
                        state.top = state.top.saturating_sub(3);
                    }
                    _ => {}
                }
            }
            Event::Resize(w, _) if w != state.width => {
                let prev_total = state.rendered.lines.len().max(1);
                let fraction = state.top as f64 / prev_total as f64;
                let new_rendered = render_book(book, w);
                let new_total = new_rendered.lines.len();
                let size = terminal.size()?;
                let page = (size.height as usize).saturating_sub(1).max(1);
                let max_top = new_total.saturating_sub(page);
                state.rendered = new_rendered;
                state.width = w;
                state.top = ((fraction * new_total as f64) as usize).min(max_top);
            }
            _ => {}
        }
    }
    Ok(())
}

fn draw(
    f: &mut Frame,
    state: &State,
    book_title: &str,
    lib_state: &LibraryState,
    book_id: &str,
) {
    let layout = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(f.area());
    let body_area = layout[0];
    let status_area = layout[1];

    match &state.mode {
        Mode::SelectingBookmark { selected } => {
            draw_bookmark_list(f, body_area, lib_state, book_id, *selected);
        }
        _ => {
            let page = body_area.height as usize;
            let total = state.rendered.lines.len();
            let end = (state.top + page).min(total);
            let body_lines: Vec<Line> = state.rendered.lines[state.top..end]
                .iter()
                .map(|s| Line::from(s.as_str()))
                .collect();
            f.render_widget(Paragraph::new(body_lines), body_area);
        }
    }

    draw_status(f, status_area, state, book_title);
}

fn draw_bookmark_list(
    f: &mut Frame,
    area: ratatui::layout::Rect,
    lib_state: &LibraryState,
    book_id: &str,
    selected: usize,
) {
    let bookmarks = lib_state.bookmarks(book_id);

    let items: Vec<ListItem> = if bookmarks.is_empty() {
        vec![ListItem::new("  No bookmarks yet. Press Esc to go back.")]
    } else {
        bookmarks
            .iter()
            .enumerate()
            .map(|(i, bm)| {
                let label = format!("  {} — line {}", bm.name, bm.line);
                let style = if i == selected {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Yellow)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                ListItem::new(Line::styled(label, style))
            })
            .collect()
    };

    let list = List::new(items).block(
        Block::default()
            .title(" Bookmarks — Enter:jump  d:delete  Esc:cancel ")
            .borders(Borders::ALL),
    );
    f.render_widget(list, area);
}

fn draw_status(f: &mut Frame, area: ratatui::layout::Rect, state: &State, book_title: &str) {
    let status = match &state.mode {
        Mode::NamingBookmark { input } => {
            format!(" Bookmark name: {}_ ", input)
        }
        Mode::SelectingBookmark { .. } => {
            " BOOKMARKS  [↑↓/jk]navigate  [Enter]jump  [d]delete  [Esc]cancel ".to_string()
        }
        Mode::Reading => {
            let page = (f.area().height as usize).saturating_sub(1).max(1);
            let total = state.rendered.lines.len();
            let percent = if total == 0 {
                100
            } else {
                ((state.top + page).min(total) * 100 / total).min(100)
            };
            let chapter_idx = chapter_at(&state.rendered.chapter_starts, state.top);
            let total_chapters = state.rendered.chapter_starts.len().max(1);
            let chapter_title = state
                .rendered
                .chapter_titles
                .get(chapter_idx)
                .cloned()
                .unwrap_or_default();

            let title_suffix = if chapter_title.is_empty() {
                String::new()
            } else {
                format!(" — {}", chapter_title)
            };
            let book_prefix = if book_title.is_empty() {
                String::new()
            } else {
                format!(" {} ·", book_title)
            };
            format!(
                "{} :{:>3}%  Ch {}/{}{}  [q]uit [spc]page [n/p]chap [m]ark [']list ",
                book_prefix,
                percent,
                chapter_idx + 1,
                total_chapters,
                title_suffix
            )
        }
    };

    let style = match &state.mode {
        Mode::NamingBookmark { .. } => Style::default().fg(Color::Black).bg(Color::Yellow),
        _ => Style::default().add_modifier(Modifier::REVERSED),
    };

    let status_line = Line::from(Span::styled(status, style));
    f.render_widget(Paragraph::new(status_line), area);
}

fn chapter_at(starts: &[usize], top: usize) -> usize {
    let mut idx = 0;
    for (i, &s) in starts.iter().enumerate() {
        if s <= top {
            idx = i;
        } else {
            break;
        }
    }
    idx
}

fn render_book(book: &Book, width: u16) -> Rendered {
    let w = (width.saturating_sub(2).max(20)) as usize;
    let mut lines: Vec<String> = Vec::new();
    let mut chapter_starts: Vec<usize> = Vec::new();
    let mut chapter_titles: Vec<String> = Vec::new();

    for ch in &book.chapters {
        chapter_starts.push(lines.len());
        chapter_titles.push(ch.title.clone());
        if let Ok(rendered) = html2text::from_read(ch.xhtml.as_bytes(), w) {
            for line in rendered.lines() {
                lines.push(line.to_string());
            }
        }
        lines.push(String::new());
    }

    Rendered {
        lines,
        chapter_starts,
        chapter_titles,
    }
}
