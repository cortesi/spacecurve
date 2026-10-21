//! GUI application for exploring space‑filling curves using egui/eframe.

#[cfg(all(not(target_arch = "wasm32"), not(feature = "devtools")))]
use std::io::{Error, ErrorKind};
use std::{
    fs::File,
    io::BufWriter,
    path::PathBuf,
    result::Result as StdResult,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use eguidev::{
    DevMcp, DevUiExt, DiagnosticError, FixtureError, FixtureResponse, FixtureSpec, FrameGuard,
};
#[cfg(all(not(target_arch = "wasm32"), feature = "devtools"))]
use eguidev_runtime::attach as attach_runtime;
use serde_json::{Value, json};
use spacecurve::{DefaultCoord, DefaultIndex, registry};

/// Canonical application name used across the GUI.
pub const APP_NAME: &str = "spacecurve";

/// Primary repository URL for the application.
pub const APP_REPO_URL: &str = "https://github.com/cortesi/spacecurve";

/// Represents the currently active view pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pane {
    /// The gallery of static 2D curve previews.
    #[default]
    Atlas,
    /// The 2D curve visualization pane.
    TwoD,
    /// The 3D curve visualization pane.
    ThreeD,
    /// Display-sized samples of the curve's full AllRGB image.
    AllRgb,
}

/// Screenshot target specifying which UI state to capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenshotTarget {
    /// Capture the Atlas gallery.
    Atlas,
    /// Capture the 2D pane.
    TwoD,
    /// Capture the 3D pane.
    ThreeD,
    /// Capture the About dialog.
    About,
    /// Capture the settings dropdown (on 2D pane).
    Settings,
    /// Capture the settings dropdown on the 3D pane.
    Settings3D,
}

/// Configuration for screenshot mode.
#[derive(Debug, Clone)]
pub struct ScreenshotConfig {
    /// Which UI element to screenshot.
    pub target: ScreenshotTarget,
    /// Output file path for the PNG.
    pub output_path: PathBuf,
}

#[derive(Debug)]
/// Runtime state for screenshot capture requests.
struct ActiveScreenshot {
    /// Destination path for the PNG output.
    output_path: PathBuf,
    /// Whether we've already requested a frame capture.
    requested: bool,
}

/// Launch configuration for the GUI.
#[derive(Debug, Clone, Default)]
pub struct GuiOptions {
    /// Include experimental curves in the Atlas when true.
    pub include_experimental_curves: bool,
    /// Optional screenshot capture settings.
    pub screenshot: Option<ScreenshotConfig>,
    /// Enable developer overlay (frame timing, etc.).
    pub show_dev_overlay: bool,
    /// Enable the embedded DevMCP runtime when supported.
    pub enable_mcp: bool,
}

/// About dialog contents and helpers.
pub mod about;
/// Progressive AllRGB image rendering.
mod allrgb;
/// Gallery with planar, spatial, and AllRGB preview modes.
mod atlas;
/// Shared selection/cache helpers for 2D and 3D panes.
pub mod selection;
/// Shared helpers for snake overlays.
pub mod snake;
/// State management logic.
pub mod state;
/// Centralized theme constants (colors, fonts, spacing).
pub mod theme;
/// 3D view and interactions.
pub mod threed;
/// 2D view and interactions.
pub mod twod;
/// Reusable GUI widgets.
pub mod widgets;

pub use selection::{Selected3DCurve, SelectedCurve};
use state::AnimationController;
use threed::show_3d_pane;
use twod::show_2d_pane;

/// Settings shared between the 2D and 3D views.
pub struct SharedSettings {
    /// Opacity of the main curve rendering (0.0–1.0).
    pub curve_opacity: f32,
    /// Whether to draw long-jump segments in the main curve.
    pub curve_long_jumps: bool,
    /// Whether to draw long-jump segments in the snake overlay.
    pub snake_long_jumps: bool,
    /// Enable the animated snake overlay.
    pub snake_enabled: bool,
    /// Snake length as a percentage of curve length (0–50).
    pub snake_length: f32, // Percentage of curve length (0-50%)
    /// Snake speed, measured in segments per second.
    pub snake_speed: f32,
    /// Rotation speed of the 3D view (0–100 scale).
    pub spin_speed: f32,
}

impl Default for SharedSettings {
    fn default() -> Self {
        Self {
            curve_opacity: 0.35, // Default to 35% opacity
            curve_long_jumps: false,
            snake_long_jumps: false,
            snake_enabled: true,
            snake_length: 5.0, // Default to 5% of curve length
            snake_speed: 30.0, // Default snake speed (segments per second)
            spin_speed: 50.0,  // Default rotation speed (0-100 scale)
        }
    }
}

/// Mutable application state used by the GUI.
pub struct AppState {
    /// Currently selected pane.
    pub current_pane: Pane,
    /// Accumulated animation time in seconds.
    pub animation_time: f32,
    /// Global pause state for animations.
    pub paused: bool,
    /// Current rotation angle for the 3D view (radians).
    pub rotation_angle: f32,
    /// Whether the user is currently dragging in the 3D view.
    pub mouse_dragging: bool,
    /// Last X coordinate recorded during a drag gesture.
    pub last_mouse_x: f32,
    /// Accumulated time used to advance the snake animation.
    pub snake_time: f32,
    /// Whether the settings dropdown is currently open.
    pub settings_dropdown_open: bool,
    /// Persisted position for the settings dropdown to avoid frame-to-frame
    /// jitter.
    pub settings_dropdown_pos: Option<egui::Pos2>,
    /// Whether the About dialog is currently open.
    pub about_open: bool,
    /// Smoothed frame time in milliseconds (for dev overlay).
    pub frame_time_ms: Option<f32>,
    /// Latched frame time used for the UI (updates slowly for readability).
    pub frame_time_display_ms: Option<f32>,
    /// Last time (seconds) the display value was latched.
    pub frame_time_last_display_s: Option<f64>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            current_pane: Pane::Atlas,
            animation_time: 0.0,
            paused: false,
            rotation_angle: 0.0,
            mouse_dragging: false,
            last_mouse_x: 0.0,
            snake_time: 0.0,
            settings_dropdown_open: false,
            settings_dropdown_pos: None,
            about_open: false,
            frame_time_ms: None,
            frame_time_display_ms: None,
            frame_time_last_display_s: None,
        }
    }
}

/// Transient rendering buffers and cache state.
pub struct RenderCache {
    /// Observable state of the AllRGB renderer, reset by fixtures.
    allrgb_status: Option<allrgb::RenderStatus>,
    /// Observable atlas state, reset by fixtures; samplers stay on the UI
    /// thread.
    atlas_status: Option<Value>,
    /// Reusable buffer for 2D snake segment indices.
    pub snake_segments_2d: Vec<usize>,
    /// Reusable buffer for 3D snake segment indices.
    pub snake_segments_3d: Vec<usize>,
    /// Reusable membership mask for 2D snake lookups.
    pub snake_mask_2d: Vec<bool>,
    /// Reusable membership mask for 3D snake lookups.
    pub snake_mask_3d: Vec<bool>,
    /// Reusable inclusion mask for visible 3D snake segments.
    pub snake_included_3d: Vec<bool>,
    /// Latest canvas rect for positioning overlays relative to the view.
    pub last_canvas_rect: Option<egui::Rect>,
    /// Reusable buffer for 3D rendering (projected points).
    pub cache_3d_points: Vec<[f32; 3]>,
    /// Reusable buffer for 3D rendering (screen points).
    pub cache_3d_screen: Vec<egui::Pos2>,
    /// Reusable buffer for 3D rendering (connectivity).
    pub cache_connected: Vec<bool>,
    /// Reusable buffer for 3D rendering (shorten caps).
    pub cache_caps: Vec<(bool, bool)>,
    /// Reusable buffer for 3D rendering (depth sorting).
    pub cache_depths: Vec<(usize, f32)>,
    /// Reusable buffer for 2D rendering (screen points).
    pub cache_2d_screen: Vec<egui::Pos2>,
    /// Reusable buffer for 2D line segments.
    pub cache_2d_run: Vec<egui::Pos2>,
    /// Reusable buffer for depth binning (3D).
    pub cache_bins: Vec<Vec<usize>>,
}

impl Default for RenderCache {
    fn default() -> Self {
        Self {
            allrgb_status: None,
            atlas_status: None,
            snake_segments_2d: Vec::new(),
            snake_segments_3d: Vec::new(),
            snake_mask_2d: Vec::new(),
            snake_mask_3d: Vec::new(),
            snake_included_3d: Vec::new(),
            last_canvas_rect: None,
            cache_3d_points: Vec::new(),
            cache_3d_screen: Vec::new(),
            cache_connected: Vec::new(),
            cache_caps: Vec::new(),
            cache_depths: Vec::new(),
            cache_2d_screen: Vec::new(),
            cache_2d_run: Vec::new(),
            cache_bins: vec![Vec::new(); 128],
        }
    }
}

/// Mutable state that fixture handlers can reset.
///
/// Shared between the eframe rendering thread and the DevMCP runtime via
/// `Arc<Mutex<>>` so that fixture application does not depend on the
/// windowing system delivering frames.
pub struct FixtureState {
    /// 2D selection and cache state.
    pub selected_curve: SelectedCurve,
    /// 3D selection and cache state.
    pub selected_3d_curve: Selected3DCurve,
    /// Mutable app state shared across panes.
    pub app_state: AppState,
    /// Settings shared between panes.
    pub shared_settings: SharedSettings,
    /// Transient rendering caches.
    pub render_cache: RenderCache,
    /// Last frame time used to compute deltas.
    pub last_time: Option<f64>,
    /// CommonMark cache for the About dialog.
    pub commonmark_cache: egui_commonmark::CommonMarkCache,
}

/// Root eframe application.
pub struct ScurveApp {
    /// DevMCP integration handle.
    devmcp: DevMcp,
    /// Shared fixture-resettable state.
    state: Arc<Mutex<FixtureState>>,
    /// Curves available for selection in this run.
    available_curves: Vec<&'static str>,
    /// Active screenshot request state (when running in screenshot mode).
    screenshot: Option<ActiveScreenshot>,
    /// Whether to show developer diagnostics overlay.
    show_dev_overlay: bool,
    /// The sampler and texture belong to the UI thread, outside fixture locks.
    allrgb: allrgb::AllRgbView,
    /// Cached atlas geometry, mode, and progressive image previews.
    atlas: atlas::AtlasView,
}

/// Result type used when applying named DevMCP fixtures.
type FixtureResult = StdResult<(), String>;

impl FixtureState {
    /// Whether the current curve has a spatial view.
    fn supports_3d(&self) -> bool {
        registry::validate::<DefaultCoord, DefaultIndex>(&self.selected_curve.name, 3, 1).is_ok()
    }

    /// Change views without changing the selected curve or its viewing
    /// settings.
    fn navigate(&mut self, pane: Pane) {
        if matches!(pane, Pane::ThreeD | Pane::AllRgb) && !self.supports_3d() {
            return;
        }
        self.app_state.current_pane = pane;
        self.app_state.settings_dropdown_open = false;
        self.app_state.settings_dropdown_pos = None;
        self.app_state.mouse_dragging = false;
        self.selected_curve.info_open = false;
        self.selected_3d_curve.info_open = false;
        self.render_cache.last_canvas_rect = None;
    }

    /// Open an Atlas card, retaining view state when returning to the same
    /// curve.
    fn open_curve(&mut self, selected: SelectedCurve) {
        if selected.name != self.selected_curve.name {
            self.selected_3d_curve = Selected3DCurve::with_name(&selected.name);
            if let Ok(size) = registry::next_valid_size::<DefaultCoord, DefaultIndex>(
                &selected.name,
                3,
                self.selected_3d_curve.size,
            ) {
                self.selected_3d_curve.size = size;
            }
            self.selected_curve = selected;
        }
        self.navigate(Pane::TwoD);
    }

    /// Reset to a deterministic baseline.
    fn reset(&mut self, default_curve: &str) {
        self.selected_curve = SelectedCurve::with_name(default_curve);
        self.selected_3d_curve = Selected3DCurve::with_name(default_curve);
        self.app_state = AppState::default();
        self.app_state.current_pane = Pane::TwoD;
        self.app_state.paused = true;
        self.render_cache = RenderCache::default();
        self.shared_settings = SharedSettings {
            snake_enabled: false,
            ..SharedSettings::default()
        };
        self.last_time = None;
        self.commonmark_cache = Default::default();
    }

    /// Apply a named fixture.
    fn apply_fixture(&mut self, name: &str, default_curve: &str) -> FixtureResult {
        self.reset(default_curve);
        match name {
            "spacecurve.default" => Ok(()),
            "spacecurve.atlas" => {
                self.app_state.current_pane = Pane::Atlas;
                Ok(())
            }
            "spacecurve.about" => {
                self.app_state.about_open = true;
                Ok(())
            }
            "spacecurve.settings.2d" => {
                self.app_state.settings_dropdown_open = true;
                Ok(())
            }
            "spacecurve.3d" => {
                self.app_state.current_pane = Pane::ThreeD;
                Ok(())
            }
            "spacecurve.allrgb" => {
                self.app_state.current_pane = Pane::AllRgb;
                Ok(())
            }
            "spacecurve.settings.3d" => {
                self.app_state.current_pane = Pane::ThreeD;
                self.app_state.settings_dropdown_open = true;
                Ok(())
            }
            _ => Err(format!("unknown fixture: {name}")),
        }
    }
}

/// Fixtures that reset the GUI into known automation baselines.
fn gui_fixtures() -> Vec<FixtureSpec> {
    vec![
        FixtureSpec::new(
            "spacecurve.atlas",
            "Gallery of the available curves, initially in 2D mode.",
        )
        .ready("pane.atlas"),
        FixtureSpec::new(
            "spacecurve.default",
            "Stable 2D baseline with overlays closed and animation disabled.",
        )
        .ready("pane.2d.canvas"),
        FixtureSpec::new(
            "spacecurve.about",
            "Stable 2D baseline with the About dialog open.",
        )
        .ready("dialog.about"),
        FixtureSpec::new(
            "spacecurve.settings.2d",
            "Stable 2D baseline with the settings panel open.",
        )
        .ready("settings.snake_enabled"),
        FixtureSpec::new(
            "spacecurve.3d",
            "Stable 3D baseline with overlays closed and animation disabled.",
        )
        .ready("pane.3d.canvas"),
        FixtureSpec::new(
            "spacecurve.allrgb",
            "Progressive AllRGB image of the default curve.",
        )
        .ready("pane.allrgb.canvas"),
        FixtureSpec::new(
            "spacecurve.settings.3d",
            "Stable 3D baseline with the settings panel open.",
        )
        .ready("settings.spin_speed"),
    ]
}

/// Build the DevMCP handle, optionally attaching the native automation runtime.
fn build_devmcp(enable_mcp: bool, state: &Arc<Mutex<FixtureState>>, default_curve: &str) -> DevMcp {
    let state_for_handler = Arc::clone(state);
    let state_for_diagnostic = Arc::clone(state);
    let default_curve = default_curve.to_string();
    let devmcp = DevMcp::new()
        .fixtures(gui_fixtures())
        .on_fixture_runtime(move |call| {
            state_for_handler
                .lock()
                .expect("fixture state lock")
                .apply_fixture(&call.name, &default_curve)
                .map(|()| FixtureResponse::new())
                .map_err(|error| FixtureError::new("spacecurve_fixture", error))
        })
        .expect("hard-coded spacecurve fixture handler is unique")
        .diagnostic("render", move || {
            let state = state_for_diagnostic
                .lock()
                .map_err(|err| DiagnosticError::new("state_lock", err.to_string()))?;
            Ok(render_diagnostic(&state))
        })
        .expect("hard-coded render diagnostic name is unique");
    #[cfg(all(not(target_arch = "wasm32"), feature = "devtools"))]
    if enable_mcp {
        return attach_runtime(devmcp);
    }

    let _ = enable_mcp;
    devmcp
}

/// Return semantic render state for smoke tests and failure bundles.
fn render_diagnostic(state: &FixtureState) -> Value {
    json!({
        "pane": pane_name(state.app_state.current_pane),
        "atlas": state.render_cache.atlas_status,
        "allrgb": state.render_cache.allrgb_status.as_ref().map(allrgb::RenderStatus::diagnostic),
        "overlays": {
            "settings_open": state.app_state.settings_dropdown_open,
            "about_open": state.app_state.about_open,
        },
        "settings": {
            "curve_opacity": state.shared_settings.curve_opacity,
            "curve_long_jumps": state.shared_settings.curve_long_jumps,
            "snake_long_jumps": state.shared_settings.snake_long_jumps,
            "snake_enabled": state.shared_settings.snake_enabled,
            "snake_length": state.shared_settings.snake_length,
            "snake_speed": state.shared_settings.snake_speed,
            "spin_speed": state.shared_settings.spin_speed,
        },
        "two_d": {
            "curve": state.selected_curve.name,
            "size": state.selected_curve.size,
            "snake_offset": state.selected_curve.snake_offset,
            "screen_points": state.render_cache.cache_2d_screen.len(),
            "snake_segments": state.render_cache.snake_segments_2d.len(),
        },
        "three_d": {
            "curve": state.selected_3d_curve.name,
            "size": state.selected_3d_curve.size,
            "snake_offset": state.selected_3d_curve.snake_offset,
            "screen_points": state.render_cache.cache_3d_screen.len(),
            "snake_segments": state.render_cache.snake_segments_3d.len(),
            "rotation_angle": state.app_state.rotation_angle,
        },
    })
}

/// Return the stable diagnostic name for an app pane.
const fn pane_name(pane: Pane) -> &'static str {
    match pane {
        Pane::Atlas => "atlas",
        Pane::TwoD => "2d",
        Pane::ThreeD => "3d",
        Pane::AllRgb => "allrgb",
    }
}

impl ScurveApp {
    /// Construct a new app instance.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_options(cc, GuiOptions::default())
    }

    /// Construct a new app instance with optional screenshot configuration.
    pub fn with_screenshot_config(
        cc: &eframe::CreationContext<'_>,
        screenshot_config: Option<ScreenshotConfig>,
    ) -> Self {
        Self::with_options(
            cc,
            GuiOptions {
                screenshot: screenshot_config,
                ..GuiOptions::default()
            },
        )
    }

    /// Construct a new app instance with explicit launch options.
    pub fn with_options(cc: &eframe::CreationContext<'_>, options: GuiOptions) -> Self {
        // Configure visuals with our custom terminal theme
        theme::configure_visuals(&cc.egui_ctx);

        let include_experimental = options.include_experimental_curves;
        let mut available_curves = registry::curve_names(include_experimental);
        if available_curves.is_empty() {
            // Ensure we always have something to show even if filters change.
            available_curves = registry::curve_names(true);
        }
        let default_curve = available_curves
            .first()
            .copied()
            .unwrap_or(registry::CURVE_NAMES[0]);

        let mut app_state = AppState::default();
        let screenshot_config = options.screenshot;
        let mut screenshot_runtime = screenshot_config.as_ref().map(|cfg| ActiveScreenshot {
            output_path: cfg.output_path.clone(),
            requested: false,
        });

        // Configure initial state based on screenshot target
        if let Some(config) = screenshot_config {
            match config.target {
                ScreenshotTarget::Atlas => {
                    app_state.current_pane = Pane::Atlas;
                }
                ScreenshotTarget::TwoD => {
                    app_state.current_pane = Pane::TwoD;
                }
                ScreenshotTarget::ThreeD => {
                    app_state.current_pane = Pane::ThreeD;
                }
                ScreenshotTarget::About => {
                    app_state.current_pane = Pane::TwoD;
                    app_state.about_open = true;
                }
                ScreenshotTarget::Settings => {
                    app_state.current_pane = Pane::TwoD;
                    app_state.settings_dropdown_open = true;
                }
                ScreenshotTarget::Settings3D => {
                    app_state.current_pane = Pane::ThreeD;
                    app_state.settings_dropdown_open = true;
                }
            }
            // Pause animations for consistent screenshots
            app_state.paused = true;
        }

        let mut selected_curve = SelectedCurve::with_name(default_curve);
        if app_state.current_pane == Pane::Atlas {
            selected_curve.size =
                registry::next_valid_size::<DefaultCoord, DefaultIndex>(default_curve, 2, 16)
                    .expect("the default curve supports the Atlas preview size");
        }
        let state = Arc::new(Mutex::new(FixtureState {
            selected_curve,
            selected_3d_curve: Selected3DCurve::with_name(default_curve),
            app_state,
            shared_settings: Default::default(),
            render_cache: RenderCache::default(),
            last_time: None,
            commonmark_cache: Default::default(),
        }));

        Self {
            devmcp: build_devmcp(options.enable_mcp, &state, default_curve),
            state,
            available_curves,
            screenshot: screenshot_runtime.take(),
            show_dev_overlay: options.show_dev_overlay,
            allrgb: allrgb::AllRgbView::default(),
            atlas: atlas::AtlasView::default(),
        }
    }

    /// Render the Atlas breadcrumb and the selected curve's name.
    fn show_menu_bar(&self, s: &mut FixtureState, ui: &mut egui::Ui) {
        eguidev::container(ui, "app.menu_bar", |ui| {
            egui::Panel::top("menu_bar")
                .frame(egui::Frame::new().inner_margin(egui::Margin {
                    left: theme::menu_bar::PADDING_HORIZONTAL as i8,
                    right: theme::menu_bar::PADDING_HORIZONTAL as i8,
                    top: theme::menu_bar::PADDING_VERTICAL as i8,
                    bottom: theme::menu_bar::PADDING_VERTICAL as i8,
                }))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let title_response = ui.dev_link(
                            "app.title",
                            egui::RichText::new(APP_NAME)
                                .size(theme::font_size::TITLE)
                                .strong()
                                .color(theme::TEXT_HEADING),
                        );
                        if title_response.clicked()
                            && let Err(error) = webbrowser::open(APP_REPO_URL)
                        {
                            eprintln!("Failed to open browser: {error}");
                        }

                        ui.add_space(theme::menu_bar::TITLE_SPACING);

                        let mut pane = s.app_state.current_pane;
                        if ui
                            .dev_selectable_value(
                                "app.tab.atlas",
                                &mut pane,
                                Pane::Atlas,
                                egui::RichText::new("Atlas").size(15.0),
                            )
                            .clicked()
                        {
                            s.navigate(Pane::Atlas);
                        }

                        if s.app_state.current_pane != Pane::Atlas {
                            ui.label(egui::RichText::new("›").color(theme::TEXT_DIM));
                            let display_name = registry::find::<DefaultCoord, DefaultIndex>(
                                &s.selected_curve.name,
                            )
                            .map_or(s.selected_curve.name.as_str(), |entry| entry.display);
                            ui.dev_label(
                                "app.curve.name",
                                egui::RichText::new(display_name)
                                    .size(15.0)
                                    .color(theme::TEXT_HEADING),
                            );
                            match s.app_state.current_pane {
                                Pane::TwoD => widgets::curve_info_button(
                                    ui,
                                    &s.selected_curve.name,
                                    &mut s.selected_curve.info_open,
                                    2,
                                    s.selected_curve.size,
                                ),
                                Pane::ThreeD => widgets::curve_info_button(
                                    ui,
                                    &s.selected_3d_curve.name,
                                    &mut s.selected_3d_curve.info_open,
                                    3,
                                    s.selected_3d_curve.size,
                                ),
                                Pane::Atlas | Pane::AllRgb => {}
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(theme::menu_bar::BUTTON_PADDING);
                            if ui.dev_button("app.about.toggle", "About").clicked() {
                                s.app_state.about_open = !s.app_state.about_open;
                            }
                        });
                    });
                });
        });
    }

    /// Render dimensions and viewing controls within the selected curve.
    fn show_curve_menu(&self, s: &mut FixtureState, ui: &mut egui::Ui) {
        eguidev::container(ui, "curve.menu", |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(
                    theme::control_bar::PADDING_HORIZONTAL as i8,
                    theme::control_bar::PADDING_VERTICAL as i8,
                ))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut pane = s.app_state.current_pane;
                        ui.dev_selectable_value(
                            "curve.tab.2d",
                            &mut pane,
                            Pane::TwoD,
                            egui::RichText::new("2D").size(15.0),
                        );
                        if s.supports_3d() {
                            ui.add_space(theme::menu_bar::TAB_SPACING);
                            ui.dev_selectable_value(
                                "curve.tab.3d",
                                &mut pane,
                                Pane::ThreeD,
                                egui::RichText::new("3D").size(15.0),
                            );
                            ui.add_space(theme::menu_bar::TAB_SPACING);
                            ui.dev_selectable_value(
                                "curve.tab.allrgb",
                                &mut pane,
                                Pane::AllRgb,
                                egui::RichText::new("AllRGB").size(15.0),
                            );
                        }
                        if pane != s.app_state.current_pane {
                            s.navigate(pane);
                        }

                        if pane == Pane::AllRgb {
                            return;
                        }

                        ui.separator();
                        ui.label(
                            egui::RichText::new("Size:")
                                .size(theme::font_size::INFO)
                                .color(theme::TEXT_DIM),
                        );
                        match pane {
                            Pane::TwoD => widgets::size_selector_2d(
                                ui,
                                &mut s.selected_curve.size,
                                &s.selected_curve.name,
                                "size_selector",
                                "pane.2d.size",
                            ),
                            Pane::ThreeD => widgets::size_selector_3d(
                                ui,
                                &mut s.selected_3d_curve.size,
                                &s.selected_3d_curve.name,
                                "3d_size_selector",
                                "pane.3d.size",
                            ),
                            Pane::Atlas | Pane::AllRgb => {}
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let prefix = format!("pane.{}", pane_name(pane));
                            widgets::settings_dropdown(
                                ui,
                                &mut s.app_state.settings_dropdown_open,
                                &mut s.app_state.settings_dropdown_pos,
                                &mut s.shared_settings,
                                pane == Pane::ThreeD,
                                &format!("{prefix}.settings.toggle"),
                            );
                            ui.add_space(theme::spacing::SMALL);
                            widgets::pause_play_button(
                                ui,
                                &mut s.app_state.paused,
                                &format!("{prefix}.pause"),
                            );
                        });
                    });
                });
        });
        ui.separator();
    }

    /// Handle multi-frame screenshot capture and saving to disk.
    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(screenshot) = self.screenshot.as_mut() else {
            return;
        };

        // Request a screenshot on the second frame to ensure overlays are fully
        // drawn.
        if !screenshot.requested {
            screenshot.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            ctx.request_repaint();
            return;
        }

        let mut captured: Option<Arc<egui::ColorImage>> = None;
        ctx.input(|input| {
            for event in &input.events {
                if let egui::Event::Screenshot { image, .. } = event {
                    captured = Some(image.clone());
                    break;
                }
            }
        });

        if let Some(image) = captured {
            if let Err(err) = save_color_image(&screenshot.output_path, &image) {
                eprintln!("Failed to save screenshot: {err}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            // Keep driving frames until the platform delivers the screenshot
            // event.
            ctx.request_repaint();
        }
    }

    /// Smooth and store the latest frame time (ms) for dev overlay.
    fn update_frame_time(&self, s: &mut FixtureState, delta_seconds: f32, now_seconds: f64) {
        const DISPLAY_INTERVAL_S: f64 = 0.25;

        if !self.show_dev_overlay {
            return;
        }

        let ms = delta_seconds * 1000.0;
        let smoothed = match s.app_state.frame_time_ms {
            Some(prev) => prev * 0.85 + ms * 0.15,
            None => ms,
        };
        s.app_state.frame_time_ms = Some(smoothed);

        // Latch the display value at a slower cadence for readability
        let should_update = match s.app_state.frame_time_last_display_s {
            Some(last) => now_seconds - last >= DISPLAY_INTERVAL_S,
            None => true,
        };

        if should_update {
            s.app_state.frame_time_display_ms = Some(smoothed);
            s.app_state.frame_time_last_display_s = Some(now_seconds);
        }
    }

    /// Render a lightweight developer overlay showing smoothed frame time.
    fn show_frame_time_overlay(&self, s: &FixtureState, ctx: &egui::Context) {
        let Some(ms) = s
            .app_state
            .frame_time_display_ms
            .or(s.app_state.frame_time_ms)
        else {
            return;
        };
        let fps = if ms > 0.0 { 1000.0 / ms } else { 0.0 };

        let pos = if let Some(rect) = s.render_cache.last_canvas_rect {
            egui::pos2(rect.max.x - 12.0, rect.min.y + 12.0)
        } else {
            // Fallback to top-right of the window if no canvas was drawn yet
            let screen_rect = ctx.viewport_rect();
            egui::pos2(screen_rect.max.x - 12.0, screen_rect.min.y + 12.0)
        };

        egui::Area::new(egui::Id::new("dev_frame_time_overlay"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::PANEL_BACKGROUND)
                    .stroke(egui::Stroke::new(1.0, theme::BORDER))
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_min_width(130.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{ms:.1} ms"))
                                    .color(theme::TEXT_PRIMARY)
                                    .size(theme::font_size::INFO),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(format!("{fps:.1} fps"))
                                    .color(theme::TEXT_PRIMARY)
                                    .size(theme::font_size::INFO),
                            );
                        });
                    });
            });
    }

    /// Render the active main pane into the remaining content area.
    fn show_current_pane(&mut self, s: &mut FixtureState, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            if s.app_state.current_pane != Pane::Atlas {
                self.show_curve_menu(s, ui);
            }
            match s.app_state.current_pane {
                Pane::Atlas => {
                    if let Some((selected, pane)) =
                        self.atlas
                            .show(ui, &mut s.render_cache, &self.available_curves)
                    {
                        s.open_curve(selected);
                        s.navigate(pane);
                        ui.ctx().request_repaint();
                    }
                }
                Pane::TwoD => {
                    show_2d_pane(
                        ui,
                        &mut s.render_cache,
                        &mut s.selected_curve,
                        &s.shared_settings,
                    );
                }
                Pane::ThreeD => {
                    show_3d_pane(
                        ui,
                        &mut s.app_state,
                        &mut s.render_cache,
                        &mut s.selected_3d_curve,
                        &s.shared_settings,
                    );
                }
                Pane::AllRgb => {
                    s.render_cache.last_canvas_rect = Some(self.allrgb.show(
                        ui,
                        &s.selected_curve.name,
                        &mut s.render_cache.allrgb_status,
                    ));
                }
            }
        });
    }
}

impl eframe::App for ScurveApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut guard = self.state.lock().expect("fixture state lock");
        let s = &mut *guard;
        // Compute delta time using egui input time
        let now = ctx.input(|i| i.time);
        if let Some(prev) = s.last_time {
            let delta = (now - prev) as f32;
            let clamped_delta = delta.max(0.0);
            self.update_frame_time(s, clamped_delta, now);
            AnimationController::update(
                clamped_delta,
                &mut s.app_state,
                &s.shared_settings,
                &mut s.selected_curve,
                &mut s.selected_3d_curve,
            );
        }
        s.last_time = Some(now);

        // Only request a repaint when there is time-based animation to show
        let needs_repaint = (matches!(s.app_state.current_pane, Pane::TwoD | Pane::ThreeD)
            && !s.app_state.paused
            && (s.shared_settings.snake_enabled
                || (s.app_state.current_pane == Pane::ThreeD
                    && s.shared_settings.spin_speed > 0.0)))
            || self.devmcp.is_enabled();
        if needs_repaint {
            ctx.request_repaint();
        }
        if self.devmcp.is_enabled() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        drop(guard);

        self.handle_screenshot(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let devmcp = self.devmcp.clone();
        let _guard = FrameGuard::new(&devmcp, &ctx);
        let state = Arc::clone(&self.state);
        let mut guard = state.lock().expect("fixture state lock");
        let s = &mut *guard;
        self.show_menu_bar(s, ui);

        // Show About dialog if open
        if s.app_state.about_open {
            about::show_about_dialog(
                ui.ctx(),
                &mut s.app_state.about_open,
                &mut s.commonmark_cache,
            );
        }

        self.show_current_pane(s, ui);

        if self.show_dev_overlay {
            self.show_frame_time_overlay(s, ui.ctx());
        }
    }
}

/// Persist an egui `ColorImage` to disk as a PNG file.
fn save_color_image(path: &PathBuf, image: &egui::ColorImage) -> anyhow::Result<()> {
    use png::{BitDepth, ColorType, Encoder};

    let file = File::create(path)?;
    let buffered_file = BufWriter::new(file);
    let mut encoder = Encoder::new(buffered_file, image.size[0] as u32, image.size[1] as u32);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header()?;

    let mut data = Vec::with_capacity(image.pixels.len() * 4);
    for color in &image.pixels {
        let [red, green, blue, alpha] = color.to_srgba_unmultiplied();
        data.extend_from_slice(&[red, green, blue, alpha]);
    }

    writer.write_image_data(&data)?;
    Ok(())
}

/// Launch the native GUI application (non‑wasm targets).
#[cfg(not(target_arch = "wasm32"))]
pub fn gui() -> Result<()> {
    gui_with_options(GuiOptions::default())
}

/// Launch the native GUI application with optional screenshot configuration.
///
/// When `screenshot_config` is provided, the app will:
/// 1. Set the `EFRAME_SCREENSHOT_TO` environment variable
/// 2. Initialize the UI to show the requested target
/// 3. Render one frame and save the screenshot
/// 4. Exit automatically (when compiled with `__screenshot` feature)
#[cfg(not(target_arch = "wasm32"))]
pub fn gui_with_screenshot(screenshot_config: Option<ScreenshotConfig>) -> Result<()> {
    gui_with_options(GuiOptions {
        screenshot: screenshot_config,
        ..GuiOptions::default()
    })
}

/// Launch the native GUI with custom options, including dev/experimental
/// curves.
#[cfg(not(target_arch = "wasm32"))]
pub fn gui_with_options(options: GuiOptions) -> Result<()> {
    validate_gui_options(&options)?;

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(theme::window::DEFAULT_SIZE)
            .with_title(format!("{APP_NAME} gui")),
        ..Default::default()
    };

    let options_clone = options;

    eframe::run_native(
        &format!("{APP_NAME} gui"),
        native_options,
        Box::new(move |cc| Ok(Box::new(ScurveApp::with_options(cc, options_clone)))),
    )
    .map_err(|e| anyhow::anyhow!(e.to_string()))?;

    Ok(())
}

/// Reject launch options that require features missing from the current build.
#[cfg(not(target_arch = "wasm32"))]
fn validate_gui_options(options: &GuiOptions) -> Result<()> {
    #[cfg(not(feature = "devtools"))]
    if options.enable_mcp {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "--dev-mcp requires building scurve with --features devtools",
        )
        .into());
    }

    let _ = options;
    Ok(())
}

/// Stub entrypoint used by the wasm target; the real start is in `src/web.rs`.
#[cfg(target_arch = "wasm32")]
pub fn gui() -> Result<()> {
    // Web is launched from src/web.rs using eframe's WebRunner
    Ok(())
}

#[cfg(test)]
mod navigation_tests {
    use super::*;

    fn state() -> FixtureState {
        FixtureState {
            selected_curve: SelectedCurve::default(),
            selected_3d_curve: Selected3DCurve::default(),
            app_state: AppState::default(),
            shared_settings: SharedSettings::default(),
            render_cache: RenderCache::default(),
            last_time: None,
            commonmark_cache: Default::default(),
        }
    }

    fn card(name: &str) -> SelectedCurve {
        let mut selected = SelectedCurve::with_name(name);
        selected.size = registry::next_valid_size::<DefaultCoord, DefaultIndex>(name, 2, 16)
            .expect("valid Atlas preview");
        selected
    }

    #[test]
    fn atlas_selection_initializes_both_dimensions_before_rendering() {
        let mut s = state();
        // Start with a different selection so every card changes the curve.
        s.open_curve(card("scan"));
        for name in registry::curve_names(false) {
            s.navigate(Pane::Atlas);
            s.open_curve(card(name));
            assert_eq!(s.app_state.current_pane, Pane::TwoD);
            assert_eq!(s.selected_curve.name, name);
            assert_eq!(s.selected_3d_curve.name, name);
            assert_eq!(
                s.selected_curve.ensure_cached_points().unwrap().len(),
                s.selected_curve.size.pow(2) as usize,
            );
            if s.supports_3d() {
                s.navigate(Pane::ThreeD);
                assert_eq!(s.app_state.current_pane, Pane::ThreeD);
                assert_eq!(
                    s.selected_3d_curve.ensure_cached_points().unwrap().len(),
                    s.selected_3d_curve.size.pow(3) as usize,
                );
            }
        }
    }

    #[test]
    fn returning_to_a_curve_preserves_view_settings_and_closes_overlays() {
        let mut s = state();
        s.open_curve(card("meurthe"));
        s.selected_curve.size = 81;
        s.selected_3d_curve.size = 27;
        s.app_state.paused = true;
        s.app_state.rotation_angle = 1.5;
        s.shared_settings.curve_opacity = 0.8;
        s.selected_curve.snake_offset = 10.0;
        s.selected_3d_curve.snake_offset = 20.0;
        for pane in [Pane::ThreeD, Pane::TwoD, Pane::AllRgb, Pane::Atlas] {
            s.app_state.settings_dropdown_open = true;
            s.app_state.settings_dropdown_pos = Some(egui::pos2(10.0, 20.0));
            s.app_state.mouse_dragging = true;
            s.selected_curve.info_open = true;
            s.selected_3d_curve.info_open = true;
            s.navigate(pane);
            assert_eq!(s.app_state.current_pane, pane);
            assert!(!s.app_state.settings_dropdown_open);
            assert!(s.app_state.settings_dropdown_pos.is_none());
            assert!(!s.app_state.mouse_dragging);
            assert!(!s.selected_curve.info_open);
            assert!(!s.selected_3d_curve.info_open);
        }
        s.open_curve(card("meurthe"));
        assert_eq!(s.app_state.current_pane, Pane::TwoD);
        assert_eq!(s.selected_curve.size, 81);
        assert_eq!(s.selected_3d_curve.size, 27);
        assert_eq!(s.selected_curve.snake_offset, 10.0);
        assert_eq!(s.selected_3d_curve.snake_offset, 20.0);
        assert!(s.app_state.paused);
        assert_eq!(s.app_state.rotation_angle, 1.5);
        assert_eq!(s.shared_settings.curve_opacity, 0.8);
    }

    #[test]
    fn allrgb_does_not_advance_inactive_curve_animations() {
        let mut s = state();
        s.open_curve(card("loom"));
        s.app_state.paused = false;
        s.shared_settings.snake_enabled = true;
        s.navigate(Pane::AllRgb);
        assert_eq!(s.app_state.current_pane, Pane::AllRgb);
        AnimationController::update(
            1.0,
            &mut s.app_state,
            &s.shared_settings,
            &mut s.selected_curve,
            &mut s.selected_3d_curve,
        );
        assert_eq!(s.app_state.animation_time, 0.0);
        assert_eq!(s.app_state.rotation_angle, 0.0);
        assert_eq!(s.selected_curve.snake_offset, 0.0);
        assert_eq!(s.selected_3d_curve.snake_offset, 0.0);
    }

    #[test]
    fn switching_curves_opens_the_selected_spatial_and_rgb_views() {
        let mut s = state();
        s.navigate(Pane::ThreeD);
        s.navigate(Pane::Atlas);
        s.open_curve(card("moore"));
        assert!(s.supports_3d());
        s.navigate(Pane::ThreeD);
        assert_eq!(s.app_state.current_pane, Pane::ThreeD);
        s.navigate(Pane::AllRgb);
        assert_eq!(s.app_state.current_pane, Pane::AllRgb);
        assert_eq!(s.selected_curve.name, "moore");
        assert_eq!(s.selected_3d_curve.name, "moore");
        s.navigate(Pane::Atlas);
        s.open_curve(card("coil"));
        s.navigate(Pane::ThreeD);
        assert_eq!(s.app_state.current_pane, Pane::ThreeD);
        assert_eq!(s.selected_curve.name, "coil");
        assert_eq!(s.selected_3d_curve.name, "coil");
        assert_eq!(s.selected_3d_curve.size, 9);
    }
}
