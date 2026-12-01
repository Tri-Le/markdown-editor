use eframe::egui::{self, Color32, CornerRadius, Pos2, Sense, Shape, Stroke, StrokeKind, Vec2};
use std::path::Path;

/// Canonical 512x512 coordinate space for the MDown logo:
/// White background, uppercase black 'M', with the middle 'V' detached by
/// two thin white vertical stripes to form a downward-pointing arrow.
const DESIGN_SIZE: f32 = 512.0;

/// Convex polygon pieces forming the uppercase 'M' with detached downward V-arrow.
const LOGO_POLYGONS: &[&[(f32, f32)]] = &[
    // 1. Left vertical leg of M
    &[(84.0, 96.0), (146.0, 96.0), (146.0, 416.0), (84.0, 416.0)],
    // 2. Left diagonal arm of detached center V-arrow (separated by 15px thin white vertical stripe)
    &[(161.0, 96.0), (256.0, 260.0), (256.0, 378.0), (161.0, 214.0)],
    // 3. Right diagonal arm of detached center V-arrow
    &[(256.0, 260.0), (351.0, 96.0), (351.0, 214.0), (256.0, 378.0)],
    // 4. Inner center seam patch (stays strictly inside the V so the apex stays razor-sharp)
    &[(255.0, 262.0), (257.0, 262.0), (257.0, 374.0), (255.0, 374.0)],
    // 5. Right vertical leg of M (separated by 15px thin white vertical stripe)
    &[(366.0, 96.0), (428.0, 96.0), (428.0, 416.0), (366.0, 416.0)],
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

/// Encodes a standards-compliant multi-resolution Windows ICO (16..256 px).
/// Sizes < 256 use 32-bit BGRA DIB + AND mask; 256 px uses embedded PNG.
fn encode_multi_ico(sizes: &[u32]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut payloads: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());

    for &size in sizes {
        let rgba = render_rgba(size, 0.125);
        if size >= 256 {
            let mut png_bytes = Vec::new();
            let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
            use image::ImageEncoder;
            encoder.write_image(&rgba, size, size, image::ExtendedColorType::Rgba8)?;
            payloads.push((size, png_bytes));
        } else {
            let and_row_stride = ((size + 31) / 32) * 4;
            let xor_bytes = size * size * 4;
            let and_bytes = and_row_stride * size;
            let mut dib = Vec::with_capacity((40 + xor_bytes + and_bytes) as usize);

            // BITMAPINFOHEADER (40 bytes)
            dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
            dib.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
            dib.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
            dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
            dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
            dib.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
            dib.extend_from_slice(&(xor_bytes + and_bytes).to_le_bytes()); // biSizeImage
            dib.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
            dib.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
            dib.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
            dib.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

            // XOR bitmap (bottom-up BGRA)
            for y in (0..size).rev() {
                for x in 0..size {
                    let idx = ((y * size + x) * 4) as usize;
                    dib.push(rgba[idx + 2]); // B
                    dib.push(rgba[idx + 1]); // G
                    dib.push(rgba[idx]); // R
                    dib.push(rgba[idx + 3]); // A
                }
            }

            // AND mask (bottom-up, 1 bpp, 4-byte aligned rows)
            for y in (0..size).rev() {
                let mut row = vec![0u8; and_row_stride as usize];
                for x in 0..size {
                    let alpha = rgba[((y * size + x) * 4 + 3) as usize];
                    if alpha == 0 {
                        row[(x / 8) as usize] |= 1 << (7 - (x % 8));
                    }
                }
                dib.extend_from_slice(&row);
            }

            payloads.push((size, dib));
        }
    }

    let count = payloads.len() as u16;
    let mut ico = Vec::new();
    // ICONDIR header (6 bytes)
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (count as u32) * 16u32;
    for (size, data) in &payloads {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        ico.push(dim); // bWidth
        ico.push(dim); // bHeight
        ico.push(0); // bColorCount
        ico.push(0); // bReserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        ico.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes()); // dwBytesInRes
        ico.extend_from_slice(&offset.to_le_bytes()); // dwImageOffset
        offset += data.len() as u32;
    }

    for (_, data) in payloads {
        ico.extend_from_slice(&data);
    }

    Ok(ico)
}

/// Exports high-resolution PNG and multi-size Windows ICO logo files into `assets/`.
pub fn export_assets(assets_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(assets_dir)?;

    // 512x512 PNG
    let png_size = 512u32;
    let png_rgba = render_rgba(png_size, 0.125);
    let png_img = image::RgbaImage::from_raw(png_size, png_size, png_rgba)
        .ok_or("Failed to construct RGBA image")?;
    png_img.save(assets_dir.join("logo.png"))?;

    // Multi-resolution Windows ICO (16, 24, 32, 48, 64, 256 px)
    let ico_bytes = encode_multi_ico(&[16, 24, 32, 48, 64, 256])?;
    std::fs::write(assets_dir.join("icon.ico"), ico_bytes)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_raster_contains_white_bg_and_black_m_with_detached_v_arrow() {
        let size = 128u32;
        let rgba = render_rgba(size, 0.125);
        assert_eq!(rgba.len(), (size * size * 4) as usize);

        // Top-center should be pure white background
        let bg_idx = ((10 * size + 64) * 4) as usize;
        assert_eq!(&rgba[bg_idx..bg_idx + 4], &[255, 255, 255, 255]);

        // Left vertical leg of M (x ~ 116/512 * 128 = 29, y ~ 256/512 * 128 = 64) should be black
        let stem_idx = ((64 * size + 29) * 4) as usize;
        assert_eq!(&rgba[stem_idx..stem_idx + 4], &[0, 0, 0, 255]);

        // Left thin white vertical stripe (x ~ 153/512 * 128 = 38, y ~ 156/512 * 128 = 39) should be white
        let stripe_idx = ((39 * size + 38) * 4) as usize;
        assert_eq!(&rgba[stripe_idx..stripe_idx + 4], &[255, 255, 255, 255]);

        // Center downward V-arrow body (x = 64, y ~ 312/512 * 128 = 78) should be black
        let arrow_idx = ((78 * size + 64) * 4) as usize;
        assert_eq!(&rgba[arrow_idx..arrow_idx + 4], &[0, 0, 0, 255]);

        // Right vertical leg of M (x ~ 396/512 * 128 = 99, y = 64) should be black
        let right_idx = ((64 * size + 99) * 4) as usize;
        assert_eq!(&rgba[right_idx..right_idx + 4], &[0, 0, 0, 255]);
    }
}
