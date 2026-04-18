use anyhow::Result;
use rbook::Epub;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::state::book_id;

#[derive(Serialize, Deserialize, Clone)]
pub struct LibraryEntry {
    pub path: String,
    pub mtime_secs: u64,
    pub title: String,
    pub author: String,
    pub book_id: String,
}

#[derive(Serialize, Deserialize, Default)]
struct LibraryCache {
    entries: Vec<LibraryEntry>,
}

fn cache_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("epub_cli").join("library_cache.json"))
}

impl LibraryCache {
    fn load() -> Self {
        cache_path()
            .and_then(|p| fs::read_to_string(&p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self) -> Result<()> {
        if let Some(path) = cache_path() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&path, serde_json::to_string_pretty(self)?)?;
        }
        Ok(())
    }
}

pub fn scan(library_path: &Path) -> Result<Vec<LibraryEntry>> {
    let cache = LibraryCache::load();
    let by_path: HashMap<String, LibraryEntry> =
        cache.entries.into_iter().map(|e| (e.path.clone(), e)).collect();

    let mut entries = Vec::new();
    collect_epubs(library_path, &mut |path| {
        let path_str = path.to_string_lossy().to_string();
        let mtime = mtime_secs(&path).unwrap_or(0);

        if let Some(cached) = by_path.get(&path_str) {
            if cached.mtime_secs == mtime {
                entries.push(cached.clone());
                return;
            }
        }

        if let Some(entry) = read_metadata(&path, mtime) {
            entries.push(entry);
        }
    });

    let _ = LibraryCache { entries: entries.clone() }.save();

    entries.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(entries)
}

fn collect_epubs(dir: &Path, cb: &mut impl FnMut(PathBuf)) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read_dir
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();

    for path in paths {
        if path.is_dir() {
            collect_epubs(&path, cb);
        } else if path.extension().and_then(|e| e.to_str()) == Some("epub") {
            cb(path);
        }
    }
}

fn mtime_secs(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

fn read_metadata(path: &Path, mtime: u64) -> Option<LibraryEntry> {
    let epub = Epub::options()
        .skip_toc(true)
        .skip_manifest(true)
        .skip_spine(true)
        .open(path)
        .ok()?;

    let title = epub
        .metadata()
        .title()
        .map(|t| t.value().to_string())
        .unwrap_or_else(|| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        });

    let author = epub
        .metadata()
        .creators()
        .next()
        .map(|c| c.value().to_string())
        .unwrap_or_default();

    let id = book_id(&title, &author);

    Some(LibraryEntry {
        path: path.to_string_lossy().to_string(),
        mtime_secs: mtime,
        title,
        author,
        book_id: id,
    })
}
