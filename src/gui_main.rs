mod app;
mod commands;
mod config;
mod formatting;
mod gui;
mod kitty_preview;
mod persistence;
mod split_view;
mod telegram;
mod utils;
mod widgets;

use anyhow::Result;

fn main() -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let config = config::Config::load_if_exists()?;

    eframe::run_native(
        "Telegram Rust",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_inner_size([1280.0, 800.0])
                .with_min_inner_size([900.0, 560.0]),
            ..Default::default()
        },
        Box::new(move |_creation_context| Ok(Box::new(gui::GuiApp::new(runtime, config)))),
    )
    .map_err(|error| anyhow::anyhow!("Failed to start GUI: {error}"))?;
    Ok(())
}
