use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use std::path::Path;
use std::sync::Arc;

pub const FONT_BOLD: &str = "Bold";
pub const FONT_ITALIC: &str = "Italic";
pub const FONT_BOLD_ITALIC: &str = "BoldItalic";

pub fn bold_family() -> FontFamily {
    FontFamily::Name(FONT_BOLD.into())
}

pub fn italic_family() -> FontFamily {
    FontFamily::Name(FONT_ITALIC.into())
}

pub fn bold_italic_family() -> FontFamily {
    FontFamily::Name(FONT_BOLD_ITALIC.into())
}

fn load_first_existing(candidates: &[&str]) -> Option<Vec<u8>> {
    for path in candidates {
        if Path::new(path).exists() {
            if let Ok(bytes) = std::fs::read(path) {
                return Some(bytes);
            }
        }
    }
    None
}

/// Configures Vietnamese- and Unicode-capable system fonts for crisp rendering
/// in both the monospace editor and the formatted Markdown preview.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let proportional_regular = load_first_existing(&[
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ]);

    let proportional_bold = load_first_existing(&[
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\tahomabd.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ]);

    let proportional_italic = load_first_existing(&[
        r"C:\Windows\Fonts\segoeuii.ttf",
        r"C:\Windows\Fonts\ariali.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf",
    ]);

    let proportional_bold_italic = load_first_existing(&[
        r"C:\Windows\Fonts\segoeuiz.ttf",
        r"C:\Windows\Fonts\arialbi.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-BoldOblique.ttf",
    ]);

    let monospace_regular = load_first_existing(&[
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\cour.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ]);

    // Fallback font chain from egui's built-ins
    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(bytes) = proportional_regular {
        fonts
            .font_data
            .insert("sys_prop".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "sys_prop".to_owned());
    }

    if let Some(bytes) = monospace_regular {
        fonts
            .font_data
            .insert("sys_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "sys_mono".to_owned());
    }

    // Dedicated bold, italic, and bold-italic families for rich Markdown typography
    let mut bold_chain = default_prop.clone();
    if let Some(bytes) = proportional_bold {
        fonts
            .font_data
            .insert("sys_bold".to_owned(), Arc::new(FontData::from_owned(bytes)));
        bold_chain.insert(0, "sys_bold".to_owned());
    } else if fonts.font_data.contains_key("sys_prop") {
        bold_chain.insert(0, "sys_prop".to_owned());
    }
    fonts.families.insert(bold_family(), bold_chain);

    let mut italic_chain = default_prop.clone();
    if let Some(bytes) = proportional_italic {
        fonts.font_data.insert(
            "sys_italic".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        italic_chain.insert(0, "sys_italic".to_owned());
    } else if fonts.font_data.contains_key("sys_prop") {
        italic_chain.insert(0, "sys_prop".to_owned());
    }
    fonts.families.insert(italic_family(), italic_chain);

    let mut bold_italic_chain = default_prop;
    if let Some(bytes) = proportional_bold_italic {
        fonts.font_data.insert(
            "sys_bold_italic".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        bold_italic_chain.insert(0, "sys_bold_italic".to_owned());
    } else if fonts.font_data.contains_key("sys_bold") {
        bold_italic_chain.insert(0, "sys_bold".to_owned());
    } else if fonts.font_data.contains_key("sys_prop") {
        bold_italic_chain.insert(0, "sys_prop".to_owned());
    }
    fonts.families.insert(bold_italic_family(), bold_italic_chain);

    ctx.set_fonts(fonts);
}
