//! Static previews that open the corresponding interactive 2D view.

use egui::{Align2, FontId, Rect, Response, Sense, Stroke, StrokeKind, Vec2, pos2};
use eguidev::{DevScrollAreaExt, WidgetMeta, WidgetRoleMeta};
use spacecurve::{DefaultCoord, DefaultIndex, registry};

use crate::{RenderCache, SelectedCurve, theme, twod};

/// Limit line lengths and preview sizes on wide displays.
const MAX_GALLERY_WIDTH: f32 = 1360.0;
/// Keep the grid readable before wrapping to another row.
const MIN_CARD_WIDTH: f32 = 220.0;

/// Show cached previews and return the selected curve when a card is activated.
pub fn show_atlas(
    ui: &mut egui::Ui,
    cache: &mut RenderCache,
    available_curves: &[&str],
) -> Option<SelectedCurve> {
    if cache.atlas_curves.is_empty() {
        cache.atlas_curves = available_curves
            .iter()
            .map(|&name| {
                let mut preview = SelectedCurve::with_name(name);
                preview.size = registry::next_valid_size::<DefaultCoord, DefaultIndex>(name, 2, 16)
                    .expect("registered curves support a 2D preview");
                preview
            })
            .collect();
        cache.atlas_curves.sort_by_cached_key(|curve| {
            registry::find::<DefaultCoord, DefaultIndex>(&curve.name)
                .expect("registered preview curve")
                .display
                .chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect::<String>()
        });
    }
    cache.last_canvas_rect = None;
    let mut selected = None;
    eguidev::container(ui, "pane.atlas", |ui| {
        egui::Frame::new()
            .inner_margin(egui::Margin::same(theme::spacing::LARGE as i8))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("atlas_scroll")
                    .auto_shrink([false, false])
                    .dev_show(ui, "pane.atlas.scroll", |ui| {
                        let width = ui.available_width().min(MAX_GALLERY_WIDTH);
                        let inset = ((ui.available_width() - width) / 2.0).max(0.0);
                        ui.horizontal(|ui| {
                            ui.add_space(inset);
                            ui.allocate_ui_with_layout(
                                Vec2::new(width, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    selected = show_gallery(ui, cache, width);
                                },
                            );
                        });
                    });
            });
    });
    selected
}

/// Lay out the heading and responsive grid within the centered gallery.
fn show_gallery(ui: &mut egui::Ui, cache: &mut RenderCache, width: f32) -> Option<SelectedCurve> {
    let mut selected = None;
    ui.set_width(width);
    ui.add_space(theme::spacing::LARGE);
    ui.label(
        egui::RichText::new("Curve atlas")
            .size(theme::font_size::HEADING_LARGE)
            .strong()
            .color(theme::TEXT_HEADING),
    );
    ui.add_space(theme::spacing::LARGE * 2.0);

    let gap = theme::spacing::LARGE;
    let columns = (((width + gap) / (MIN_CARD_WIDTH + gap)) as usize).clamp(1, 4);
    let card_width = (width - gap * (columns - 1) as f32) / columns as f32;
    egui::Grid::new("atlas_grid")
        .num_columns(columns)
        .spacing(Vec2::splat(gap))
        .show(ui, |ui| {
            for (index, curve) in cache.atlas_curves.iter_mut().enumerate() {
                let response = ui
                    .push_id(curve.name.clone(), |ui| {
                        show_card(
                            ui,
                            curve,
                            card_width,
                            &mut cache.cache_2d_screen,
                            &mut cache.cache_2d_run,
                        )
                    })
                    .inner;
                if response.clicked() {
                    selected = Some(curve.clone());
                }
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
    selected
}

/// Paint a complete card as one focusable, clickable control.
fn show_card(
    ui: &mut egui::Ui,
    curve: &mut SelectedCurve,
    width: f32,
    screen_points: &mut Vec<egui::Pos2>,
    run: &mut Vec<egui::Pos2>,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, width + 76.0), Sense::click());
    let label = registry::find::<DefaultCoord, DefaultIndex>(&curve.name)
        .map_or(curve.name.as_str(), |entry| entry.display);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    eguidev::track_response(
        format!("pane.atlas.curve.{}", curve.name),
        &response,
        WidgetMeta {
            role: WidgetRoleMeta::Button { selected: None },
            label: Some(label.to_string()),
            visible: ui.is_visible() && ui.is_rect_visible(rect),
            ..Default::default()
        },
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let painter = ui.painter_at(rect);
    let highlighted = response.hovered() || response.has_focus();
    painter.rect_filled(rect, 2.0, theme::CANVAS_BACKGROUND);
    painter.rect_stroke(
        rect,
        2.0,
        Stroke::new(
            1.0,
            if highlighted {
                theme::TEXT_LINK
            } else {
                theme::BORDER
            },
        ),
        StrokeKind::Inside,
    );
    let mut title_font = FontId::new(
        theme::font_size::TITLE,
        egui::FontFamily::Name("Orbitron-Bold".into()),
    );
    let title_width = painter
        .layout_no_wrap(label.to_string(), title_font.clone(), theme::TEXT_PRIMARY)
        .size()
        .x;
    title_font.size *= ((width - 40.0) / title_width).min(1.0);
    painter.text(
        rect.min + Vec2::new(20.0, 25.0),
        Align2::LEFT_CENTER,
        label,
        title_font,
        theme::TEXT_PRIMARY,
    );
    painter.text(
        pos2(rect.left() + 20.0, rect.bottom() - 24.0),
        Align2::LEFT_CENTER,
        format!("{} × {}", curve.size, curve.size),
        FontId::proportional(theme::font_size::VERSION),
        theme::TEXT_SECONDARY,
    );
    painter.text(
        pos2(rect.right() - 20.0, rect.bottom() - 24.0),
        Align2::RIGHT_CENTER,
        "Open curve",
        FontId::proportional(theme::font_size::VERSION),
        if highlighted {
            theme::TEXT_LINK
        } else {
            theme::TEXT_DIM
        },
    );

    let drawing_rect = Rect::from_min_size(
        rect.min + Vec2::new(28.0, 58.0),
        Vec2::splat((width - 56.0).max(1.0)),
    );
    let size = curve.size;
    if let Some(points) = curve.ensure_cached_points() {
        twod::build_screen_points(
            points,
            drawing_rect,
            drawing_rect.width() / (size - 1) as f32,
            0.0,
            screen_points,
        );
        twod::draw_main_curve_segments(
            &painter,
            points,
            screen_points,
            1.5,
            theme::curve_color_with_brightness(1.0, 0.8),
            false,
            run,
        );
        if let Some(&start) = screen_points.first() {
            painter.circle_filled(start, 3.0, theme::TEXT_HEADING);
        }
    } else {
        painter.text(
            drawing_rect.center(),
            Align2::CENTER_CENTER,
            "Preview unavailable",
            FontId::proportional(theme::font_size::INFO),
            theme::TEXT_DIM,
        );
    }
    response
}
