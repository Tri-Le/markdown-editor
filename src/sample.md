# Welcome to MDown

**MDown** is a Markdown editor and viewer written entirely in **Rust** (`eframe` / `egui`).

## Three view modes

Switch between modes with the toolbar switcher, the **View** menu, or keyboard shortcuts:

1. **Editor** (`Ctrl+1`) — A plain text editor with line numbers, a formatting toolbar, and find.
2. **Split View** (`Ctrl+2`) — Editor on the left, live preview on the right. Drag the divider to resize it (double-click to reset to 50/50).
3. **View Only** (`Ctrl+3`) — Fully formatted, distraction-free reading layout.

## Task lists (clickable in the preview)

- [x] Design a white logo with a black uppercase **M** whose center **V** is detached into a downward arrow
- [x] Support *Editor*, *Split View*, and *View Only* modes
- [x] Light / Dark themes and crisp Unicode text rendering
- [ ] Open your own `.md` file with `Ctrl+O` or drag and drop it onto this window

## Keyboard shortcuts

| Shortcut | Action | Category |
|:---------|:-------|:--------:|
| `Ctrl+1` / `2` / `3` | Switch view mode | View |
| `Ctrl+N` / `O` / `S` | New / Open / Save | File |
| `Ctrl+Shift+S` | Save As | File |
| `Ctrl+B` / `I` | Bold / Italic | Format |
| `Ctrl+F` | Find in document | Editor |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / out / reset | View |

## Code blocks (syntax highlighting)

```rust
fn main() {
    let modes = ["Editor", "Split View", "View Only"];
    for (idx, mode) in modes.iter().enumerate() {
        println!("{}. {}", idx + 1, mode);
    }
}
```

## Text formatting

You can write **bold**, *italic*, ***bold italic***, ~~strikethrough~~, and `inline code`.

> **Tip:** Switch to **View Only** (`Ctrl+3`) for a clean reading layout, or drag the divider in **Split View** (`Ctrl+2`) to adjust the panes.

---

Learn more about the syntax at the [CommonMark Spec](https://commonmark.org/), or start editing this document right now!
