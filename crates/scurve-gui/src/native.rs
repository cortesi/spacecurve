//! Native window launchers.

use anyhow::Result;

use crate::{APP_NAME, GuiOptions, ScreenshotConfig, ScurveApp};

/// Initial size of the native window.
const WINDOW_SIZE: [f32; 2] = [800.0, 600.0];

/// Launch the native GUI application.
pub fn gui() -> Result<()> {
    gui_with_options(GuiOptions::default())
}

/// Launch the native GUI application with optional screenshot configuration.
///
/// When `screenshot_config` is provided, the app opens on the requested
/// target with animation paused, saves one rendered frame as a PNG, and exits.
pub fn gui_with_screenshot(screenshot_config: Option<ScreenshotConfig>) -> Result<()> {
    gui_with_options(GuiOptions {
        screenshot: screenshot_config,
        ..GuiOptions::default()
    })
}

/// Launch the native GUI with custom options, including dev/experimental
/// curves.
pub fn gui_with_options(options: GuiOptions) -> Result<()> {
    validate_gui_options(&options)?;

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(WINDOW_SIZE)
            .with_title(format!("{APP_NAME} gui")),
        ..Default::default()
    };

    eframe::run_native(
        &format!("{APP_NAME} gui"),
        native_options,
        Box::new(move |cc| Ok(Box::new(ScurveApp::with_options(cc, options)))),
    )
    .map_err(|e| anyhow::anyhow!(e.to_string()))?;

    Ok(())
}

/// Reject launch options that require features missing from the current build.
fn validate_gui_options(options: &GuiOptions) -> Result<()> {
    #[cfg(not(feature = "devtools"))]
    if options.enable_mcp {
        anyhow::bail!("--dev-mcp requires building scurve with --features devtools");
    }

    let _ = options;
    Ok(())
}
