# epub_cli

Lector de libros EPUB en la terminal, escrito en Rust. Interfaz estilo `less` con soporte de biblioteca, marcadores y progreso guardado.

## Instalación

### Desde el código fuente

Requiere Rust 1.95+ (instalar con [rustup](https://rustup.rs)).

```bash
git clone <repo>
cd epub_cli
cargo install --path .
```

El binario queda disponible en `~/.cargo/bin/epub_cli`. Asegúrate de que esa ruta está en tu `PATH`.

### Build manual

```bash
cargo build --release
# Binario en: target/release/epub_cli
```

---

## Uso rápido

```bash
epub_cli libro.epub          # Abrir un archivo directamente
epub_cli                     # Abrir el selector de biblioteca
```

---

## Comandos

### Abrir un libro directamente

```bash
epub_cli <archivo.epub>
```

Abre el libro en el pager interactivo. Al salir, la posición se guarda automáticamente.

### Selector de biblioteca

```bash
epub_cli
```

Muestra todos los EPUBs de la carpeta configurada. Requiere haber configurado la biblioteca primero (ver más abajo).

### Gestión de biblioteca

```bash
epub_cli library add <ruta>   # Configurar carpeta de libros y escanear
epub_cli library scan         # Re-escanear y listar todos los libros
```

**Ejemplo:**
```bash
epub_cli library add ~/Books
epub_cli library add ~/Descargas/epub
```

La carpeta se escanea de forma recursiva. Los metadatos se almacenan en caché — solo se re-leen los archivos modificados.

### Exportar texto plano

```bash
epub_cli libro.epub --print            # Ancho de 80 columnas (por defecto)
epub_cli libro.epub --print --width 60 # Ancho personalizado
```

Útil para piping:
```bash
epub_cli libro.epub --print | grep "capítulo"
epub_cli libro.epub --print > libro.txt
```

---

## Controles del pager

### Navegación

| Tecla | Acción |
|-------|--------|
| `Space` / `PageDown` / `Ctrl+F` | Avanzar una página |
| `b` / `PageUp` | Retroceder una página |
| `j` / `↓` | Bajar una línea |
| `k` / `↑` | Subir una línea |
| `g` / `Home` | Ir al inicio del libro |
| `G` / `End` | Ir al final del libro |
| `n` | Siguiente capítulo |
| `p` | Capítulo anterior |
| `q` / `Esc` | Salir (guarda posición) |

### Marcadores

| Tecla | Acción |
|-------|--------|
| `m` | Crear marcador en la posición actual |
| `'` | Abrir lista de marcadores |

**Crear un marcador:** pulsa `m`, escribe un nombre (o deja vacío para usar el número de línea) y pulsa `Enter`. Pulsa `Esc` para cancelar.

**Lista de marcadores (`'`):**

| Tecla | Acción |
|-------|--------|
| `j` / `↓` | Mover selección hacia abajo |
| `k` / `↑` | Mover selección hacia arriba |
| `Enter` | Saltar al marcador seleccionado |
| `d` | Borrar el marcador seleccionado |
| `Esc` / `q` | Cerrar la lista |

---

## Controles del selector de biblioteca

| Tecla | Acción |
|-------|--------|
| `j` / `↓` | Libro siguiente |
| `k` / `↑` | Libro anterior |
| `g` / `Home` | Primer libro |
| `G` / `End` | Último libro |
| `Enter` | Abrir libro seleccionado |
| `s` | Alternar orden (título / última lectura) |
| `q` / `Esc` | Salir |

Cada libro muestra su porcentaje de progreso (`XX%`) una vez que ha sido abierto al menos una vez.

---

## Archivos de datos

| Archivo | Contenido |
|---------|-----------|
| `~/.config/epub_cli/config.toml` | Configuración (ruta de biblioteca) |
| `~/.local/share/epub_cli/state.json` | Progreso y marcadores por libro |
| `~/.local/share/epub_cli/library_cache.json` | Caché de metadatos de la biblioteca |

El identificador de cada libro se calcula con SHA-256 del título y autor, por lo que el progreso es independiente de la ubicación del archivo en disco.

---

## Flujo de trabajo típico

```bash
# Primera vez: configurar biblioteca
epub_cli library add ~/Books

# Abrir el selector y elegir un libro
epub_cli

# O abrir directamente
epub_cli ~/Books/moby-dick.epub

# Al salir la posición queda guardada.
# La próxima vez que abras el mismo libro,
# retomará desde donde lo dejaste.
```

---

## Limitaciones conocidas

- **Imágenes:** se omiten; el pager solo muestra texto.
- **EPUBs con DRM:** no compatibles (el DRM impide leer el contenido).
- **Codificación:** se asume UTF-8. La mayoría de EPUBs modernos la cumplen.
