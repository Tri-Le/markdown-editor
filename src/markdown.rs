use crate::fonts;
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, ScrollArea,
    Stroke, TextFormat, Vec2, text::LayoutJob,
};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::{Path, PathBuf};
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

#[derive(Clone, Debug)]
struct InlineStyle {
    bold: bool,
    italic: bool,
    strikethrough: bool,
}

#[derive(Clone, Debug)]
enum Inline {
    Text {
        text: String,
        style: InlineStyle,
    },
    Code(String),
    Link {
        text: String,
        url: String,
        style: InlineStyle,
    },
    Image {
        alt: String,
        url: String,
    },
    SoftBreak,
    HardBreak,
}

#[derive(Clone, Debug)]
struct ListItem {
    task: Option<(bool, Range<usize>)>,
    blocks: Vec<Block>,
}

#[derive(Clone, Debug)]
enum Block {
    Heading {
        level: u8,
        inlines: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    CodeBlock {
        lang: String,
        code: String,
    },
    BlockQuote(Vec<Block>),
    List {
        ordered_start: Option<u64>,
        items: Vec<ListItem>,
    },
    Table {
        alignments: Vec<Alignment>,
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Rule,
}

/// Actions returned by the preview when the user interacts with it (e.g., toggling a task checkbox).
pub enum PreviewAction {
    ToggleTask {
        range: Range<usize>,
        new_checked: bool,
    },
}

struct CachedImage {
    texture: Option<egui::TextureHandle>,
    size: Vec2,
    error: Option<String>,
}

pub struct MarkdownRenderer {
    cached_hash: u64,
    blocks: Vec<Block>,
    syntax_set: SyntaxSet,
    theme_set: ThemeSet,
    images: HashMap<PathBuf, CachedImage>,
    copied_block_id: Option<(usize, f64)>,
}

impl MarkdownRenderer {
    pub fn new() -> Self {
        Self {
            cached_hash: 0,
            blocks: Vec::new(),
            syntax_set: SyntaxSet::load_defaults_newlines(),
            theme_set: ThemeSet::load_defaults(),
            images: HashMap::new(),
            copied_block_id: None,
        }
    }

    pub fn clear_image_cache(&mut self) {
        self.images.clear();
    }

    fn ensure_parsed(&mut self, source: &str) {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hasher);
        let hash = hasher.finish();
        if hash != self.cached_hash || (self.blocks.is_empty() && !source.trim().is_empty()) {
            self.blocks = parse_markdown(source);
            self.cached_hash = hash;
        }
    }

    /// Renders the full formatted Markdown document and returns any interactive actions.
    pub fn render(
        &mut self,
        ui: &mut egui::Ui,
        source: &str,
        base_dir: Option<&Path>,
        scale: f32,
    ) -> Vec<PreviewAction> {
        self.ensure_parsed(source);
        let blocks = self.blocks.clone();
        let mut actions = Vec::new();
        let mut code_block_counter = 0usize;

        let dark = ui.visuals().dark_mode;
        let palette = Palette::for_mode(dark);

        ui.spacing_mut().item_spacing.y = 8.0 * scale;

        if blocks.is_empty() {
            ui.add_space(24.0);
            ui.colored_label(
                palette.muted,
                RichText::new("Empty document — start typing in the editor, or open Help > Sample MD.")
                    .size(14.5 * scale)
                    .family(fonts::italic_family()),
            );
            return actions;
        }

        for block in &blocks {
            self.render_block(
                ui,
                block,
                base_dir,
                scale,
                &palette,
                0,
                &mut code_block_counter,
                &mut actions,
            );
        }

        actions
    }

    #[allow(clippy::too_many_arguments)]
    fn render_block(
        &mut self,
        ui: &mut egui::Ui,
        block: &Block,
        base_dir: Option<&Path>,
        scale: f32,
        palette: &Palette,
        list_depth: usize,
        code_counter: &mut usize,
        actions: &mut Vec<PreviewAction>,
    ) {
        match block {
            Block::Heading { level, inlines } => {
                let (size_mult, top_space, show_divider) = match level {
                    1 => (2.00, 14.0, true),
                    2 => (1.58, 12.0, true),
                    3 => (1.30, 10.0, false),
                    4 => (1.14, 8.0, false),
                    5 => (1.02, 6.0, false),
                    _ => (0.94, 6.0, false),
                };

                ui.add_space(top_space * scale);
                let font_size = 15.0 * scale * size_mult;
                let color = if *level == 6 {
                    palette.muted
                } else {
                    palette.heading
                };

                self.render_inlines(ui, inlines, font_size, color, true, base_dir, palette);

                if show_divider {
                    ui.add_space(3.0 * scale);
                    let rect = ui.available_rect_before_wrap();
                    let y = rect.min.y;
                    ui.painter().line_segment(
                        [
                            egui::pos2(rect.min.x, y),
                            egui::pos2(rect.max.x, y),
                        ],
                        Stroke::new(1.0_f32, palette.divider),
                    );
                    ui.add_space(4.0 * scale);
                }
            }
            Block::Paragraph(inlines) => {
                // If paragraph contains standalone images, render them cleanly as block images.
                let all_images = !inlines.is_empty()
                    && inlines
                        .iter()
                        .all(|i| matches!(i, Inline::Image { .. } | Inline::SoftBreak | Inline::HardBreak));

                if all_images {
                    for inline in inlines {
                        if let Inline::Image { alt, url } = inline {
                            self.render_image(ui, alt, url, base_dir, scale, palette);
                        }
                    }
                } else {
                    self.render_inlines(
                        ui,
                        inlines,
                        15.0 * scale,
                        palette.text,
                        false,
                        base_dir,
                        palette,
                    );
                }
            }
            Block::CodeBlock { lang, code } => {
                let block_id = *code_counter;
                *code_counter += 1;
                self.render_code_block(ui, block_id, lang, code, scale, palette);
            }
            Block::BlockQuote(children) => {
                let frame = Frame::new()
                    .fill(palette.quote_bg)
                    .inner_margin(Margin {
                        left: (14.0 * scale) as i8,
                        right: (12.0 * scale) as i8,
                        top: (8.0 * scale) as i8,
                        bottom: (8.0 * scale) as i8,
                    })
                    .corner_radius(CornerRadius {
                        nw: 2,
                        sw: 2,
                        ne: 6,
                        se: 6,
                    });

                let resp = frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut quote_palette = *palette;
                    quote_palette.text = palette.quote_text;
                    for child in children {
                        self.render_block(
                            ui,
                            child,
                            base_dir,
                            scale,
                            &quote_palette,
                            list_depth,
                            code_counter,
                            actions,
                        );
                    }
                });

                // Draw crisp left accent stripe
                let r = resp.response.rect;
                let bar = egui::Rect::from_min_max(
                    r.min,
                    egui::pos2(r.min.x + 3.5 * scale, r.max.y),
                );
                ui.painter()
                    .rect_filled(bar, CornerRadius::same(2), palette.quote_bar);
            }
            Block::List {
                ordered_start,
                items,
            } => {
                let bullet = match list_depth % 3 {
                    0 => "•",
                    1 => "◦",
                    _ => "▪",
                };

                for (idx, item) in items.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        let indent = (14.0 + list_depth as f32 * 8.0) * scale;
                        ui.add_space(indent);

                        if let Some((checked, range)) = &item.task {
                            let mut val = *checked;
                            if ui.checkbox(&mut val, "").changed() {
                                actions.push(PreviewAction::ToggleTask {
                                    range: range.clone(),
                                    new_checked: val,
                                });
                            }
                        } else if let Some(start) = ordered_start {
                            let num = start + idx as u64;
                            ui.label(
                                RichText::new(format!("{num}."))
                                    .size(14.5 * scale)
                                    .color(palette.muted)
                                    .family(fonts::bold_family()),
                            );
                        } else {
                            ui.label(
                                RichText::new(bullet)
                                    .size(15.5 * scale)
                                    .color(palette.accent),
                            );
                        }

                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            for child in &item.blocks {
                                self.render_block(
                                    ui,
                                    child,
                                    base_dir,
                                    scale,
                                    palette,
                                    list_depth + 1,
                                    code_counter,
                                    actions,
                                );
                            }
                        });
                    });
                }
            }
            Block::Table {
                alignments,
                header,
                rows,
            } => {
                self.render_table(ui, alignments, header, rows, base_dir, scale, palette);
            }
            Block::Rule => {
                ui.add_space(6.0 * scale);
                let rect = ui.available_rect_before_wrap();
                let y = rect.min.y;
                ui.painter().line_segment(
                    [egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)],
                    Stroke::new(1.5_f32, palette.divider),
                );
                ui.add_space(6.0 * scale);
            }
        }
    }

    fn render_code_block(
        &mut self,
        ui: &mut egui::Ui,
        block_id: usize,
        lang: &str,
        code: &str,
        scale: f32,
        palette: &Palette,
    ) {
        let now = ui.input(|i| i.time);
        let just_copied = self
            .copied_block_id
            .is_some_and(|(id, t)| id == block_id && (now - t) < 1.8);

        let outer = Frame::new()
            .fill(palette.code_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(0));

        outer.show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Code block header bar (language + Copy button)
            Frame::new()
                .fill(palette.code_header_bg)
                .corner_radius(CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let label = if lang.trim().is_empty() {
                            "text"
                        } else {
                            lang.trim()
                        };
                        ui.label(
                            RichText::new(label)
                                .size(11.5 * scale)
                                .color(palette.muted)
                                .family(FontFamily::Monospace),
                        );

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let btn_text = if just_copied { "Copied ✓" } else { "Copy" };
                            let btn = egui::Button::new(
                                RichText::new(btn_text)
                                    .size(11.5 * scale)
                                    .color(if just_copied {
                                        palette.accent
                                    } else {
                                        palette.muted
                                    }),
                            )
                            .frame(false);
                            if ui.add(btn).clicked() {
                                ui.ctx().copy_text(code.to_owned());
                                self.copied_block_id = Some((block_id, now));
                            }
                        });
                    });
                });

            // Syntax-highlighted code body
            Frame::new()
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ScrollArea::horizontal()
                        .id_salt(("md_code", block_id))
                        .show(ui, |ui| {
                            let job = self.highlight_code(
                                code,
                                lang,
                                13.5 * scale,
                                ui.visuals().dark_mode,
                                palette,
                            );
                            ui.add(egui::Label::new(job).selectable(true).extend());
                        });
                });
        });
    }

    fn highlight_code(
        &self,
        code: &str,
        lang: &str,
        font_size: f32,
        dark_mode: bool,
        palette: &Palette,
    ) -> LayoutJob {
        let mut job = LayoutJob::default();
        let font_id = FontId::new(font_size, FontFamily::Monospace);

        let token = lang.trim().split_whitespace().next().unwrap_or("");
        let syntax = if token.is_empty() {
            self.syntax_set.find_syntax_plain_text()
        } else {
            self.syntax_set
                .find_syntax_by_token(token)
                .or_else(|| self.syntax_set.find_syntax_by_extension(token))
                .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text())
        };

        let theme_name = if dark_mode {
            "base16-ocean.dark"
        } else {
            "InspiredGitHub"
        };

        let theme = self
            .theme_set
            .themes
            .get(theme_name)
            .or_else(|| self.theme_set.themes.values().next());

        let trimmed = code.strip_suffix('\n').unwrap_or(code);

        if let Some(theme) = theme {
            let mut highlighter = HighlightLines::new(syntax, theme);
            for line in LinesWithEndings::from(trimmed) {
                if let Ok(ranges) = highlighter.highlight_line(line, &self.syntax_set) {
                    for (style, segment) in ranges {
                        let fg = style.foreground;
                        let color = Color32::from_rgb(fg.r, fg.g, fg.b);
                        job.append(
                            segment,
                            0.0,
                            TextFormat {
                                font_id: font_id.clone(),
                                color,
                                ..Default::default()
                            },
                        );
                    }
                } else {
                    job.append(
                        line,
                        0.0,
                        TextFormat {
                            font_id: font_id.clone(),
                            color: palette.text,
                            ..Default::default()
                        },
                    );
                }
            }
        } else {
            job.append(
                trimmed,
                0.0,
                TextFormat {
                    font_id,
                    color: palette.text,
                    ..Default::default()
                },
            );
        }

        job
    }

    #[allow(clippy::too_many_arguments)]
    fn render_table(
        &mut self,
        ui: &mut egui::Ui,
        alignments: &[Alignment],
        header: &[Vec<Inline>],
        rows: &[Vec<Vec<Inline>>],
        base_dir: Option<&Path>,
        scale: f32,
        palette: &Palette,
    ) {
        let num_cols = header
            .len()
            .max(rows.iter().map(|r| r.len()).max().unwrap_or(0))
            .max(1);

        let outer = Frame::new()
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(0));

        outer.show(ui, |ui| {
            ScrollArea::horizontal()
                .id_salt(("md_table", header.len(), rows.len()))
                .show(ui, |ui| {
                    let avail = ui.available_width().max(260.0);
                    let col_min_w = (avail / num_cols as f32).clamp(100.0 * scale, 360.0 * scale);

                    egui::Grid::new(("md_table_grid", header.len(), rows.len()))
                        .num_columns(num_cols)
                        .spacing(Vec2::new(0.0, 0.0))
                        .min_col_width(col_min_w)
                        .show(ui, |ui| {
                            // Header row
                            if !header.is_empty() {
                                for col_idx in 0..num_cols {
                                    let cell = header.get(col_idx).map(|v| v.as_slice()).unwrap_or(&[]);
                                    let align = alignments.get(col_idx).copied().unwrap_or(Alignment::None);
                                    Frame::new()
                                        .fill(palette.table_header_bg)
                                        .stroke(Stroke::new(0.5_f32, palette.border))
                                        .inner_margin(Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            ui.set_min_width(col_min_w - 20.0);
                                            self.render_aligned_cell(
                                                ui,
                                                cell,
                                                align,
                                                14.0 * scale,
                                                palette.heading,
                                                true,
                                                base_dir,
                                                palette,
                                            );
                                        });
                                }
                                ui.end_row();
                            }

                            // Body rows
                            for (row_idx, row) in rows.iter().enumerate() {
                                let row_bg = if row_idx % 2 == 1 {
                                    palette.table_stripe_bg
                                } else {
                                    Color32::TRANSPARENT
                                };
                                for col_idx in 0..num_cols {
                                    let cell = row.get(col_idx).map(|v| v.as_slice()).unwrap_or(&[]);
                                    let align = alignments.get(col_idx).copied().unwrap_or(Alignment::None);
                                    Frame::new()
                                        .fill(row_bg)
                                        .stroke(Stroke::new(0.5_f32, palette.border))
                                        .inner_margin(Margin::symmetric(10, 6))
                                        .show(ui, |ui| {
                                            ui.set_min_width(col_min_w - 20.0);
                                            self.render_aligned_cell(
                                                ui,
                                                cell,
                                                align,
                                                14.0 * scale,
                                                palette.text,
                                                false,
                                                base_dir,
                                                palette,
                                            );
                                        });
                                }
                                ui.end_row();
                            }
                        });
                });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_aligned_cell(
        &mut self,
        ui: &mut egui::Ui,
        inlines: &[Inline],
        alignment: Alignment,
        font_size: f32,
        color: Color32,
        force_bold: bool,
        base_dir: Option<&Path>,
        palette: &Palette,
    ) {
        let layout = match alignment {
            Alignment::Center => egui::Layout::top_down(Align::Center),
            Alignment::Right => egui::Layout::top_down(Align::Max),
            Alignment::Left | Alignment::None => egui::Layout::top_down(Align::Min),
        };
        ui.with_layout(layout, |ui| {
            self.render_inlines(ui, inlines, font_size, color, force_bold, base_dir, palette);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_inlines(
        &mut self,
        ui: &mut egui::Ui,
        inlines: &[Inline],
        font_size: f32,
        base_color: Color32,
        force_bold: bool,
        base_dir: Option<&Path>,
        palette: &Palette,
    ) {
        let has_interactive = inlines
            .iter()
            .any(|i| matches!(i, Inline::Link { .. } | Inline::Image { .. }));

        if !has_interactive {
            let mut job = LayoutJob::default();
            for inline in inlines {
                append_inline_to_job(&mut job, inline, font_size, base_color, force_bold, palette);
            }
            ui.add(egui::Label::new(job).wrap().selectable(true));
            return;
        }

        // Mixed interactive inline content (links / inline images): wrap smoothly across words.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().item_spacing.y = 2.0;

            for inline in inlines {
                match inline {
                    Inline::Text { text, style } => {
                        let family = font_family_for(style, force_bold);
                        let fmt = TextFormat {
                            font_id: FontId::new(font_size, family),
                            color: base_color,
                            strikethrough: if style.strikethrough {
                                Stroke::new(1.0_f32, base_color)
                            } else {
                                Stroke::NONE
                            },
                            ..Default::default()
                        };
                        for token in split_preserving_spaces(text) {
                            let mut job = LayoutJob::default();
                            job.append(token, 0.0, fmt.clone());
                            ui.label(job);
                        }
                    }
                    Inline::Code(code) => {
                        let mut job = LayoutJob::default();
                        job.append(
                            &format!(" {code} "),
                            0.0,
                            TextFormat {
                                font_id: FontId::new(font_size * 0.90, FontFamily::Monospace),
                                color: palette.inline_code_fg,
                                background: palette.inline_code_bg,
                                ..Default::default()
                            },
                        );
                        ui.label(job);
                    }
                    Inline::Link { text, url, style } => {
                        let family = font_family_for(style, force_bold);
                        let label = if text.is_empty() { url.as_str() } else { text.as_str() };
                        let rich = RichText::new(label)
                            .size(font_size)
                            .family(family)
                            .color(palette.link)
                            .underline();
                        let resp = ui
                            .add(egui::Link::new(rich))
                            .on_hover_text(url.as_str());
                        if resp.clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        }
                    }
                    Inline::Image { alt, url } => {
                        self.render_image(ui, alt, url, base_dir, font_size / 15.0, palette);
                    }
                    Inline::SoftBreak => {
                        ui.label(RichText::new(" ").size(font_size));
                    }
                    Inline::HardBreak => {
                        ui.end_row();
                    }
                }
            }
        });
    }

    fn render_image(
        &mut self,
        ui: &mut egui::Ui,
        alt: &str,
        url: &str,
        base_dir: Option<&Path>,
        scale: f32,
        palette: &Palette,
    ) {
        if url.starts_with("http://") || url.starts_with("https://") {
            let label = if alt.is_empty() { url } else { alt };
            let resp = ui
                .add(egui::Link::new(
                    RichText::new(format!("[Image: {label}]"))
                        .size(13.5 * scale)
                        .color(palette.link),
                ))
                .on_hover_text(url);
            if resp.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
            return;
        }

        let resolved = resolve_image_path(url, base_dir);
        let entry = self.images.entry(resolved.clone()).or_insert_with(|| {
            match image::open(&resolved) {
                Ok(img) => {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let handle = ui.ctx().load_texture(
                        format!("md_img:{}", resolved.display()),
                        color_img,
                        egui::TextureOptions::LINEAR,
                    );
                    CachedImage {
                        texture: Some(handle),
                        size: Vec2::new(size[0] as f32, size[1] as f32),
                        error: None,
                    }
                }
                Err(err) => CachedImage {
                    texture: None,
                    size: Vec2::ZERO,
                    error: Some(err.to_string()),
                },
            }
        });

        if let Some(tex) = &entry.texture {
            let max_w = ui.available_width().min(720.0 * scale).max(80.0);
            let aspect = if entry.size.y > 0.0 {
                entry.size.x / entry.size.y
            } else {
                1.0
            };
            let display_w = entry.size.x.min(max_w);
            let display_h = display_w / aspect;
            ui.image((tex.id(), Vec2::new(display_w, display_h)));
            if !alt.is_empty() {
                ui.colored_label(
                    palette.muted,
                    RichText::new(alt)
                        .size(12.5 * scale)
                        .family(fonts::italic_family()),
                );
            }
        } else {
            let msg = entry.error.as_deref().unwrap_or("Failed to load image");
            Frame::new()
                .fill(palette.code_bg)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.colored_label(
                        palette.muted,
                        RichText::new(format!("🖼 {} ({})", if alt.is_empty() { url } else { alt }, msg))
                            .size(13.0 * scale),
                    );
                });
        }
    }
}

fn resolve_image_path(url: &str, base_dir: Option<&Path>) -> PathBuf {
    let p = Path::new(url);
    if p.is_absolute() {
        p.to_path_buf()
    } else if let Some(dir) = base_dir {
        dir.join(p)
    } else {
        p.to_path_buf()
    }
}

fn split_preserving_spaces(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b' ' {
            if i > start {
                parts.push(&text[start..i]);
            }
            let space_start = i;
            while i < bytes.len() && bytes[i] == b' ' {
                i += 1;
            }
            parts.push(&text[space_start..i]);
            start = i;
        } else {
            i += 1;
        }
    }
    if start < text.len() {
        parts.push(&text[start..]);
    }
    parts
}

fn font_family_for(style: &InlineStyle, force_bold: bool) -> FontFamily {
    let bold = style.bold || force_bold;
    match (bold, style.italic) {
        (true, true) => fonts::bold_italic_family(),
        (true, false) => fonts::bold_family(),
        (false, true) => fonts::italic_family(),
        (false, false) => FontFamily::Proportional,
    }
}

fn append_inline_to_job(
    job: &mut LayoutJob,
    inline: &Inline,
    font_size: f32,
    base_color: Color32,
    force_bold: bool,
    palette: &Palette,
) {
    match inline {
        Inline::Text { text, style } => {
            let family = font_family_for(style, force_bold);
            job.append(
                text,
                0.0,
                TextFormat {
                    font_id: FontId::new(font_size, family),
                    color: base_color,
                    strikethrough: if style.strikethrough {
                        Stroke::new(1.0_f32, base_color)
                    } else {
                        Stroke::NONE
                    },
                    ..Default::default()
                },
            );
        }
        Inline::Code(code) => {
            job.append(
                &format!(" {code} "),
                0.0,
                TextFormat {
                    font_id: FontId::new(font_size * 0.90, FontFamily::Monospace),
                    color: palette.inline_code_fg,
                    background: palette.inline_code_bg,
                    ..Default::default()
                },
            );
        }
        Inline::SoftBreak => {
            job.append(
                " ",
                0.0,
                TextFormat {
                    font_id: FontId::new(font_size, FontFamily::Proportional),
                    color: base_color,
                    ..Default::default()
                },
            );
        }
        Inline::HardBreak => {
            job.append(
                "\n",
                0.0,
                TextFormat {
                    font_id: FontId::new(font_size, FontFamily::Proportional),
                    color: base_color,
                    ..Default::default()
                },
            );
        }
        Inline::Link { .. } | Inline::Image { .. } => {}
    }
}

#[derive(Clone, Copy)]
struct Palette {
    heading: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    link: Color32,
    border: Color32,
    divider: Color32,
    inline_code_bg: Color32,
    inline_code_fg: Color32,
    code_bg: Color32,
    code_header_bg: Color32,
    quote_bg: Color32,
    quote_bar: Color32,
    quote_text: Color32,
    table_header_bg: Color32,
    table_stripe_bg: Color32,
}

impl Palette {
    fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                heading: Color32::from_rgb(245, 247, 250),
                text: Color32::from_rgb(220, 224, 232),
                muted: Color32::from_rgb(148, 156, 170),
                accent: Color32::from_rgb(110, 175, 255),
                link: Color32::from_rgb(108, 178, 255),
                border: Color32::from_rgb(56, 62, 74),
                divider: Color32::from_rgb(60, 66, 78),
                inline_code_bg: Color32::from_rgb(46, 52, 64),
                inline_code_fg: Color32::from_rgb(240, 172, 130),
                code_bg: Color32::from_rgb(28, 31, 38),
                code_header_bg: Color32::from_rgb(38, 42, 52),
                quote_bg: Color32::from_rgb(35, 39, 48),
                quote_bar: Color32::from_rgb(98, 152, 230),
                quote_text: Color32::from_rgb(186, 194, 208),
                table_header_bg: Color32::from_rgb(40, 45, 56),
                table_stripe_bg: Color32::from_rgb(33, 37, 45),
            }
        } else {
            Self {
                heading: Color32::from_rgb(18, 22, 28),
                text: Color32::from_rgb(36, 41, 47),
                muted: Color32::from_rgb(101, 109, 118),
                accent: Color32::from_rgb(9, 105, 218),
                link: Color32::from_rgb(9, 105, 218),
                border: Color32::from_rgb(216, 222, 228),
                divider: Color32::from_rgb(224, 229, 235),
                inline_code_bg: Color32::from_rgb(239, 242, 246),
                inline_code_fg: Color32::from_rgb(176, 46, 92),
                code_bg: Color32::from_rgb(246, 248, 250),
                code_header_bg: Color32::from_rgb(236, 240, 245),
                quote_bg: Color32::from_rgb(246, 248, 251),
                quote_bar: Color32::from_rgb(9, 105, 218),
                quote_text: Color32::from_rgb(80, 90, 102),
                table_header_bg: Color32::from_rgb(240, 243, 247),
                table_stripe_bg: Color32::from_rgb(249, 250, 252),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Pulldown-cmark -> AST Parser
// ---------------------------------------------------------------------------

enum Container {
    Root(Vec<Block>),
    Heading {
        level: u8,
        inlines: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    CodeBlock {
        lang: String,
        code: String,
    },
    BlockQuote(Vec<Block>),
    List {
        ordered_start: Option<u64>,
        items: Vec<ListItem>,
    },
    ListItem {
        task: Option<(bool, Range<usize>)>,
        blocks: Vec<Block>,
        pending_inlines: Vec<Inline>,
    },
    Table {
        alignments: Vec<Alignment>,
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
        in_head: bool,
        current_row: Vec<Vec<Inline>>,
        current_cell: Option<Vec<Inline>>,
    },
}

impl Container {
    fn push_block(&mut self, block: Block) {
        match self {
            Container::Root(b) | Container::BlockQuote(b) => b.push(block),
            Container::ListItem {
                blocks,
                pending_inlines,
                ..
            } => {
                if !pending_inlines.is_empty() {
                    let inlines = std::mem::take(pending_inlines);
                    blocks.push(Block::Paragraph(inlines));
                }
                blocks.push(block);
            }
            _ => {}
        }
    }

    fn push_inline(&mut self, inline: Inline) {
        match self {
            Container::Heading { inlines, .. } | Container::Paragraph(inlines) => {
                inlines.push(inline);
            }
            Container::ListItem {
                pending_inlines, ..
            } => {
                pending_inlines.push(inline);
            }
            Container::Table {
                current_cell: Some(cell),
                ..
            } => {
                cell.push(inline);
            }
            _ => {}
        }
    }
}

fn heading_level_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn parse_markdown(source: &str) -> Vec<Block> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_SMART_PUNCTUATION);

    let parser = Parser::new_ext(source, options).into_offset_iter();

    let mut stack: Vec<Container> = vec![Container::Root(Vec::new())];
    let mut bold_depth = 0usize;
    let mut italic_depth = 0usize;
    let mut strike_depth = 0usize;
    let mut active_link: Option<(String, String)> = None;
    let mut active_image: Option<(String, String)> = None;

    for (event, range) in parser {
        let style = InlineStyle {
            bold: bold_depth > 0,
            italic: italic_depth > 0,
            strikethrough: strike_depth > 0,
        };

        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    stack.push(Container::Heading {
                        level: heading_level_u8(level),
                        inlines: Vec::new(),
                    });
                }
                Tag::Paragraph => {
                    stack.push(Container::Paragraph(Vec::new()));
                }
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(l) => l.to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    stack.push(Container::CodeBlock {
                        lang,
                        code: String::new(),
                    });
                }
                Tag::BlockQuote(_) => {
                    stack.push(Container::BlockQuote(Vec::new()));
                }
                Tag::List(start) => {
                    stack.push(Container::List {
                        ordered_start: start,
                        items: Vec::new(),
                    });
                }
                Tag::Item => {
                    stack.push(Container::ListItem {
                        task: None,
                        blocks: Vec::new(),
                        pending_inlines: Vec::new(),
                    });
                }
                Tag::Table(alignments) => {
                    stack.push(Container::Table {
                        alignments,
                        header: Vec::new(),
                        rows: Vec::new(),
                        in_head: false,
                        current_row: Vec::new(),
                        current_cell: None,
                    });
                }
                Tag::TableHead => {
                    if let Some(Container::Table {
                        in_head,
                        current_row,
                        ..
                    }) = stack.last_mut()
                    {
                        *in_head = true;
                        current_row.clear();
                    }
                }
                Tag::TableRow => {
                    if let Some(Container::Table { current_row, .. }) = stack.last_mut() {
                        current_row.clear();
                    }
                }
                Tag::TableCell => {
                    if let Some(Container::Table { current_cell, .. }) = stack.last_mut() {
                        *current_cell = Some(Vec::new());
                    }
                }
                Tag::Strong => bold_depth += 1,
                Tag::Emphasis => italic_depth += 1,
                Tag::Strikethrough => strike_depth += 1,
                Tag::Link { dest_url, .. } => {
                    active_link = Some((dest_url.to_string(), String::new()));
                }
                Tag::Image { dest_url, .. } => {
                    active_image = Some((dest_url.to_string(), String::new()));
                }
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Heading(_) => {
                    if let Some(Container::Heading { level, inlines }) = stack.pop() {
                        if let Some(parent) = stack.last_mut() {
                            parent.push_block(Block::Heading { level, inlines });
                        }
                    }
                }
                TagEnd::Paragraph => {
                    if let Some(Container::Paragraph(inlines)) = stack.pop() {
                        if let Some(parent) = stack.last_mut() {
                            parent.push_block(Block::Paragraph(inlines));
                        }
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some(Container::CodeBlock { lang, code }) = stack.pop() {
                        if let Some(parent) = stack.last_mut() {
                            parent.push_block(Block::CodeBlock { lang, code });
                        }
                    }
                }
                TagEnd::BlockQuote(_) => {
                    if let Some(Container::BlockQuote(blocks)) = stack.pop() {
                        if let Some(parent) = stack.last_mut() {
                            parent.push_block(Block::BlockQuote(blocks));
                        }
                    }
                }
                TagEnd::List(_) => {
                    if let Some(Container::List {
                        ordered_start,
                        items,
                    }) = stack.pop()
                    {
                        if let Some(parent) = stack.last_mut() {
                            parent.push_block(Block::List {
                                ordered_start,
                                items,
                            });
                        }
                    }
                }
                TagEnd::Item => {
                    if let Some(Container::ListItem {
                        task,
                        mut blocks,
                        pending_inlines,
                    }) = stack.pop()
                    {
                        if !pending_inlines.is_empty() {
                            blocks.push(Block::Paragraph(pending_inlines));
                        }
                        if let Some(Container::List { items, .. }) = stack.last_mut() {
                            items.push(ListItem { task, blocks });
                        }
                    }
                }
                TagEnd::TableCell => {
                    if let Some(Container::Table {
                        current_row,
                        current_cell,
                        ..
                    }) = stack.last_mut()
                    {
                        if let Some(cell) = current_cell.take() {
                            current_row.push(cell);
                        }
                    }
                }
                TagEnd::TableHead => {
                    if let Some(Container::Table {
                        header,
                        in_head,
                        current_row,
                        ..
                    }) = stack.last_mut()
                    {
                        *header = std::mem::take(current_row);
                        *in_head = false;
                    }
                }
                TagEnd::TableRow => {
                    if let Some(Container::Table {
                        header,
                        rows,
                        in_head,
                        current_row,
                        ..
                    }) = stack.last_mut()
                    {
                        let finished = std::mem::take(current_row);
                        if *in_head {
                            *header = finished;
                        } else {
                            rows.push(finished);
                        }
                    }
                }
                TagEnd::Table => {
                    if let Some(Container::Table {
                        alignments,
                        header,
                        rows,
                        ..
                    }) = stack.pop()
                    {
                        if let Some(parent) = stack.last_mut() {
                            parent.push_block(Block::Table {
                                alignments,
                                header,
                                rows,
                            });
                        }
                    }
                }
                TagEnd::Strong => bold_depth = bold_depth.saturating_sub(1),
                TagEnd::Emphasis => italic_depth = italic_depth.saturating_sub(1),
                TagEnd::Strikethrough => strike_depth = strike_depth.saturating_sub(1),
                TagEnd::Link => {
                    if let Some((url, text)) = active_link.take() {
                        if let Some(top) = stack.last_mut() {
                            top.push_inline(Inline::Link { text, url, style });
                        }
                    }
                }
                TagEnd::Image => {
                    if let Some((url, alt)) = active_image.take() {
                        if let Some(top) = stack.last_mut() {
                            top.push_inline(Inline::Image { alt, url });
                        }
                    }
                }
                _ => {}
            },
            Event::Text(text) => {
                if let Some((_, alt)) = active_image.as_mut() {
                    alt.push_str(&text);
                } else if let Some((_, link_text)) = active_link.as_mut() {
                    link_text.push_str(&text);
                } else if let Some(Container::CodeBlock { code, .. }) = stack.last_mut() {
                    code.push_str(&text);
                } else if let Some(top) = stack.last_mut() {
                    top.push_inline(Inline::Text {
                        text: text.to_string(),
                        style,
                    });
                }
            }
            Event::Code(code) => {
                if let Some((_, link_text)) = active_link.as_mut() {
                    link_text.push_str(&code);
                } else if let Some(top) = stack.last_mut() {
                    top.push_inline(Inline::Code(code.to_string()));
                }
            }
            Event::SoftBreak => {
                if let Some((_, link_text)) = active_link.as_mut() {
                    link_text.push(' ');
                } else if let Some(top) = stack.last_mut() {
                    top.push_inline(Inline::SoftBreak);
                }
            }
            Event::HardBreak => {
                if let Some(top) = stack.last_mut() {
                    top.push_inline(Inline::HardBreak);
                }
            }
            Event::Rule => {
                if let Some(top) = stack.last_mut() {
                    top.push_block(Block::Rule);
                }
            }
            Event::TaskListMarker(checked) => {
                if let Some(Container::ListItem { task, .. }) = stack.last_mut() {
                    *task = Some((checked, range));
                }
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                let trimmed = html.trim();
                if trimmed.eq_ignore_ascii_case("<br>") || trimmed.eq_ignore_ascii_case("<br/>") || trimmed.eq_ignore_ascii_case("<br />") {
                    if let Some(top) = stack.last_mut() {
                        top.push_inline(Inline::HardBreak);
                    }
                }
            }
            _ => {}
        }
    }

    match stack.into_iter().next() {
        Some(Container::Root(blocks)) => blocks,
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_tables_code_and_tasks() {
        let md = "# Title\n\n- [x] Done\n- [ ] Todo\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n";
        let blocks = parse_markdown(md);
        assert_eq!(blocks.len(), 4);
        assert!(matches!(blocks[0], Block::Heading { level: 1, .. }));
        assert!(matches!(blocks[1], Block::List { .. }));
        assert!(matches!(blocks[2], Block::Table { .. }));
        assert!(matches!(blocks[3], Block::CodeBlock { .. }));
    }

    #[test]
    fn bundled_sample_document_parses() {
        let blocks = parse_markdown(include_str!("sample.md"));
        assert!(matches!(blocks.first(), Some(Block::Heading { level: 1, .. })));
        assert!(blocks.iter().any(|b| matches!(b, Block::Table { .. })));
        assert!(blocks.iter().any(|b| matches!(b, Block::CodeBlock { .. })));
    }
}
