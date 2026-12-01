use eframe::egui::{self, Color32, CornerRadius, Pos2, Sense, Shape, Stroke, StrokeKind, Vec2};
use std::path::Path;

/// Canonical 512x512 coordinate space for the MDown logo:
/// White background, uppercase black 'M', with a downward-pointing arrow
/// and two small side barbs at the foot of the final (right) stroke.
const DESIGN_SIZE: f32 = 512.0;

/// Exact 5 convex polygon pieces forming the uppercase 'M' with downward arrow.
const LOGO_POLYGONS: &[&[(f32, f32)]] = &[
    // 1. Left vertical stem
    &[(92.0, 98.0), (146.0, 98.0), (146.0, 412.0), (92.0, 412.0)],
    // 2. Left diagonal stroke (slight internal overlap prevents AA hairline seams)
    &[(144.0, 98.0), (245.0, 238.0), (245.0, 330.0), (144.0, 190.0)],
    // 3. Right diagonal stroke
    &[(243.0, 238.0), (344.0, 98.0), (344.0, 190.0), (243.0, 330.0)],
    // 4. Right vertical stem (stops where the downward arrowhead begins)
    &[(342.0, 98.0), (396.0, 98.0), (396.0, 352.0), (342.0, 352.0)],
    // 5. Downward-pointing arrowhead with two small side barbs at foot of last stroke
    &[(314.0, 350.0), (424.0, 350.0), (369.0, 416.0)],
];

/// Point-in-convex-polygon test (clockwise winding in screen coordinates: +X right, +Y down).
fn point_in_convex_poly(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
    let n = poly.len();
    for i in 0..n {
        let (x1, y1) = poly[i];
        let (x2, y2) = poly[(i + 1) % n];
        let cross = (x2 - x1) * (py - y1) - (y2 - y1) * (px - x1);
        if cross < 0.0 {
            return false;
        }
    }
    true
}

fn point_in_logo_mark(x: f32, y: f32) -> bool {
    LOGO_POLYGONS.iter().any(|poly| point_in_convex_poly(x, y, poly))
}

fn point_in_rounded_rect(x: f32, y: f32, size: f32, radius: f32) -> bool {
    if radius <= 0.0 {
        return x >= 0.0 && x <= size && y >= 0.0 && y <= size;
    }
    let inner_min = radius;
    let inner_max = size - radius;
    let dx = if x < inner_min {
        inner_min - x
    } else if x > inner_max {
        x - inner_max
    } else {
        0.0
    };
    let dy = if y < inner_min {
        inner_min - y
    } else if y > inner_max {
        y - inner_max
    } else {
        0.0
    };
    dx * dx + dy * dy <= radius * radius
}

/// Rasterizes the logo into an RGBA8 buffer of `size x size` pixels with 4x4 supersampling.
pub fn render_rgba(size: u32, corner_radius_ratio: f32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let radius = DESIGN_SIZE * corner_radius_ratio;
    let samples = 4u32;
    let total_samples = (samples * samples) as f32;

    for py in 0..size {
        for px in 0..size {
            let mut bg_hits = 0.0f32;
            let mut fg_hits = 0.0f32;

            for sy in 0..samples {
                for sx in 0..samples {
                    let fx = (px as f32 + (sx as f32 + 0.5) / samples as f32) / size as f32
                        * DESIGN_SIZE;
                    let fy = (py as f32 + (sy as f32 + 0.5) / samples as f32) / size as f32
                        * DESIGN_SIZE;

                    if point_in_rounded_rect(fx, fy, DESIGN_SIZE, radius) {
                        bg_hits += 1.0;
                        if point_in_logo_mark(fx, fy) {
                            fg_hits += 1.0;
                        }
                    }
                }
            }

            let idx = ((py * size + px) * 4) as usize;
            if bg_hits > 0.0 {
                let alpha = (bg_hits / total_samples).clamp(0.0, 1.0);
                let ink = (fg_hits / bg_hits).clamp(0.0, 1.0);
                let rgb = ((1.0 - ink) * 255.0).round() as u8;
                rgba[idx] = rgb;
                rgba[idx + 1] = rgb;
                rgba[idx + 2] = rgb;
                rgba[idx + 3] = (alpha * 255.0).round() as u8;
            }
        }
    }

    rgba
}

/// Builds the native window & taskbar icon (`eframe::egui::IconData`).
pub fn window_icon() -> egui::IconData {
    let size = 64u32;
    let rgba = render_rgba(size, 0.125);
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

/// Paints a crisp vector version of the logo directly in the egui UI.
pub fn paint_logo(ui: &mut egui::Ui, size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let rounding = CornerRadius::same((size * 0.16).round().clamp(3.0, 14.0) as u8);

        // Pure white background badge with a subtle border so it stays crisp on light themes too.
        painter.rect_filled(rect, rounding, Color32::WHITE);
        let border_color = if ui.visuals().dark_mode {
            Color32::from_gray(220)
        } else {
            Color32::from_gray(205)
        };
        painter.rect_stroke(rect, rounding, Stroke::new(1.0_f32, border_color), StrokeKind::Inside);

        let scale = size / DESIGN_SIZE;
        let to_screen = |pt: &(f32, f32)| -> Pos2 {
            Pos2::new(rect.min.x + pt.0 * scale, rect.min.y + pt.1 * scale)
        };

        for poly in LOGO_POLYGONS {
            let points: Vec<Pos2> = poly.iter().map(to_screen).collect();
            painter.add(Shape::convex_polygon(points, Color32::BLACK, Stroke::NONE));
        }
    }
    response
}

/// Exports high-resolution PNG and Windows ICO logo files into `assets/`.
pub fn export_assets(assets_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(assets_dir)?;

    // 512x512 PNG
    let png_size = 512u32;
    let png_rgba = render_rgba(png_size, 0.125);
    let png_img = image::RgbaImage::from_raw(png_size, png_size, png_rgba)
        .ok_or("Failed to construct RGBA image")?;
    png_img.save(assets_dir.join("logo.png"))?;

    // 256x256 Windows ICO
    let ico_size = 256u32;
    let ico_rgba = render_rgba(ico_size, 0.125);
    let ico_img = image::RgbaImage::from_raw(ico_size, ico_size, ico_rgba)
        .ok_or("Failed to construct ICO image")?;
    ico_img.save_with_format(assets_dir.join("icon.ico"), image::ImageFormat::Ico)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_raster_contains_white_bg_and_black_m_with_arrow() {
        let size = 128u32;
        let rgba = render_rgba(size, 0.125);
        assert_eq!(rgba.len(), (size * size * 4) as usize);

        // Top-center should be pure white background
        let bg_idx = ((10 * size + 64) * 4) as usize;
        assert_eq!(&rgba[bg_idx..bg_idx + 4], &[255, 255, 255, 255]);

        // Left vertical stem of M (x ~ 119/512 * 128 = 30, y ~ 256/512 * 128 = 64) should be black
        let stem_idx = ((64 * size + 30) * 4) as usize;
        assert_eq!(&rgba[stem_idx..stem_idx + 4], &[0, 0, 0, 255]);

        // Arrowhead center (x ~ 369/512 * 128 = 92, y ~ 375/512 * 128 = 94) should be black
        let arrow_idx = ((94 * size + 92) * 4) as usize;
        assert_eq!(&rgba[arrow_idx..arrow_idx + 4], &[0, 0, 0, 255]);
    }
}
