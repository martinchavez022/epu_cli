use anyhow::{Context, Result};
use rbook::Epub;
use std::collections::HashMap;
use std::path::Path;

pub struct Chapter {
    pub title: String,
    pub xhtml: String,
}

pub struct Book {
    pub title: String,
    pub author: String,
    pub chapters: Vec<Chapter>,
}

impl Book {
    pub fn open(path: &Path) -> Result<Self> {
        let epub = Epub::open(path)
            .with_context(|| format!("could not open EPUB at {}", path.display()))?;

        let title = epub
            .metadata()
            .title()
            .map(|t| t.value().to_string())
            .unwrap_or_else(|| "Untitled".to_string());

        let author = epub
            .metadata()
            .creators()
            .next()
            .map(|c| c.value().to_string())
            .unwrap_or_default();

        let mut titles_by_manifest_id: HashMap<String, String> = HashMap::new();
        if let Some(root) = epub.toc().contents() {
            for entry in root.flatten() {
                if let Some(manifest) = entry.manifest_entry() {
                    titles_by_manifest_id
                        .entry(manifest.id().to_string())
                        .or_insert_with(|| entry.label().to_string());
                }
            }
        }

        let mut chapters = Vec::new();
        for (idx, data_result) in epub.reader().enumerate() {
            let data = data_result.context("reading EPUB chapter")?;
            let manifest_id = data.manifest_entry().id().to_string();
            let title = titles_by_manifest_id
                .get(&manifest_id)
                .cloned()
                .unwrap_or_else(|| format!("Chapter {}", idx + 1));
            let xhtml = data.into_string();
            chapters.push(Chapter { title, xhtml });
        }

        Ok(Book {
            title,
            author,
            chapters,
        })
    }
}
