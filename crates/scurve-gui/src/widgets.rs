use egui::{
    self, Response, Slider,
    epaint::{Shadow, Stroke},
};
use eguidev::{
    WidgetMeta, WidgetRange, WidgetRole, WidgetRoleMeta, WidgetValue, take_widget_value_override,
};
use spacecurve::{DefaultCoord, DefaultIndex, curve_from_name, registry};

use crate::theme;

/// Record widget metadata for a custom-drawn control.
fn track_widget(ui: &egui::Ui, id: impl Into<String>, response: &Response, mut meta: WidgetMeta) {
    meta.visible = ui.is_visible() && ui.is_rect_visible(response.rect);
    eguidev::track_response(id, response, meta);
}

/// Apply a queued combo-box override and return the selected option index.
fn combo_override_index(ui: &egui::Ui, widget_id: &str, option_count: usize) -> Option<usize> {
    let updated = match take_widget_value_override(ui, widget_id) {
        Some(WidgetValue::Int(updated)) => usize::try_from(updated).ok(),
        Some(WidgetValue::Float(updated)) => Some(updated as usize),
        _ => None,
    }?;
    (updated < option_count).then_some(updated)
}

/// Apply a queued boolean override to a custom widget-backed value.
fn apply_bool_override(ui: &egui::Ui, widget_id: &str, value: &mut bool) -> bool {
    let updated = match take_widget_value_override(ui, widget_id) {
        Some(WidgetValue::Bool(updated)) => Some(updated),
        _ => None,
    };
    if let Some(updated) = updated {
        *value = updated;
        return true;
    }
    false
}

/// Apply a queued numeric override to a custom widget-backed value.
fn apply_f32_override(ui: &egui::Ui, widget_id: &str, value: &mut f32) -> bool {
    let updated = match take_widget_value_override(ui, widget_id) {
        Some(WidgetValue::Float(updated)) => Some(updated as f32),
        Some(WidgetValue::Int(updated)) => Some(updated as f32),
        _ => None,
    };
    if let Some(updated) = updated {
        *value = updated;
        return true;
    }
    false
}

/// Add a slider with themed rail and fill colors for better visibility.
pub fn themed_slider(ui: &mut egui::Ui, slider: Slider<'_>) -> Response {
    // Override widget visuals for the slider
    let old_noninteractive_bg = ui.visuals().widgets.noninteractive.bg_fill;
    let old_inactive_bg = ui.visuals().widgets.inactive.bg_fill;
    let old_inactive_fg = ui.visuals().widgets.inactive.fg_stroke.color;

    ui.visuals_mut().widgets.noninteractive.bg_fill = theme::SLIDER_RAIL;
    ui.visuals_mut().widgets.inactive.bg_fill = theme::SLIDER_RAIL;
    ui.visuals_mut().widgets.inactive.fg_stroke.color = theme::SLIDER_FILL;

    let response = ui.add(slider);

    // Restore original visuals
    ui.visuals_mut().widgets.noninteractive.bg_fill = old_noninteractive_bg;
    ui.visuals_mut().widgets.inactive.bg_fill = old_inactive_bg;
    ui.visuals_mut().widgets.inactive.fg_stroke.color = old_inactive_fg;

    response
}

/// Checkbox with a distinct neon-backed card for better contrast.
pub fn neon_checkbox(ui: &mut egui::Ui, checked: &mut bool, label: &str) -> Response {
    let fill = if *checked {
        theme::TOGGLE_BG_ACTIVE
    } else {
        theme::TOGGLE_BG
    };

    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .corner_radius(egui::CornerRadius::same(3))
        .show(ui, |ui| ui.checkbox(checked, label))
        .inner
}

/// Minimal heading used inside settings sections.
fn section_header(ui: &mut egui::Ui, title: &str) {
    ui.label(
        egui::RichText::new(title)
            .strong()
            .color(theme::TEXT_HEADING)
            .size(theme::font_size::LABEL),
    );
}

/// Slider row with aligned label and themed slider control.
fn slider_row(ui: &mut egui::Ui, label: &str, slider: Slider<'_>) -> Response {
    const LABEL_WIDTH: f32 = 74.0;

    ui.horizontal(|ui| {
        ui.add_sized(
            [LABEL_WIDTH, 0.0],
            egui::Label::new(
                egui::RichText::new(label)
                    .color(theme::TEXT_BODY)
                    .size(theme::font_size::LABEL),
            ),
        );
        ui.add_space(theme::spacing::SMALL);
        themed_slider(ui, slider)
    })
    .inner
}

/// Slider row that shows a fixed-width value label to prevent layout jitter.
fn slider_row_with_value(
    ui: &mut egui::Ui,
    label: &str,
    slider: Slider<'_>,
    value: impl Into<String>,
) -> Response {
    const LABEL_WIDTH: f32 = 74.0;
    const VALUE_WIDTH: f32 = 80.0;

    ui.horizontal(|ui| {
        ui.add_sized(
            [LABEL_WIDTH, 0.0],
            egui::Label::new(
                egui::RichText::new(label)
                    .color(theme::TEXT_BODY)
                    .size(theme::font_size::LABEL),
            ),
        );

        let slider_width = (ui.available_width() - VALUE_WIDTH - theme::spacing::SMALL).max(80.0);
        let response = ui.add_sized([slider_width, 0.0], slider.show_value(false));

        ui.add_space(theme::spacing::SMALL);
        ui.add_sized(
            [VALUE_WIDTH, 0.0],
            egui::Label::new(
                egui::RichText::new(value.into())
                    .monospace()
                    .color(theme::TEXT_SECONDARY),
            ),
        );

        response
    })
    .inner
}

/// Configuration for the reusable curve-selector helpers.
pub struct CurveSelectorConfig<'a> {
    /// Stable DevMCP id for the combo box.
    pub widget_id: &'a str,
    /// Unique egui id salt for popup state.
    pub id_salt: &'a str,
    /// Whether the info popup is currently open.
    pub info_open: &'a mut bool,
    /// Dimensionality of the selected curve.
    pub dim: u32,
    /// Current curve size used for info rendering.
    pub size: u32,
}

/// Curve selector combo box only (without label).
/// Use this when you want to style the label separately.
pub fn curve_selector_combo(
    ui: &mut egui::Ui,
    curve_name: &mut String,
    available_curves: &[&str],
    config: CurveSelectorConfig<'_>,
) {
    let CurveSelectorConfig {
        widget_id,
        id_salt,
        info_open,
        dim,
        size,
    } = config;

    if let Some(updated) = combo_override_index(ui, widget_id, available_curves.len()) {
        *curve_name = available_curves[updated].to_string();
    }

    // Track if any curve was selected
    let mut curve_was_selected = false;

    let combo_response = egui::ComboBox::from_id_salt(id_salt)
        .selected_text(&*curve_name)
        .show_ui(ui, |ui| {
            for &name in available_curves {
                if ui
                    .selectable_value(curve_name, name.to_string(), name)
                    .clicked()
                {
                    curve_was_selected = true;
                }
            }
        });

    let selected_index = available_curves
        .iter()
        .position(|name| *name == curve_name.as_str())
        .unwrap_or(0);
    track_widget(
        ui,
        widget_id,
        &combo_response.response,
        WidgetMeta {
            role: WidgetRoleMeta::ComboBox {
                options: available_curves.iter().map(ToString::to_string).collect(),
            },
            label: Some("Curve".to_string()),
            value: Some(WidgetValue::Int(selected_index as i64)),
            ..Default::default()
        },
    );

    // Info button with better styling
    let info_button = ui.add(
        egui::Button::new("ℹ")
            .min_size(egui::vec2(20.0, 20.0))
            .fill(if *info_open {
                ui.visuals().widgets.hovered.bg_fill
            } else {
                egui::Color32::TRANSPARENT
            }),
    );
    track_widget(
        ui,
        format!("{widget_id}.info_toggle"),
        &info_button,
        WidgetMeta {
            role: WidgetRoleMeta::Button {
                selected: Some(*info_open),
            },
            label: Some("Curve info".to_string()),
            ..Default::default()
        },
    );
    if info_button.clicked() {
        *info_open = !*info_open;
    }

    if *info_open {
        draw_curve_info_pane(
            ui.ctx(),
            InfoPaneArgs {
                id_salt,
                widget_id,
                info_open,
                curve_name,
                dim,
                size,
                curve_was_selected,
                combo_response: &combo_response.response,
                info_button: &info_button,
            },
        );
    }
}

/// Arguments for the curve info pane helper.
struct InfoPaneArgs<'a> {
    /// Unique salt used for UI ids tied to this selector.
    id_salt: &'a str,
    /// Base widget id used for DevMCP instrumentation.
    widget_id: &'a str,
    /// Mutable flag controlling whether the pane is open.
    info_open: &'a mut bool,
    /// Currently selected curve name.
    curve_name: &'a str,
    /// Dimensionality of the curve (2 or 3).
    dim: u32,
    /// Grid size used when querying pattern info.
    size: u32,
    /// Whether a selection just occurred in the combo box.
    curve_was_selected: bool,
    /// Response for the combo box area (used for outside‑click detection).
    combo_response: &'a egui::Response,
    /// Response for the info button (used for positioning and outside‑click
    /// detection).
    info_button: &'a egui::Response,
}

/// Render the floating curve info pane and handle its interactions.
fn draw_curve_info_pane(ctx: &egui::Context, args: InfoPaneArgs<'_>) {
    let InfoPaneArgs {
        id_salt,
        widget_id,
        info_open,
        curve_name,
        dim,
        size,
        curve_was_selected,
        combo_response,
        info_button,
    } = args;
    let button_rect = info_button.rect;
    let anchor_pos = egui::pos2(
        button_rect.max.x + theme::popup::ANCHOR_OFFSET,
        button_rect.max.y + theme::popup::ANCHOR_OFFSET,
    );

    let area = egui::Area::new(egui::Id::new(format!("{}_info_pane", id_salt)))
        .movable(false)
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::LEFT_TOP)
        .constrain_to(ctx.content_rect())
        .fixed_pos(anchor_pos)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(egui::Margin::same(theme::popup::INNER_MARGIN))
                .shadow(Shadow {
                    offset: theme::shadow::OFFSET,
                    blur: theme::shadow::BLUR,
                    spread: theme::shadow::SPREAD,
                    color: egui::Color32::from_black_alpha(theme::POPUP_SHADOW_ALPHA),
                })
                .corner_radius(egui::CornerRadius::same(theme::popup::CORNER_RADIUS))
                .show(ui, |ui| {
                    ui.set_width(theme::popup::INFO_PANE_WIDTH);
                    render_info_popup_contents(ui, curve_name, dim, size, info_open);
                });
        });
    eguidev::track_response(
        format!("{widget_id}.info_pane"),
        &area.response,
        WidgetMeta {
            role: WidgetRoleMeta::Plain(WidgetRole::Window),
            label: Some("Curve info".to_string()),
            visible: true,
            ..Default::default()
        },
    );

    if !curve_was_selected {
        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
        let combo_dropdown_open = egui::Popup::is_id_open(ctx, egui::Id::new(id_salt));
        if ctx.input(|i| i.pointer.primary_clicked())
            && !combo_dropdown_open
            && let Some(pos) = pointer_pos
        {
            let inside_button = info_button.rect.contains(pos);
            let inside_pane = area.response.rect.contains(pos);
            let inside_combo = combo_response.rect.contains(pos);
            if !inside_button && !inside_pane && !inside_combo {
                *info_open = false;
            }
        }
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *info_open = false;
    }
}

/// Body content for the floating curve info popup.
fn render_info_popup_contents(
    ui: &mut egui::Ui,
    curve_name: &str,
    dim: u32,
    size: u32,
    info_open: &mut bool,
) {
    if let Ok(curve) = curve_from_name(curve_name, dim, size) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(curve.name()).heading().strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("×").size(theme::font_size::LABEL))
                            .fill(egui::Color32::TRANSPARENT)
                            .frame(false),
                    )
                    .clicked()
                {
                    *info_open = false;
                }
            });
        });
        ui.add_space(theme::spacing::SMALL);
        ui.add(egui::Separator::default().spacing(theme::spacing::MEDIUM));
        ui.add_space(theme::spacing::SMALL + 2.0);
        let processed_text = curve
            .info()
            .lines()
            .map(|line| line.trim())
            .collect::<Vec<_>>()
            .join(" ");
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(4, 2))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(processed_text)
                        .size(theme::font_size::INFO)
                        .color(ui.visuals().text_color().gamma_multiply(0.9)),
                );
            });
    } else {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Curve Info").heading().strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("×").size(theme::font_size::LABEL))
                            .fill(egui::Color32::TRANSPARENT)
                            .frame(false),
                    )
                    .clicked()
                {
                    *info_open = false;
                }
            });
        });
        ui.add_space(theme::spacing::SMALL);
        ui.add(egui::Separator::default().spacing(theme::spacing::MEDIUM));
        ui.add_space(theme::spacing::SMALL + 2.0);
        ui.label(
            egui::RichText::new("Unable to construct curve for info.")
                .italics()
                .color(ui.visuals().warn_fg_color),
        );
    }
}

/// Supported display sizes, bounded to keep the interactive canvases
/// responsive.
fn size_options(curve_name: &str, dimension: u32) -> &'static [u32] {
    let ternary = registry::find::<DefaultCoord, DefaultIndex>(curve_name)
        .is_some_and(|entry| entry.size_base == Some(3));
    match (ternary, dimension) {
        (true, 2) => &[3, 9, 27, 81],
        (true, _) => &[3, 9, 27],
        (false, 2) => &[4, 8, 16, 32, 64, 128],
        (false, _) => &[4, 8, 16, 32],
    }
}

/// Keep a curve switch on a supported size, rounding up within the display cap.
fn fit_size(size: &mut u32, options: &[u32]) {
    *size = options
        .iter()
        .copied()
        .find(|option| option >= size)
        .unwrap_or(options[options.len() - 1]);
}

/// Common size selector widget for 2D curves
pub fn size_selector_2d(
    ui: &mut egui::Ui,
    size: &mut u32,
    curve_name: &str,
    id_salt: &str,
    widget_id: &str,
) {
    let options = size_options(curve_name, 2);
    fit_size(size, options);

    if let Some(updated) = combo_override_index(ui, widget_id, options.len()) {
        *size = options[updated];
    }

    let response = egui::ComboBox::from_id_salt(id_salt)
        .selected_text(format!("{size}×{size}"))
        .show_ui(ui, |ui| {
            for &s in options {
                ui.selectable_value(size, s, format!("{s}×{s}"));
            }
        });

    let selected_index = options
        .iter()
        .position(|option| option == size)
        .unwrap_or(0);
    track_widget(
        ui,
        widget_id,
        &response.response,
        WidgetMeta {
            role: WidgetRoleMeta::ComboBox {
                options: options
                    .iter()
                    .map(|option| format!("{option}×{option}"))
                    .collect(),
            },
            label: Some("Size".to_string()),
            value: Some(WidgetValue::Int(selected_index as i64)),
            ..Default::default()
        },
    );
}

/// Common size selector widget for 3D curves
pub fn size_selector_3d(
    ui: &mut egui::Ui,
    size: &mut u32,
    curve_name: &str,
    id_salt: &str,
    widget_id: &str,
) {
    let options = size_options(curve_name, 3);
    fit_size(size, options);

    if let Some(updated) = combo_override_index(ui, widget_id, options.len()) {
        *size = options[updated];
    }

    let response = egui::ComboBox::from_id_salt(id_salt)
        .selected_text(format!("{size}×{size}×{size}"))
        .show_ui(ui, |ui| {
            for &s in options {
                // Smaller max size for 3D due to cubic growth
                ui.selectable_value(size, s, format!("{s}×{s}×{s}"));
            }
        });

    let selected_index = options
        .iter()
        .position(|option| option == size)
        .unwrap_or(0);
    track_widget(
        ui,
        widget_id,
        &response.response,
        WidgetMeta {
            role: WidgetRoleMeta::ComboBox {
                options: options
                    .iter()
                    .map(|option| format!("{option}×{option}×{option}"))
                    .collect(),
            },
            label: Some("Size".to_string()),
            value: Some(WidgetValue::Int(selected_index as i64)),
            ..Default::default()
        },
    );
}

/// Common pause/play button widget
pub fn pause_play_button(ui: &mut egui::Ui, paused: &mut bool, widget_id: &str) -> bool {
    let (fill, border, glyph) = if *paused {
        (theme::BUTTON_PLAY, theme::TEXT_LINK, "▶")
    } else {
        (theme::BUTTON_PAUSE, theme::TEXT_HEADING, "⏸")
    };

    let response = ui.add(
        egui::Button::new(
            egui::RichText::new(glyph)
                .color(theme::TEXT_PRIMARY)
                .size(theme::font_size::TITLE),
        )
        .min_size(egui::vec2(34.0, 28.0))
        .fill(fill)
        .stroke(Stroke::new(1.5, border)),
    );

    let clicked = response.clicked();

    if clicked {
        *paused = !*paused;
    }

    track_widget(
        ui,
        widget_id,
        &response,
        WidgetMeta {
            role: WidgetRoleMeta::Button {
                selected: Some(*paused),
            },
            label: Some("Pause / play".to_string()),
            ..Default::default()
        },
    );

    clicked
}

/// Render the settings panel content (called from within the dropdown frame).
fn settings_panel_content(
    ui: &mut egui::Ui,
    shared: &mut crate::SharedSettings,
    show_spin_speed: bool,
) {
    // Logarithmic opacity slider constant - maps opacity (0.01 to 1.0) to log
    // scale (0 to 100)
    const LOG_MIN: f32 = -4.605;

    ui.spacing_mut().item_spacing.y = theme::spacing::MEDIUM - 2.0;

    // Curve controls (no top-level heading per request)

    let mut log_value = if shared.curve_opacity <= 0.0 {
        0.0
    } else {
        ((shared.curve_opacity.ln() - LOG_MIN) / (0.0 - LOG_MIN)) * 100.0
    };
    let curve_opacity_overridden = apply_f32_override(ui, "settings.curve_opacity", &mut log_value);

    let response = slider_row(
        ui,
        "Opacity",
        egui::Slider::new(&mut log_value, 0.0..=100.0)
            .step_by(1.0)
            .suffix("%")
            .custom_formatter(|n, _| {
                if n <= 0.0 {
                    "0".to_string()
                } else {
                    let opacity = (LOG_MIN + (n as f32 / 100.0) * (0.0 - LOG_MIN)).exp();
                    format!("{:.0}", opacity * 100.0)
                }
            }),
    );
    track_widget(
        ui,
        "settings.curve_opacity",
        &response,
        WidgetMeta {
            role: WidgetRoleMeta::Slider {
                range: WidgetRange {
                    min: 0.0,
                    max: 100.0,
                },
            },
            label: Some("Opacity".to_string()),
            value: Some(WidgetValue::Float(f64::from(log_value))),
            ..Default::default()
        },
    );

    if response.changed() || curve_opacity_overridden {
        shared.curve_opacity = if log_value <= 0.0 {
            0.0
        } else {
            (LOG_MIN + (log_value / 100.0) * (0.0 - LOG_MIN)).exp()
        };
    }

    ui.add_space(theme::spacing::MEDIUM - 2.0);
    ui.add(egui::Separator::default().spacing(theme::spacing::SMALL));

    section_header(ui, "Long Jumps");
    _ = apply_bool_override(
        ui,
        "settings.curve_long_jumps",
        &mut shared.curve_long_jumps,
    );
    let curve_long_jumps = neon_checkbox(ui, &mut shared.curve_long_jumps, "Show on curve");
    track_widget(
        ui,
        "settings.curve_long_jumps",
        &curve_long_jumps,
        WidgetMeta {
            role: WidgetRoleMeta::Checkbox {
                indeterminate: Some(false),
            },
            label: Some("Show on curve".to_string()),
            value: Some(WidgetValue::Bool(shared.curve_long_jumps)),
            ..Default::default()
        },
    );
    _ = apply_bool_override(
        ui,
        "settings.snake_long_jumps",
        &mut shared.snake_long_jumps,
    );
    let snake_long_jumps = neon_checkbox(ui, &mut shared.snake_long_jumps, "Show on snake");
    track_widget(
        ui,
        "settings.snake_long_jumps",
        &snake_long_jumps,
        WidgetMeta {
            role: WidgetRoleMeta::Checkbox {
                indeterminate: Some(false),
            },
            label: Some("Show on snake".to_string()),
            value: Some(WidgetValue::Bool(shared.snake_long_jumps)),
            ..Default::default()
        },
    );

    ui.add_space(theme::spacing::MEDIUM - 2.0);
    ui.add(egui::Separator::default().spacing(theme::spacing::SMALL));

    section_header(ui, "Snake");

    _ = apply_bool_override(ui, "settings.snake_enabled", &mut shared.snake_enabled);
    let snake_enabled = neon_checkbox(ui, &mut shared.snake_enabled, "Enable snake overlay");
    track_widget(
        ui,
        "settings.snake_enabled",
        &snake_enabled,
        WidgetMeta {
            role: WidgetRoleMeta::Checkbox {
                indeterminate: Some(false),
            },
            label: Some("Enable snake overlay".to_string()),
            value: Some(WidgetValue::Bool(shared.snake_enabled)),
            ..Default::default()
        },
    );

    _ = apply_f32_override(ui, "settings.snake_length", &mut shared.snake_length);
    let snake_length_value = shared.snake_length;
    let snake_length = slider_row_with_value(
        ui,
        "Length",
        egui::Slider::new(&mut shared.snake_length, 0.0..=50.0).step_by(0.5),
        format!("{:>6.1}%", snake_length_value),
    );
    track_widget(
        ui,
        "settings.snake_length",
        &snake_length,
        WidgetMeta {
            role: WidgetRoleMeta::Slider {
                range: WidgetRange {
                    min: 0.0,
                    max: 50.0,
                },
            },
            label: Some("Length".to_string()),
            value: Some(WidgetValue::Float(f64::from(shared.snake_length))),
            ..Default::default()
        },
    );
    _ = apply_f32_override(ui, "settings.snake_speed", &mut shared.snake_speed);
    let snake_value = shared.snake_speed;
    let snake_speed = slider_row_with_value(
        ui,
        "Speed",
        egui::Slider::new(&mut shared.snake_speed, 1.0..=200.0).step_by(1.0),
        format!("{:>6.0} seg/s", snake_value.round()),
    );
    track_widget(
        ui,
        "settings.snake_speed",
        &snake_speed,
        WidgetMeta {
            role: WidgetRoleMeta::Slider {
                range: WidgetRange {
                    min: 1.0,
                    max: 200.0,
                },
            },
            label: Some("Speed".to_string()),
            value: Some(WidgetValue::Float(f64::from(shared.snake_speed))),
            ..Default::default()
        },
    );

    if show_spin_speed {
        ui.add_space(theme::spacing::MEDIUM - 2.0);
        ui.add(egui::Separator::default().spacing(theme::spacing::SMALL));
        section_header(ui, "3D rotation");
        _ = apply_f32_override(ui, "settings.spin_speed", &mut shared.spin_speed);
        let spin_value = shared.spin_speed;
        let spin_speed = slider_row_with_value(
            ui,
            "Speed",
            egui::Slider::new(&mut shared.spin_speed, 0.0..=100.0).step_by(1.0),
            format!("{:>5.0}%", spin_value.round()),
        );
        track_widget(
            ui,
            "settings.spin_speed",
            &spin_speed,
            WidgetMeta {
                role: WidgetRoleMeta::Slider {
                    range: WidgetRange {
                        min: 0.0,
                        max: 100.0,
                    },
                },
                label: Some("Speed".to_string()),
                value: Some(WidgetValue::Float(f64::from(shared.spin_speed))),
                ..Default::default()
            },
        );
    }
}

/// Settings dropdown widget that appears as an overlay.
///
/// When `show_spin_speed` is true (3D view), the rotation speed slider is
/// displayed.
pub fn settings_dropdown(
    ui: &mut egui::Ui,
    settings_open: &mut bool,
    settings_pos: &mut Option<egui::Pos2>,
    shared: &mut crate::SharedSettings,
    show_spin_speed: bool,
    button_id: &str,
) {
    let button_response = ui.button("⚙");
    track_widget(
        ui,
        button_id,
        &button_response,
        WidgetMeta {
            role: WidgetRoleMeta::Button {
                selected: Some(*settings_open),
            },
            label: Some("Settings".to_string()),
            ..Default::default()
        },
    );
    if button_response.clicked() {
        *settings_open = !*settings_open;
        if *settings_open {
            *settings_pos = None; // force re-anchor on open
        }
    }

    if !*settings_open {
        *settings_pos = None;
        return;
    }

    // Position the dropdown relative to the button
    let button_rect = button_response.rect;
    let anchor_pos = settings_pos.get_or_insert_with(|| {
        egui::pos2(
            button_rect.max.x + theme::popup::SETTINGS_OFFSET_X,
            button_rect.max.y + theme::popup::SETTINGS_OFFSET_Y,
        )
    });

    let area_response = egui::Area::new(egui::Id::new("settings_dropdown"))
        .movable(false)
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_TOP)
        .constrain_to(ui.ctx().content_rect())
        .fixed_pos(*anchor_pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme::SETTINGS_PANEL_BG)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .inner_margin(egui::Margin::same(theme::popup::SETTINGS_MARGIN))
                .corner_radius(egui::CornerRadius::same(theme::popup::CORNER_RADIUS))
                .shadow(Shadow {
                    offset: theme::shadow::OFFSET,
                    blur: theme::shadow::BLUR,
                    spread: theme::shadow::SPREAD,
                    color: egui::Color32::from_rgba_unmultiplied(
                        theme::accent_color::R,
                        theme::accent_color::G,
                        theme::accent_color::B,
                        theme::POPUP_SHADOW_ALPHA,
                    ),
                })
                .show(ui, |ui| {
                    ui.set_width(theme::popup::SETTINGS_WIDTH);
                    ui.set_min_width(theme::popup::SETTINGS_WIDTH);
                    ui.spacing_mut().slider_width = theme::popup::SETTINGS_WIDTH - 90.0;
                    eguidev::container(ui, "settings.panel", |ui| {
                        ui.vertical(|ui| settings_panel_content(ui, shared, show_spin_speed));
                    });
                });
        });

    // Close dropdown if user clicks outside
    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    if ui.input(|i| i.pointer.primary_clicked())
        && let Some(pos) = pointer_pos
    {
        let inside_dropdown = area_response.response.rect.contains(pos);
        let inside_button = button_response.rect.contains(pos);
        if !inside_dropdown && !inside_button {
            *settings_open = false;
            *settings_pos = None;
        }
    }

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        *settings_open = false;
        *settings_pos = None;
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn switching_radices_keeps_both_viewers_on_supported_grids() {
        for dimension in [2, 3] {
            let mut size = if dimension == 2 { 64 } else { 8 };
            for curve in [
                "loom",
                "hilbert",
                "meurthe",
                "harmonious-hilbert",
                "peano",
                "coil",
                "half-coil",
                "scan",
            ] {
                let options = size_options(curve, dimension);
                fit_size(&mut size, options);
                assert!(options.contains(&size));
                assert!(
                    registry::validate::<DefaultCoord, DefaultIndex>(curve, dimension, size)
                        .is_ok()
                );
                for &option in options {
                    assert!(
                        registry::validate::<DefaultCoord, DefaultIndex>(curve, dimension, option)
                            .is_ok()
                    );
                }
            }
        }
    }
}
