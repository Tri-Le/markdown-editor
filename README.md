# MDown — Markdown Editor & Viewer (Rust)

**MDown** is a native desktop Markdown editor and viewer written in pure **Rust** (`eframe` / `egui`).

<p align="center">
  <img src="assets/logo.png" alt="MDown Logo" width="128" />
</p>

## Features

### Three view modes
1. **Editor** (`Ctrl+1`) — Plain text editor with a monospace font, line numbers, a formatting toolbar, and find (`Ctrl+F`).
2. **Split View** (`Ctrl+2`) — Editor on the left, live preview on the right. Drag the divider to resize (double-click to reset to 50/50).
3. **View Only** (`Ctrl+3`) — Fully formatted, centered reading layout.

### Markdown rendering
- Headings `H1`–`H6`, **bold**, *italic*, ***bold italic***, ~~strikethrough~~, `inline code`.
- Fenced code blocks with **syntax highlighting** (via `syntect`) and a **Copy** button.
- GFM tables with column alignment, nested lists, blockquotes, horizontal rules, clickable links, and local images.
- Task lists (`- [ ]` / `- [x]`): click checkboxes in the preview to update the Markdown source.
- Light / Dark themes, zoom (`Ctrl++` / `Ctrl+-` / `Ctrl+0`), drag-and-drop of `.md` files, and unsaved-changes prompts.

### Menus
- **File** — New, Open..., Save, Save As..., Exit
- **View** — Editor / Split View / View Only, Line Numbers, Dark Theme, Zoom
- **Help** — **Sample MD** (opens a built-in sample document showcasing supported syntax), Keyboard Shortcuts, About MDown

The app starts with an empty document. The sample content lives in `src/sample.md` and is embedded into the binary.

## Logo
- `assets/logo.svg` — Vector source.
- `assets/logo.png` — 512×512 PNG.
- `assets/icon.ico` — 256×256 Windows icon (embedded into the `.exe` by `build.rs`).

The logo is also drawn as vector shapes inside the app (`src/logo.rs`).

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+1` / `Ctrl+2` / `Ctrl+3` | Editor / Split View / View Only |
| `Ctrl+N` / `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` | New / Open / Save / Save As |
| `Ctrl+B` / `Ctrl+I` | Bold / Italic |
| `Ctrl+F` | Find in document |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / out / reset |

## Build & run

```powershell
cargo test
cargo run --release
```

The standalone executable is produced at `target\release\mdown.exe`.

Open a file directly from the command line:
```powershell
.\target\release\mdown.exe path\to\document.md
```
