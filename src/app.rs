use crate::fonts;
use crate::logo;
use crate::markdown::{MarkdownRenderer, PreviewAction};
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Id, Key, Margin,
    Modifiers, RichText, ScrollArea, Sense, Stroke, TextEdit, Vec2,
    text::{CCursor, CCursorRange},
    widgets::text_edit::TextEditState,
};
use std::path::PathBuf;

/// Built-in sample document, available from Help > Sample MD.
const SAMPLE_MD: &str = include_str!("sample.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Editor,
    SplitView,
    ViewOnly,
}

impl ViewMode {
    fn label(self) -> &'static str {
        match self {
            ViewMode::Editor => "Editor",
            ViewMode::SplitView => "Split View",
            ViewMode::ViewOnly => "View Only",
        }
    }
}

enum PendingAction {
    NewFile,
    OpenFile,
    OpenPath(PathBuf),
    OpenSample,
    CloseWindow,
}

pub struct MarkdownApp {
    content: String,
    saved_content: String,
    current_file: Option<PathBuf>,
    mode: ViewMode,
    dark_mode: bool,
    zoom: f32,
    split_ratio: f32,
    show_line_numbers: bool,
    show_find_bar: bool,
    find_query: String,
    show_about: bool,
    show_shortcuts: bool,
    status_message: Option<(String, f64)>,
    pending_action: Option<PendingAction>,
    allow_close: bool,
    renderer: MarkdownRenderer,
    editor_id: Id,
    last_selection: Option<CCursorRange>,
}

impl MarkdownApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        fonts::configure_fonts(&cc.egui_ctx);

        let mut app = Self {
            content: String::new(),
            saved_content: String::new(),
            current_file: None,
            mode: ViewMode::SplitView,
            dark_mode: false,
            zoom: 1.0,
            split_ratio: 0.5,
            show_line_numbers: true,
            show_find_bar: false,
            find_query: String::new(),
            show_about: false,
            show_shortcuts: false,
            status_message: None,
            pending_action: None,
            allow_close: false,
            renderer: MarkdownRenderer::new(),
            editor_id: Id::new("mdown_text_editor"),
            last_selection: None,
        };

        app.apply_theme(&cc.egui_ctx);

        if let Some(path) = initial_file {
            app.load_file(path, 0.0);
        }

        app
    }

    fn is_dirty(&self) -> bool {
        self.content != self.saved_content
    }

    fn display_filename(&self) -> String {
        match &self.current_file {
            Some(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string()),
            None => "Untitled.md".to_owned(),
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, now: f64) {
        self.status_message = Some((msg.into(), now));
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark_mode {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        if self.dark_mode {
            visuals.panel_fill = Color32::from_rgb(24, 27, 33);
            visuals.extreme_bg_color = Color32::from_rgb(20, 22, 27);
            visuals.faint_bg_color = Color32::from_rgb(31, 35, 43);
            visuals.window_fill = Color32::from_rgb(30, 34, 42);
            visuals.selection.bg_fill = Color32::from_rgb(45, 92, 160);
        } else {
            visuals.panel_fill = Color32::from_rgb(248, 249, 251);
            visuals.extreme_bg_color = Color32::WHITE;
            visuals.faint_bg_color = Color32::from_rgb(241, 244, 248);
            visuals.window_fill = Color32::WHITE;
            visuals.selection.bg_fill = Color32::from_rgb(198, 223, 255);
            visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(9, 105, 218));
        }

        ctx.set_visuals(visuals);
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.dark_mode = !self.dark_mode;
        self.apply_theme(ctx);
    }

    fn update_window_title(&self, ctx: &egui::Context) {
        let dirty = if self.is_dirty() { "• " } else { "" };
        let title = format!(
            "{}{} — MDown ({})",
            dirty,
            self.display_filename(),
            self.mode.label()
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    // -----------------------------------------------------------------------
    // File operations
    // -----------------------------------------------------------------------

    fn request_new_file(&mut self, now: f64) {
        if self.is_dirty() {
            self.pending_action = Some(PendingAction::NewFile);
        } else {
            self.do_new_file(now);
        }
    }

    fn do_new_file(&mut self, now: f64) {
        self.content.clear();
        self.saved_content.clear();
        self.current_file = None;
        self.last_selection = None;
        self.renderer.clear_image_cache();
        self.set_status("New document created", now);
    }

    fn request_open_sample(&mut self, now: f64) {
        if self.is_dirty() {
            self.pending_action = Some(PendingAction::OpenSample);
        } else {
            self.do_open_sample(now);
        }
    }

    /// Opens the built-in sample as a new, untitled document.
    fn do_open_sample(&mut self, now: f64) {
        let sample = SAMPLE_MD.replace("\r\n", "\n");
        self.content = sample.clone();
        self.saved_content = sample;
        self.current_file = None;
        self.last_selection = None;
        self.renderer.clear_image_cache();
        self.set_status("Opened sample Markdown document", now);
    }

    fn request_open_file(&mut self, now: f64) {
        if self.is_dirty() {
            self.pending_action = Some(PendingAction::OpenFile);
        } else {
            self.do_open_dialog(now);
        }
    }

    fn do_open_dialog(&mut self, now: f64) {
        let dialog = rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown", "mdown", "mkd"])
            .add_filter("Text", &["txt"])
            .add_filter("All files", &["*"]);

        if let Some(path) = dialog.pick_file() {
            self.load_file(path, now);
        }
    }

    fn load_file(&mut self, path: PathBuf, now: f64) {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                // Normalize CRLF to LF for consistent cursor/range math in egui
                let normalized = text.replace("\r\n", "\n");
                self.content = normalized.clone();
                self.saved_content = normalized;
                self.current_file = Some(path.clone());
                self.last_selection = None;
                self.renderer.clear_image_cache();
                self.set_status(format!("Opened: {}", path.display()), now);
            }
            Err(err) => {
                self.set_status(format!("Failed to open file: {err}"), now);
            }
        }
    }

    fn save_file(&mut self, now: f64) -> bool {
        if let Some(path) = self.current_file.clone() {
            self.write_file(path, now)
        } else {
            self.save_file_as(now)
        }
    }

    fn save_file_as(&mut self, now: f64) -> bool {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown"])
            .add_filter("Text", &["txt"]);

        if let Some(cur) = &self.current_file {
            if let Some(parent) = cur.parent() {
                dialog = dialog.set_directory(parent);
            }
            if let Some(name) = cur.file_name() {
                dialog = dialog.set_file_name(name.to_string_lossy());
            }
        } else {
            dialog = dialog.set_file_name("untitled.md");
        }

        if let Some(path) = dialog.save_file() {
            self.write_file(path, now)
        } else {
            false
        }
    }

    fn write_file(&mut self, path: PathBuf, now: f64) -> bool {
        match std::fs::write(&path, &self.content) {
            Ok(()) => {
                self.saved_content = self.content.clone();
                self.current_file = Some(path.clone());
                self.set_status(format!("Saved: {}", path.display()), now);
                true
            }
            Err(err) => {
                self.set_status(format!("Failed to save file: {err}"), now);
                false
            }
        }
    }

    fn request_exit(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    // -----------------------------------------------------------------------
    // Formatting helpers (character-index based, safe for multi-byte UTF-8)
    // -----------------------------------------------------------------------

    fn char_to_byte_index(s: &str, char_idx: usize) -> usize {
        s.char_indices()
            .nth(char_idx)
            .map(|(byte_idx, _)| byte_idx)
            .unwrap_or(s.len())
    }

    fn wrap_selection(&mut self, ctx: &egui::Context, prefix: &str, suffix: &str, placeholder: &str) {
        let range = self.last_selection.unwrap_or_else(|| {
            let end = self.content.chars().count();
            CCursorRange::one(CCursor::new(end))
        });

        let [min_c, max_c] = range.sorted();
        let start_b = Self::char_to_byte_index(&self.content, min_c.index);
        let end_b = Self::char_to_byte_index(&self.content, max_c.index);

        let selected = self.content[start_b..end_b].to_owned();
        let inner = if selected.is_empty() {
            placeholder.to_owned()
        } else {
            selected
        };
        let replacement = format!("{prefix}{inner}{suffix}");
        self.content.replace_range(start_b..end_b, &replacement);

        let new_start_char = min_c.index + prefix.chars().count();
        let new_end_char = new_start_char + inner.chars().count();
        self.set_editor_selection(ctx, new_start_char, new_end_char);
    }

    fn insert_line_prefix(&mut self, ctx: &egui::Context, prefix: &str) {
        let cursor_char = self
            .last_selection
            .map(|r| r.sorted()[0].index)
            .unwrap_or_else(|| self.content.chars().count());

        let cursor_byte = Self::char_to_byte_index(&self.content, cursor_char);
        let line_start_byte = self.content[..cursor_byte]
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0);

        self.content.insert_str(line_start_byte, prefix);
        let new_pos = cursor_char + prefix.chars().count();
        self.set_editor_selection(ctx, new_pos, new_pos);
    }

    fn insert_block_snippet(&mut self, ctx: &egui::Context, snippet: &str) {
        let cursor_char = self
            .last_selection
            .map(|r| r.sorted()[1].index)
            .unwrap_or_else(|| self.content.chars().count());

        let byte_idx = Self::char_to_byte_index(&self.content, cursor_char);
        let needs_leading_newline = byte_idx > 0 && !self.content[..byte_idx].ends_with('\n');
        let insertion = if needs_leading_newline {
            format!("\n{snippet}")
        } else {
            snippet.to_owned()
        };

        self.content.insert_str(byte_idx, &insertion);
        let new_pos = cursor_char + insertion.chars().count();
        self.set_editor_selection(ctx, new_pos, new_pos);
    }

    fn set_editor_selection(&mut self, ctx: &egui::Context, start_char: usize, end_char: usize) {
        let range = CCursorRange::two(CCursor::new(start_char), CCursor::new(end_char));
        self.last_selection = Some(range);
        if let Some(mut state) = TextEditState::load(ctx, self.editor_id) {
            state.cursor.set_char_range(Some(range));
            state.store(ctx, self.editor_id);
        }
        ctx.memory_mut(|m| m.request_focus(self.editor_id));
    }

    fn apply_preview_actions(&mut self, actions: Vec<PreviewAction>) {
        // Apply from the end backwards so byte offsets stay valid if multiple actions occur.
        let mut sorted = actions;
        sorted.sort_by(|a, b| {
            let PreviewAction::ToggleTask { range: ra, .. } = a;
            let PreviewAction::ToggleTask { range: rb, .. } = b;
            rb.start.cmp(&ra.start)
        });

        for action in sorted {
            let PreviewAction::ToggleTask { range, new_checked } = action;
            if range.end <= self.content.len()
                && self.content.is_char_boundary(range.start)
                && self.content.is_char_boundary(range.end)
            {
                let replacement = if new_checked { "[x]" } else { "[ ]" };
                self.content.replace_range(range, replacement);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Keyboard shortcuts & drag-and-drop
    // -----------------------------------------------------------------------

    fn handle_shortcuts(&mut self, ctx: &egui::Context, now: f64) {
        let mut new_file = false;
        let mut open_file = false;
        let mut save = false;
        let mut save_as = false;
        let mut switch_mode = None;
        let mut toggle_find = false;
        let mut zoom_delta = 0.0f32;
        let mut reset_zoom = false;
        let mut fmt_bold = false;
        let mut fmt_italic = false;

        ctx.input_mut(|i| {
            let cmd = Modifiers::COMMAND;
            let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;

            if i.consume_key(cmd, Key::Num1) {
                switch_mode = Some(ViewMode::Editor);
            }
            if i.consume_key(cmd, Key::Num2) {
                switch_mode = Some(ViewMode::SplitView);
            }
            if i.consume_key(cmd, Key::Num3) {
                switch_mode = Some(ViewMode::ViewOnly);
            }
            if i.consume_key(cmd, Key::N) {
                new_file = true;
            }
            if i.consume_key(cmd, Key::O) {
                open_file = true;
            }
            if i.consume_key(cmd_shift, Key::S) {
                save_as = true;
            } else if i.consume_key(cmd, Key::S) {
                save = true;
            }
            if i.consume_key(cmd, Key::F) && self.mode != ViewMode::ViewOnly {
                toggle_find = true;
            }
            if i.consume_key(cmd, Key::Equals) || i.consume_key(cmd, Key::Plus) {
                zoom_delta += 0.1;
            }
            if i.consume_key(cmd, Key::Minus) {
                zoom_delta -= 0.1;
            }
            if i.consume_key(cmd, Key::Num0) {
                reset_zoom = true;
            }
            if self.mode != ViewMode::ViewOnly {
                if i.consume_key(cmd, Key::B) {
                    fmt_bold = true;
                }
                if i.consume_key(cmd, Key::I) {
                    fmt_italic = true;
                }
            }
        });

        if let Some(m) = switch_mode {
            self.mode = m;
        }
        if new_file {
            self.request_new_file(now);
        }
        if open_file {
            self.request_open_file(now);
        }
        if save {
            self.save_file(now);
        }
        if save_as {
            self.save_file_as(now);
        }
        if toggle_find {
            self.show_find_bar = !self.show_find_bar;
        }
        if zoom_delta != 0.0 {
            self.zoom = (self.zoom + zoom_delta).clamp(0.7, 2.0);
        }
        if reset_zoom {
            self.zoom = 1.0;
        }
        if fmt_bold {
            self.wrap_selection(ctx, "**", "**", "bold text");
        }
        if fmt_italic {
            self.wrap_selection(ctx, "*", "*", "italic text");
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context, now: f64) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });

        if let Some(path) = dropped.into_iter().next() {
            if self.is_dirty() {
                self.pending_action = Some(PendingAction::OpenPath(path));
            } else {
                self.load_file(path, now);
            }
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.is_dirty() && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_action = Some(PendingAction::CloseWindow);
        }
    }

    // -----------------------------------------------------------------------
    // UI sections
    // -----------------------------------------------------------------------

    fn ui_top_bar(&mut self, ctx: &egui::Context, now: f64) {
        let dark = self.dark_mode;
        let bar_fill = if dark {
            Color32::from_rgb(30, 34, 42)
        } else {
            Color32::WHITE
        };
        let border_col = if dark {
            Color32::from_rgb(50, 56, 68)
        } else {
            Color32::from_rgb(222, 226, 232)
        };

        egui::TopBottomPanel::top("top_nav_bar")
            .frame(
                Frame::new()
                    .fill(bar_fill)
                    .inner_margin(Margin::symmetric(12, 8))
                    .stroke(Stroke::new(1.0_f32, border_col)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Left: logo, brand name and menus
                    let logo_resp = logo::paint_logo(ui, 28.0).on_hover_text("About MDown");
                    if logo_resp.clicked() {
                        self.show_about = true;
                    }

                    ui.add_space(4.0);
                    ui.label(RichText::new("MDown").size(16.0).family(fonts::bold_family()));

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(2.0);

                    self.ui_menus(ui, ctx, now);

                    // Center: 3-mode switcher
                    ui.add_space(16.0);
                    self.ui_mode_switcher(ui);

                    // Right: zoom + theme
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let theme_label = if self.dark_mode { "☀ Light" } else { "🌙 Dark" };
                        if ui
                            .button(theme_label)
                            .on_hover_text("Toggle light / dark theme")
                            .clicked()
                        {
                            self.toggle_theme(ctx);
                        }

                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);

                        if ui.small_button("+").on_hover_text("Zoom in (Ctrl++)").clicked() {
                            self.zoom = (self.zoom + 0.1).min(2.0);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("{}%", (self.zoom * 100.0).round() as i32))
                                        .size(12.0),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Reset to 100% (Ctrl+0)")
                            .clicked()
                        {
                            self.zoom = 1.0;
                        }
                        if ui.small_button("-").on_hover_text("Zoom out (Ctrl+-)").clicked() {
                            self.zoom = (self.zoom - 0.1).max(0.7);
                        }
                    });
                });
            });
    }

    fn ui_menus(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: f64) {
        // File menu
        ui.menu_button("File", |ui| {
            ui.set_min_width(200.0);
            if menu_item(ui, "New", "Ctrl+N") {
                self.request_new_file(now);
                ui.close_menu();
            }
            if menu_item(ui, "Open...", "Ctrl+O") {
                ui.close_menu();
                self.request_open_file(now);
            }
            ui.separator();
            if menu_item(ui, "Save", "Ctrl+S") {
                ui.close_menu();
                self.save_file(now);
            }
            if menu_item(ui, "Save As...", "Ctrl+Shift+S") {
                ui.close_menu();
                self.save_file_as(now);
            }
            ui.separator();
            if menu_item(ui, "Exit", "Alt+F4") {
                ui.close_menu();
                self.request_exit(ctx);
            }
        });

        // View menu
        ui.menu_button("View", |ui| {
            ui.set_min_width(220.0);
            for (mode, shortcut) in [
                (ViewMode::Editor, "Ctrl+1"),
                (ViewMode::SplitView, "Ctrl+2"),
                (ViewMode::ViewOnly, "Ctrl+3"),
            ] {
                let marker = if self.mode == mode { "● " } else { "    " };
                if menu_item(ui, &format!("{marker}{}", mode.label()), shortcut) {
                    self.mode = mode;
                    ui.close_menu();
                }
            }
            ui.separator();
            if ui.checkbox(&mut self.show_line_numbers, "Line Numbers").clicked() {
                ui.close_menu();
            }
            let mut dark = self.dark_mode;
            if ui.checkbox(&mut dark, "Dark Theme").clicked() {
                self.toggle_theme(ctx);
                ui.close_menu();
            }
            ui.separator();
            if menu_item(ui, "Zoom In", "Ctrl++") {
                self.zoom = (self.zoom + 0.1).min(2.0);
            }
            if menu_item(ui, "Zoom Out", "Ctrl+-") {
                self.zoom = (self.zoom - 0.1).max(0.7);
            }
            if menu_item(ui, "Reset Zoom", "Ctrl+0") {
                self.zoom = 1.0;
                ui.close_menu();
            }
        });

        // Help menu
        ui.menu_button("Help", |ui| {
            ui.set_min_width(200.0);
            if ui
                .button("Sample MD")
                .on_hover_text("Open a sample Markdown document showcasing supported syntax")
                .clicked()
            {
                self.request_open_sample(now);
                ui.close_menu();
            }
            if ui.button("Keyboard Shortcuts").clicked() {
                self.show_shortcuts = true;
                ui.close_menu();
            }
            ui.separator();
            if ui.button("About MDown").clicked() {
                self.show_about = true;
                ui.close_menu();
            }
        });
    }

    fn ui_mode_switcher(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_mode;
        let container_bg = if dark {
            Color32::from_rgb(20, 22, 27)
        } else {
            Color32::from_rgb(237, 240, 245)
        };
        let active_bg = if dark {
            Color32::from_rgb(56, 114, 214)
        } else {
            Color32::from_rgb(22, 24, 29)
        };
        let active_fg = Color32::WHITE;
        let inactive_fg = if dark {
            Color32::from_rgb(178, 186, 200)
        } else {
            Color32::from_rgb(65, 72, 82)
        };

        Frame::new()
            .fill(container_bg)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let modes = [
                        (ViewMode::Editor, "Plain text editor (Ctrl+1)"),
                        (
                            ViewMode::SplitView,
                            "Editor on the left, live preview on the right (Ctrl+2)",
                        ),
                        (ViewMode::ViewOnly, "Fully formatted reading view (Ctrl+3)"),
                    ];

                    for (mode, tip) in modes {
                        let selected = self.mode == mode;
                        let btn = egui::Button::new(
                            RichText::new(mode.label())
                                .size(13.0)
                                .family(if selected {
                                    fonts::bold_family()
                                } else {
                                    FontFamily::Proportional
                                })
                                .color(if selected { active_fg } else { inactive_fg }),
                        )
                        .fill(if selected { active_bg } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(78.0, 26.0));

                        if ui.add(btn).on_hover_text(tip).clicked() {
                            self.mode = mode;
                        }
                    }
                });
            });
    }

    fn ui_formatting_bar(&mut self, ctx: &egui::Context) {
        if self.mode == ViewMode::ViewOnly {
            return;
        }

        let dark = self.dark_mode;
        let bg = if dark {
            Color32::from_rgb(26, 29, 36)
        } else {
            Color32::from_rgb(245, 247, 250)
        };
        let border = if dark {
            Color32::from_rgb(46, 52, 64)
        } else {
            Color32::from_rgb(224, 228, 234)
        };

        egui::TopBottomPanel::top("formatting_bar")
            .frame(
                Frame::new()
                    .fill(bg)
                    .inner_margin(Margin::symmetric(12, 4))
                    .stroke(Stroke::new(1.0_f32, border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    if ui.small_button("H1").on_hover_text("Heading 1").clicked() {
                        self.insert_line_prefix(ctx, "# ");
                    }
                    if ui.small_button("H2").on_hover_text("Heading 2").clicked() {
                        self.insert_line_prefix(ctx, "## ");
                    }
                    if ui.small_button("H3").on_hover_text("Heading 3").clicked() {
                        self.insert_line_prefix(ctx, "### ");
                    }
                    ui.separator();

                    if ui
                        .small_button(RichText::new("B").family(fonts::bold_family()))
                        .on_hover_text("Bold (Ctrl+B)")
                        .clicked()
                    {
                        self.wrap_selection(ctx, "**", "**", "bold text");
                    }
                    if ui
                        .small_button(RichText::new("I").family(fonts::italic_family()))
                        .on_hover_text("Italic (Ctrl+I)")
                        .clicked()
                    {
                        self.wrap_selection(ctx, "*", "*", "italic text");
                    }
                    if ui
                        .small_button(RichText::new("S").strikethrough())
                        .on_hover_text("Strikethrough")
                        .clicked()
                    {
                        self.wrap_selection(ctx, "~~", "~~", "strikethrough");
                    }
                    ui.separator();

                    if ui.small_button("`Code`").on_hover_text("Inline code").clicked() {
                        self.wrap_selection(ctx, "`", "`", "code");
                    }
                    if ui.small_button("Code Block").on_hover_text("Insert code block").clicked() {
                        self.insert_block_snippet(ctx, "```rust\n// code\n```\n");
                    }
                    if ui.small_button("Quote").on_hover_text("Blockquote (> )").clicked() {
                        self.insert_line_prefix(ctx, "> ");
                    }
                    ui.separator();

                    if ui.small_button("• List").on_hover_text("Bulleted list").clicked() {
                        self.insert_line_prefix(ctx, "- ");
                    }
                    if ui.small_button("1. List").on_hover_text("Numbered list").clicked() {
                        self.insert_line_prefix(ctx, "1. ");
                    }
                    if ui.small_button("☑ Task").on_hover_text("Task list item").clicked() {
                        self.insert_line_prefix(ctx, "- [ ] ");
                    }
                    ui.separator();

                    if ui.small_button("Link").on_hover_text("Insert link").clicked() {
                        self.wrap_selection(ctx, "[", "](https://example.com)", "link text");
                    }
                    if ui.small_button("Table").on_hover_text("Insert table").clicked() {
                        self.insert_block_snippet(
                            ctx,
                            "| Column 1 | Column 2 | Column 3 |\n|----------|----------|----------|\n| Value | Value | Value |\n",
                        );
                    }
                    if ui.small_button("Rule").on_hover_text("Insert horizontal rule").clicked() {
                        self.insert_block_snippet(ctx, "\n---\n");
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.toggle_value(&mut self.show_line_numbers, "Line Numbers");
                        if ui
                            .selectable_label(self.show_find_bar, "🔍 Find")
                            .on_hover_text("Find (Ctrl+F)")
                            .clicked()
                        {
                            self.show_find_bar = !self.show_find_bar;
                        }
                    });
                });

                if self.show_find_bar {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Find:").size(12.5));
                        ui.add(
                            TextEdit::singleline(&mut self.find_query)
                                .hint_text("Search text...")
                                .desired_width(220.0),
                        );

                        if !self.find_query.is_empty() {
                            let q_lower = self.find_query.to_lowercase();
                            let count = self.content.to_lowercase().matches(&q_lower).count();
                            let color = if count > 0 {
                                Color32::from_rgb(30, 145, 75)
                            } else {
                                Color32::from_rgb(200, 75, 75)
                            };
                            let label = if count == 1 {
                                "1 match".to_owned()
                            } else {
                                format!("{count} matches")
                            };
                            ui.colored_label(color, label);
                        }

                        if ui.small_button("Close").clicked() {
                            self.show_find_bar = false;
                        }
                    });
                }
            });
    }

    fn ui_status_bar(&mut self, ctx: &egui::Context, now: f64) {
        let dark = self.dark_mode;
        let bg = if dark {
            Color32::from_rgb(26, 29, 36)
        } else {
            Color32::from_rgb(243, 245, 248)
        };
        let border = if dark {
            Color32::from_rgb(48, 54, 66)
        } else {
            Color32::from_rgb(220, 224, 230)
        };
        let muted = if dark {
            Color32::from_rgb(148, 156, 170)
        } else {
            Color32::from_rgb(95, 104, 115)
        };

        let lines = self.content.lines().count().max(1);
        let words = self.content.split_whitespace().count();
        let chars = self.content.chars().count();

        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                Frame::new()
                    .fill(bg)
                    .inner_margin(Margin::symmetric(12, 4))
                    .stroke(Stroke::new(1.0_f32, border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.mode.label())
                            .size(12.0)
                            .family(fonts::bold_family())
                            .color(muted),
                    );
                    ui.separator();

                    let path_text = self
                        .current_file
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "Unsaved document".to_owned());
                    ui.label(RichText::new(path_text).size(12.0).color(muted));

                    if let Some((msg, ts)) = &self.status_message {
                        if now - *ts < 4.5 {
                            ui.separator();
                            ui.colored_label(
                                if dark {
                                    Color32::from_rgb(115, 200, 140)
                                } else {
                                    Color32::from_rgb(24, 128, 60)
                                },
                                RichText::new(msg).size(12.0),
                            );
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{lines} lines  •  {words} words  •  {chars} characters  •  UTF-8"
                            ))
                            .size(12.0)
                            .color(muted),
                        );
                    });
                });
            });
    }

    fn ui_editor_pane(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_mode;
        let editor_bg = if dark {
            Color32::from_rgb(20, 22, 27)
        } else {
            Color32::WHITE
        };
        let gutter_bg = if dark {
            Color32::from_rgb(25, 28, 34)
        } else {
            Color32::from_rgb(247, 248, 250)
        };
        let gutter_fg = if dark {
            Color32::from_rgb(110, 118, 132)
        } else {
            Color32::from_rgb(148, 156, 168)
        };
        let border = if dark {
            Color32::from_rgb(44, 49, 60)
        } else {
            Color32::from_rgb(228, 232, 238)
        };

        let font_size = 14.5 * self.zoom;
        let line_count = self.content.split('\n').count().max(1);

        Frame::new()
            .fill(editor_bg)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("editor_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let min_h = ui.available_height().max(400.0);

                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;

                            if self.show_line_numbers {
                                let digits = line_count.to_string().len().max(2);
                                let gutter_w = (digits as f32 * font_size * 0.68 + 18.0).max(40.0);
                                let mut numbers = String::with_capacity(line_count * 5);
                                for n in 1..=line_count {
                                    if n > 1 {
                                        numbers.push('\n');
                                    }
                                    numbers.push_str(&format!("{n:>digits$}"));
                                }

                                Frame::new()
                                    .fill(gutter_bg)
                                    .stroke(Stroke::new(0.5_f32, border))
                                    .inner_margin(Margin {
                                        left: 8,
                                        right: 8,
                                        top: 12,
                                        bottom: 12,
                                    })
                                    .show(ui, |ui| {
                                        ui.set_min_width(gutter_w);
                                        ui.set_min_height(min_h);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(numbers)
                                                    .font(FontId::new(font_size, FontFamily::Monospace))
                                                    .color(gutter_fg),
                                            )
                                            .selectable(false),
                                        );
                                    });
                            }

                            Frame::new()
                                .fill(editor_bg)
                                .inner_margin(Margin {
                                    left: 14,
                                    right: 16,
                                    top: 12,
                                    bottom: 24,
                                })
                                .show(ui, |ui| {
                                    let avail_w = ui.available_width().max(160.0);
                                    let output = TextEdit::multiline(&mut self.content)
                                        .id(self.editor_id)
                                        .font(FontId::new(font_size, FontFamily::Monospace))
                                        .code_editor()
                                        .hint_text("Start typing Markdown here, or open a file with Ctrl+O...")
                                        .frame(false)
                                        .lock_focus(true)
                                        .desired_width(avail_w)
                                        .min_size(Vec2::new(avail_w, min_h))
                                        .show(ui);

                                    if let Some(range) = output.cursor_range {
                                        self.last_selection = Some(range.as_ccursor_range());
                                    }
                                });
                        });
                    });
            });
    }

    fn ui_preview_pane(&mut self, ui: &mut egui::Ui, centered_document: bool) {
        let dark = self.dark_mode;
        let outer_bg = if centered_document {
            if dark {
                Color32::from_rgb(20, 22, 27)
            } else {
                Color32::from_rgb(241, 244, 248)
            }
        } else if dark {
            Color32::from_rgb(24, 27, 33)
        } else {
            Color32::WHITE
        };

        let page_bg = if dark {
            Color32::from_rgb(27, 30, 37)
        } else {
            Color32::WHITE
        };
        let page_border = if dark {
            Color32::from_rgb(48, 54, 66)
        } else {
            Color32::from_rgb(220, 225, 232)
        };

        let base_dir = self
            .current_file
            .as_deref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf());

        let mut actions = Vec::new();

        Frame::new()
            .fill(outer_bg)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt(if centered_document {
                        "view_only_scroll"
                    } else {
                        "split_preview_scroll"
                    })
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = ui.available_width();
                        if centered_document {
                            let max_doc_w = (860.0 * self.zoom).min((avail_w - 48.0).max(300.0));
                            let side_margin = ((avail_w - max_doc_w) * 0.5).max(16.0);
                            ui.add_space(20.0);
                            ui.horizontal(|ui| {
                                ui.add_space(side_margin);
                                Frame::new()
                                    .fill(page_bg)
                                    .stroke(Stroke::new(1.0_f32, page_border))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(36, 28))
                                    .show(ui, |ui| {
                                        ui.set_width(max_doc_w - 72.0);
                                        ui.vertical(|ui| {
                                            actions = self.renderer.render(
                                                ui,
                                                &self.content,
                                                base_dir.as_deref(),
                                                self.zoom,
                                            );
                                        });
                                    });
                            });
                            ui.add_space(32.0);
                        } else {
                            Frame::new()
                                .fill(page_bg)
                                .inner_margin(Margin::symmetric(24, 18))
                                .show(ui, |ui| {
                                    ui.set_width((avail_w - 48.0).max(200.0));
                                    ui.vertical(|ui| {
                                        actions = self.renderer.render(
                                            ui,
                                            &self.content,
                                            base_dir.as_deref(),
                                            self.zoom,
                                        );
                                    });
                                });
                        }
                    });
            });

        if !actions.is_empty() {
            self.apply_preview_actions(actions);
        }
    }

    fn ui_split_view(&mut self, ui: &mut egui::Ui) {
        let total_rect = ui.available_rect_before_wrap();
        let splitter_w = 6.0;
        let usable_w = (total_rect.width() - splitter_w).max(200.0);

        let left_w = (usable_w * self.split_ratio).clamp(180.0, usable_w - 180.0);
        let right_w = usable_w - left_w;

        let left_rect =
            egui::Rect::from_min_size(total_rect.min, Vec2::new(left_w, total_rect.height()));
        let splitter_rect = egui::Rect::from_min_size(
            egui::pos2(left_rect.max.x, total_rect.min.y),
            Vec2::new(splitter_w, total_rect.height()),
        );
        let right_rect = egui::Rect::from_min_size(
            egui::pos2(splitter_rect.max.x, total_rect.min.y),
            Vec2::new(right_w, total_rect.height()),
        );

        // Allocate the full central area so egui knows its bounds
        ui.allocate_rect(total_rect, Sense::hover());

        // Left pane: editor
        let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
        left_ui.set_clip_rect(left_rect);
        self.ui_editor_pane(&mut left_ui);

        // Draggable splitter
        let splitter_resp = ui
            .interact(splitter_rect, Id::new("split_view_divider"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeHorizontal)
            .on_hover_text("Drag to resize • Double-click to reset to 50/50");

        if splitter_resp.dragged() {
            if let Some(pointer) = ui.ctx().pointer_interact_pos() {
                let rel = (pointer.x - total_rect.min.x) / total_rect.width().max(1.0);
                self.split_ratio = rel.clamp(0.2, 0.8);
            }
        }
        if splitter_resp.double_clicked() {
            self.split_ratio = 0.5;
        }

        let dark = self.dark_mode;
        let splitter_bg = if splitter_resp.hovered() || splitter_resp.dragged() {
            if dark {
                Color32::from_rgb(76, 134, 232)
            } else {
                Color32::from_rgb(130, 174, 240)
            }
        } else if dark {
            Color32::from_rgb(44, 49, 60)
        } else {
            Color32::from_rgb(222, 226, 232)
        };
        ui.painter()
            .rect_filled(splitter_rect, CornerRadius::ZERO, splitter_bg);

        // Grip dots
        let grip_color = if dark {
            Color32::from_rgb(130, 140, 158)
        } else {
            Color32::from_rgb(145, 154, 166)
        };
        let cx = splitter_rect.center().x;
        let cy = splitter_rect.center().y;
        for offset in [-10.0, 0.0, 10.0] {
            ui.painter()
                .circle_filled(egui::pos2(cx, cy + offset), 1.5, grip_color);
        }

        // Right pane: live preview
        let mut right_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect));
        right_ui.set_clip_rect(right_rect);
        self.ui_preview_pane(&mut right_ui, false);
    }

    fn ui_modals(&mut self, ctx: &egui::Context, now: f64) {
        // Unsaved changes confirmation
        if self.pending_action.is_some() {
            egui::Window::new("Unsaved Changes")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "\"{}\" has unsaved changes. Do you want to save them before continuing?",
                        self.display_filename()
                    ));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() && self.save_file(now) {
                            if let Some(action) = self.pending_action.take() {
                                self.execute_pending(ctx, action, now);
                            }
                        }
                        if ui.button("Don't Save").clicked() {
                            if let Some(action) = self.pending_action.take() {
                                self.execute_pending(ctx, action, now);
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_action = None;
                        }
                    });
                });
        }

        // About dialog
        if self.show_about {
            let mut open = self.show_about;
            egui::Window::new("About MDown")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(6.0);
                        logo::paint_logo(ui, 92.0);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!("MDown v{}", env!("CARGO_PKG_VERSION")))
                                .size(19.0)
                                .family(fonts::bold_family()),
                        );
                        ui.label("A Markdown editor and viewer written in Rust");
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Built with eframe / egui, pulldown-cmark and syntect")
                                .size(12.0)
                                .weak(),
                        );
                        ui.add_space(8.0);
                    });
                });
            self.show_about = open;
        }

        // Keyboard shortcuts dialog
        if self.show_shortcuts {
            let mut open = self.show_shortcuts;
            egui::Window::new("Keyboard Shortcuts")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    egui::Grid::new("shortcuts_grid")
                        .num_columns(2)
                        .spacing(Vec2::new(28.0, 6.0))
                        .striped(true)
                        .show(ui, |ui| {
                            for (keys, action) in [
                                ("Ctrl+1", "Editor mode"),
                                ("Ctrl+2", "Split View mode"),
                                ("Ctrl+3", "View Only mode"),
                                ("Ctrl+N", "New document"),
                                ("Ctrl+O", "Open file"),
                                ("Ctrl+S", "Save"),
                                ("Ctrl+Shift+S", "Save As"),
                                ("Ctrl+B", "Bold"),
                                ("Ctrl+I", "Italic"),
                                ("Ctrl+F", "Find in document"),
                                ("Ctrl++ / Ctrl+-", "Zoom in / out"),
                                ("Ctrl+0", "Reset zoom"),
                            ] {
                                ui.label(
                                    RichText::new(keys)
                                        .family(FontFamily::Monospace)
                                        .size(13.0),
                                );
                                ui.label(action);
                                ui.end_row();
                            }
                        });
                });
            self.show_shortcuts = open;
        }
    }

    fn execute_pending(&mut self, ctx: &egui::Context, action: PendingAction, now: f64) {
        match action {
            PendingAction::NewFile => self.do_new_file(now),
            PendingAction::OpenFile => self.do_open_dialog(now),
            PendingAction::OpenPath(path) => self.load_file(path, now),
            PendingAction::OpenSample => self.do_open_sample(now),
            PendingAction::CloseWindow => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

/// A menu entry with a right-aligned, dimmed keyboard shortcut hint.
fn menu_item(ui: &mut egui::Ui, label: &str, shortcut: &str) -> bool {
    ui.add(egui::Button::new(label).shortcut_text(shortcut))
        .clicked()
}

impl eframe::App for MarkdownApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);

        self.handle_shortcuts(ctx, now);
        self.handle_dropped_files(ctx, now);
        self.handle_close_request(ctx);
        self.update_window_title(ctx);

        self.ui_top_bar(ctx, now);
        self.ui_formatting_bar(ctx);
        self.ui_status_bar(ctx, now);

        egui::CentralPanel::default()
            .frame(Frame::new().inner_margin(Margin::same(0)))
            .show(ctx, |ui| match self.mode {
                ViewMode::Editor => self.ui_editor_pane(ui),
                ViewMode::SplitView => self.ui_split_view(ui),
                ViewMode::ViewOnly => self.ui_preview_pane(ui, true),
            });

        self.ui_modals(ctx, now);
    }
}
