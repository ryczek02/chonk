#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod scan;
mod tree;
mod treemap;
mod util;

use std::path::PathBuf;
use std::sync::Arc;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> eframe::Result {
    let arg = std::env::args_os().nth(1);
    if arg.as_deref().is_some_and(|a| a == "--version" || a == "-V") {
        println!("chonk {VERSION}");
        return Ok(());
    }
    // Optional: a folder to scan right away, e.g. `chonk ~/Downloads`.
    let start = arg.map(PathBuf::from);

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(format!("chonk {VERSION}"))
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 400.0])
            .with_icon(Arc::new(util::icon())),
        ..Default::default()
    };
    eframe::run_native("chonk", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, start)))))
}
