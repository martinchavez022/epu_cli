use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Bookmark {
    pub name: String,
    pub line: usize,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct BookState {
    pub last_position: usize,
    pub total_lines: usize,
    pub bookmarks: Vec<Bookmark>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct LibraryState {
    books: HashMap<String, BookState>,
}

pub fn book_id(title: &str, author: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(title.as_bytes());
    hasher.update(b"\0");
    hasher.update(author.as_bytes());
    let result = hasher.finalize();
    let hex: String = result.iter().map(|b| format!("{:02x}", b)).collect();
    hex[..16].to_string()
}

fn state_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("epub_cli").join("state.json"))
}

impl LibraryState {
    pub fn load() -> Self {
        state_path()
            .and_then(|p| fs::read_to_string(&p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path = state_path().context("no data directory available")?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("creating state directory")?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json)?;
        Ok(())
    }

    pub fn book_state(&self, id: &str) -> BookState {
        self.books.get(id).cloned().unwrap_or_default()
    }

    pub fn set_position(&mut self, id: &str, line: usize, total_lines: usize) {
        let state = self.books.entry(id.to_string()).or_default();
        state.last_position = line;
        if total_lines > 0 {
            state.total_lines = total_lines;
        }
    }

    pub fn add_bookmark(&mut self, id: &str, bm: Bookmark) {
        self.books
            .entry(id.to_string())
            .or_default()
            .bookmarks
            .push(bm);
    }

    pub fn remove_bookmark(&mut self, id: &str, idx: usize) {
        if let Some(book) = self.books.get_mut(id) {
            if idx < book.bookmarks.len() {
                book.bookmarks.remove(idx);
            }
        }
    }

    pub fn bookmarks(&self, id: &str) -> Vec<Bookmark> {
        self.books
            .get(id)
            .map(|b| b.bookmarks.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn book_id_is_deterministic_and_16_chars() {
        let id1 = book_id("Alice in Wonderland", "Lewis Carroll");
        let id2 = book_id("Alice in Wonderland", "Lewis Carroll");
        assert_eq!(id1, id2);
        assert_eq!(id1.len(), 16);
    }

    #[test]
    fn book_id_differs_for_different_books() {
        let id1 = book_id("Alice in Wonderland", "Lewis Carroll");
        let id2 = book_id("Moby Dick", "Herman Melville");
        assert_ne!(id1, id2);
    }

    #[test]
    fn library_state_position_and_bookmarks() {
        let mut state = LibraryState::default();
        let id = "testbook";

        assert_eq!(state.book_state(id).last_position, 0);
        assert!(state.bookmarks(id).is_empty());

        state.set_position(id, 42, 200);
        assert_eq!(state.book_state(id).last_position, 42);

        state.add_bookmark(id, Bookmark { name: "ch2".to_string(), line: 100 });
        state.add_bookmark(id, Bookmark { name: "ch5".to_string(), line: 300 });
        assert_eq!(state.bookmarks(id).len(), 2);

        state.remove_bookmark(id, 0);
        let bms = state.bookmarks(id);
        assert_eq!(bms.len(), 1);
        assert_eq!(bms[0].name, "ch5");
    }

    #[test]
    fn library_state_roundtrips_json() {
        let mut state = LibraryState::default();
        state.set_position("abc", 99, 500);
        state.add_bookmark("abc", Bookmark { name: "mid".to_string(), line: 50 });

        let json = serde_json::to_string(&state).unwrap();
        let restored: LibraryState = serde_json::from_str(&json).unwrap();

        assert_eq!(restored.book_state("abc").last_position, 99);
        assert_eq!(restored.bookmarks("abc")[0].name, "mid");
    }
}
