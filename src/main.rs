mod book;
mod config;
mod library;
mod pager;
mod selector;
mod state;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "epub_cli",
    about = "Lector de libros EPUB en la terminal",
    long_about = "Sin argumentos abre el selector de biblioteca.\n\
                  Con un archivo EPUB lo abre directamente."
)]
struct Cli {
    /// Archivo EPUB a abrir directamente (opcional)
    file: Option<PathBuf>,

    /// Imprimir texto plano a stdout y salir (sin TUI)
    #[arg(long, requires = "file")]
    print: bool,

    /// Ancho de columna para --print
    #[arg(long, default_value_t = 80)]
    width: u16,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Gestionar la biblioteca de libros
    Library {
        #[command(subcommand)]
        action: LibraryAction,
    },
}

#[derive(Subcommand)]
enum LibraryAction {
    /// Establecer la carpeta de la biblioteca y escanear
    Add {
        /// Ruta a la carpeta con archivos EPUB
        path: PathBuf,
    },
    /// Forzar re-escaneo de la biblioteca
    Scan,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    // Subcomando de biblioteca
    if let Some(Command::Library { action }) = cli.command {
        let mut cfg = config::Config::load();
        match action {
            LibraryAction::Add { path } => {
                let canonical = path
                    .canonicalize()
                    .unwrap_or_else(|_| path.clone());
                cfg.set_library_path(&canonical);
                cfg.save()?;
                println!("Biblioteca configurada en: {}", canonical.display());
                println!("Escaneando...");
                let entries = library::scan(&canonical)?;
                println!("Encontrados {} libros.", entries.len());
            }
            LibraryAction::Scan => {
                let library_path = cfg
                    .resolved_library_path()
                    .ok_or_else(|| anyhow::anyhow!("No hay biblioteca configurada. Usa: epub_cli library add <ruta>"))?;
                println!("Escaneando {}...", library_path.display());
                let entries = library::scan(&library_path)?;
                println!("Encontrados {} libros:", entries.len());
                for e in &entries {
                    println!("  {} — {}", e.title, e.author);
                }
            }
        }
        return Ok(());
    }

    // Abrir archivo directamente
    if let Some(ref path) = cli.file {
        let book = book::Book::open(path)?;

        if cli.print {
            println!("# {}", book.title);
            if !book.author.is_empty() {
                println!("_by {}_", book.author);
            }
            println!();
            for chapter in &book.chapters {
                println!("## {}", chapter.title);
                println!();
                let text = html2text::from_read(chapter.xhtml.as_bytes(), cli.width as usize)
                    .unwrap_or_default();
                println!("{}", text);
            }
            return Ok(());
        }

        let book_id = state::book_id(&book.title, &book.author);
        let lib_state = state::LibraryState::load();
        return pager::run(book, book_id, lib_state);
    }

    // Sin argumentos: abrir selector de biblioteca
    let cfg = config::Config::load();
    let library_path = cfg.resolved_library_path().ok_or_else(|| {
        anyhow::anyhow!(
            "No hay biblioteca configurada.\n\
             Usa: epub_cli library add <ruta>  para configurar una carpeta con EPUBs,\n\
             o:   epub_cli <archivo.epub>       para abrir un libro directamente."
        )
    })?;

    let entries = library::scan(&library_path)?;
    let lib_state = state::LibraryState::load();

    match selector::run(entries, &lib_state)? {
        selector::SelectorResult::Open(path) => {
            let book = book::Book::open(std::path::Path::new(&path))?;
            let book_id = state::book_id(&book.title, &book.author);
            let lib_state = state::LibraryState::load();
            pager::run(book, book_id, lib_state)?;
        }
        selector::SelectorResult::Quit => {}
    }

    Ok(())
}
