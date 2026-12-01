#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fonts;
mod logo;
mod markdown;

use app::MarkdownApp;
use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Utility flag to regenerate assets/logo.png and assets/icon.ico
    if args.iter().any(|a| a == "--export-assets") {
        let assets_dir = PathBuf::from("assets");
        if let Err(err) = logo::export_assets(&assets_dir) {
            eprintln!("Failed to export logo assets: {err}");
            std::process::exit(1);
        }
        println!("Exported assets/logo.png and assets/icon.ico");
        return Ok(());
    }

    let initial_file = args.into_iter().next().map(PathBuf::from);

    let viewport = egui::ViewportBuilder::default()
        .with_title("MDown — Markdown Editor & Viewer")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([720.0, 480.0])
        .with_drag_and_drop(true)
        .with_icon(logo::window_icon());

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "MDown",
        native_options,
        Box::new(move |cc| Ok(Box::new(MarkdownApp::new(cc, initial_file)))),
    )
}
