//! A gallery of planar, rotating spatial, and progressive AllRGB previews.

use std::{f64::consts::TAU, time::Duration};

use egui::{Align2, FontId, Rect, Response, Sense, Stroke, StrokeKind, Vec2, pos2};
use eguidev::{DevScrollAreaExt, DevUiExt, WidgetMeta, WidgetRole, WidgetRoleMeta};
use serde_json::json;
use spacecurve::{DefaultCoord, DefaultIndex, registry};

use crate::{Pane, RenderCache, Selected3DCurve, SelectedCurve, allrgb, theme, threed, twod};

/// Limit line lengths and preview sizes on wide displays.
const MAX_GALLERY_WIDTH: f32 = 1360.0;
/// Keep the grid readable before wrapping to another row.
const MIN_CARD_WIDTH: f32 = 220.0;
/// Rotate once in roughly eighteen seconds, independently of curve settings.
const ROTATION_SPEED: f64 = 0.35;

/// Presentation shared by all cards in the atlas.
#[derive(Clone, Copy, Default, PartialEq)]
enum Mode {
    /// Static planar path previews.
    #[default]
    TwoD,
    /// Slowly rotating spatial path previews.
    ThreeD,
    /// Display-sized samples of each curve's AllRGB image.
    AllRgb,
}

impl Mode {
    /// Open the view corresponding to the current preview.
    fn pane(self) -> Pane {
        match self {
            Self::TwoD => Pane::TwoD,
            Self::ThreeD => Pane::ThreeD,
            Self::AllRgb => Pane::AllRgb,
        }
    }
}

/// Cached geometry and image work for one curve, retained across mode changes.
struct Card {
    /// Planar preview and the curve selected when opening the card.
    planar: SelectedCurve,
    /// Spatial preview, absent for curves that only support two dimensions.
    spatial: Option<Selected3DCurve>,
    /// Number of segments selected for the latest visible snake overlay.
    snake_segments: usize,
    /// Incremental AllRGB renderer, owned by the UI thread.
    allrgb: allrgb::AllRgbView,
    /// Last observable image state, including work paused off screen.
    allrgb_status: Option<allrgb::RenderStatus>,
}

impl Card {
    /// Choose small valid grids while leaving geometry and image work lazy.
    fn new(name: &str) -> Self {
        let planar = planar_preview(name);
        let spatial = registry::next_valid_size::<DefaultCoord, DefaultIndex>(name, 3, 6)
            .ok()
            .map(|size| {
                let mut curve = Selected3DCurve::with_name(name);
                curve.size = size;
                curve
            });
        Self {
            planar,
            spatial,
            snake_segments: 0,
            allrgb: allrgb::AllRgbView::default(),
            allrgb_status: None,
        }
    }

    /// Planar curves remain accessible from modes that need a spatial curve.
    fn destination(&self, mode: Mode) -> Pane {
        if mode != Mode::TwoD && self.spatial.is_none() {
            Pane::TwoD
        } else {
            mode.pane()
        }
    }
}

/// Selection for the planar Atlas preview of `name`: the smallest grid the
/// curve supports with a side of at least 16.
pub fn planar_preview(name: &str) -> SelectedCurve {
    let mut planar = SelectedCurve::with_name(name);
    planar.size = registry::next_valid_size::<DefaultCoord, DefaultIndex>(name, 2, 16)
        .expect("registered curves support a 2D preview");
    planar
}

/// Retain atlas mode and previews outside the fixture lock's Send-only state.
#[derive(Default)]
pub struct AtlasView {
    /// Mode restored when returning from an individual curve.
    mode: Mode,
    /// Alphabetically ordered cards with lazily created previews.
    cards: Vec<Card>,
    /// Last rotation shown, exposed to deterministic smoke checks.
    angle: f32,
}

impl AtlasView {
    /// Draw visible previews and return the selected curve and viewing mode.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        cache: &mut RenderCache,
        available_curves: &[&str],
    ) -> Option<(SelectedCurve, Pane)> {
        // Fixtures clear observable state; also discard the UI-owned caches.
        if cache.atlas_status.is_none() {
            *self = Self::default();
        }
        if self.cards.is_empty() {
            self.cards = available_curves
                .iter()
                .map(|name| Card::new(name))
                .collect();
            self.cards.sort_by_cached_key(|card| {
                registry::find::<DefaultCoord, DefaultIndex>(&card.planar.name)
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
                                    |ui| selected = self.show_gallery(ui, cache, width),
                                );
                            });
                        });
                });
        });
        cache.atlas_status = Some(json!({
            "mode": crate::pane_name(self.mode.pane()),
            "rotation_angle": self.angle,
            "previews": self.cards.iter().map(|card| json!({
                "curve": card.planar.name,
                "supports_3d": card.spatial.is_some(),
                "snake_offset": card.spatial.as_ref().map(|curve| curve.snake_offset),
                "snake_segments": card.snake_segments,
                "allrgb": card.allrgb_status.as_ref().map(allrgb::RenderStatus::diagnostic),
            })).collect::<Vec<_>>(),
        }));
        selected
    }

    /// Lay out the mode controls and responsive grid within the centered
    /// gallery.
    fn show_gallery(
        &mut self,
        ui: &mut egui::Ui,
        cache: &mut RenderCache,
        width: f32,
    ) -> Option<(SelectedCurve, Pane)> {
        ui.set_width(width);
        ui.add_space(theme::spacing::LARGE);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Curve atlas")
                    .size(theme::font_size::HEADING_LARGE)
                    .strong()
                    .color(theme::TEXT_HEADING),
            );
            ui.add_space(theme::spacing::LARGE);
            for (mode, label) in [
                (Mode::TwoD, "2D"),
                (Mode::ThreeD, "3D"),
                (Mode::AllRgb, "AllRGB"),
            ] {
                ui.dev_selectable_value(
                    format!("pane.atlas.mode.{}", crate::pane_name(mode.pane())),
                    &mut self.mode,
                    mode,
                    egui::RichText::new(label).size(15.0),
                );
            }
        });
        ui.add_space(theme::spacing::LARGE * 2.0);
        if self.mode == Mode::ThreeD {
            self.angle = ui.input(|i| (i.time * ROTATION_SPEED).rem_euclid(TAU)) as f32;
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }

        let gap = theme::spacing::LARGE;
        let columns = (((width + gap) / (MIN_CARD_WIDTH + gap)) as usize).clamp(1, 4);
        let card_width = (width - gap * (columns - 1) as f32) / columns as f32;
        // Divide one frame's sampling budget across the catalog. Hidden cards
        // consume none of their share, keeping scrolling and mode changes
        // responsive.
        let budget = allrgb::FRAME_BUDGET / self.cards.len().max(1) as u32;
        let mut selected = None;
        egui::Grid::new("atlas_grid")
            .num_columns(columns)
            .spacing(Vec2::splat(gap))
            .show(ui, |ui| {
                for (index, card) in self.cards.iter_mut().enumerate() {
                    let response = ui
                        .push_id(card.planar.name.clone(), |ui| {
                            show_card(ui, card, card_width, self.mode, self.angle, budget, cache)
                        })
                        .inner;
                    if response.clicked() {
                        selected = Some((card.planar.clone(), card.destination(self.mode)));
                    }
                    if (index + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
        selected
    }
}

/// Paint a complete card as one focusable, clickable control.
fn show_card(
    ui: &mut egui::Ui,
    card: &mut Card,
    width: f32,
    mode: Mode,
    angle: f32,
    budget: Duration,
    cache: &mut RenderCache,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, width + 76.0), Sense::click());
    let label = registry::find::<DefaultCoord, DefaultIndex>(&card.planar.name)
        .expect("registered preview curve")
        .display;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    eguidev::track_response(
        format!("pane.atlas.curve.{}", card.planar.name),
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
    let _card_scope =
        eguidev::begin_container(ui, format!("pane.atlas.curve.{}", card.planar.name));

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

    let drawing_rect = Rect::from_min_size(
        rect.min + Vec2::new(28.0, 58.0),
        Vec2::splat((width - 56.0).max(1.0)),
    );
    let visible = ui.is_rect_visible(drawing_rect);
    eguidev::publish_rect_meta(
        ui,
        format!("pane.atlas.preview.{}", card.planar.name),
        drawing_rect,
        WidgetMeta {
            role: WidgetRoleMeta::Plain(WidgetRole::Unknown),
            label: Some(format!("{label} preview")),
            visible,
            ..Default::default()
        },
    );
    let mut status_text = String::new();
    let detail = match mode {
        Mode::ThreeD | Mode::AllRgb if card.spatial.is_none() => {
            painter.text(
                drawing_rect.center(),
                Align2::CENTER_CENTER,
                "2D only",
                FontId::proportional(theme::font_size::INFO),
                theme::TEXT_DIM,
            );
            String::new()
        }
        Mode::TwoD => {
            let size = card.planar.size;
            if visible && let Some(points) = card.planar.ensure_cached_points() {
                twod::build_screen_points(
                    points,
                    drawing_rect,
                    drawing_rect.width() / (size - 1) as f32,
                    0.0,
                    &mut cache.cache_2d_screen,
                );
                twod::draw_main_curve_segments(
                    &painter,
                    points,
                    &cache.cache_2d_screen,
                    1.5,
                    theme::curve_color_with_brightness(1.0, 0.8),
                    false,
                    &mut cache.cache_2d_run,
                );
                if let Some(&start) = cache.cache_2d_screen.first() {
                    painter.circle_filled(start, threed::PREVIEW_START_RADIUS, theme::TEXT_HEADING);
                }
            }
            format!("{size} × {size}")
        }
        Mode::ThreeD => {
            let curve = card
                .spatial
                .as_mut()
                .expect("spatial preview checked above");
            let size = curve.size;
            if visible && let Some(points) = curve.ensure_cached_points() {
                // Use 49% of the standard snake speed without reading the
                // individual curve's pause state or settings.
                // Hidden cards do no work.
                let speed = f64::from(crate::SharedSettings::default().snake_speed) * 0.49;
                let snake_offset =
                    ui.input(|i| (i.time * speed).rem_euclid(points.len() as f64)) as f32;
                threed::draw_preview(
                    &painter,
                    drawing_rect,
                    cache,
                    points,
                    size,
                    angle,
                    snake_offset,
                );
                curve.snake_offset = snake_offset;
                card.snake_segments = cache.snake_segments_3d.len();
            }
            format!("{size} × {size} × {size}")
        }
        Mode::AllRgb => {
            if visible {
                card.allrgb_status =
                    Some(
                        card.allrgb
                            .draw_preview(ui, &card.planar.name, drawing_rect, budget),
                    );
            }
            if let Some(status) = &card.allrgb_status {
                status_text = if status.error.is_some() {
                    "Unavailable".to_owned()
                } else if status.resizing {
                    "Resizing…".to_owned()
                } else if status.completed < status.side * status.side {
                    format!(
                        "Refining {:.0}%",
                        status.completed as f32 * 100.0 / (status.side * status.side) as f32
                    )
                } else {
                    String::new()
                };
                format!("{} × {}", status.side, status.side)
            } else {
                String::new()
            }
        }
    };
    painter.text(
        pos2(rect.left() + 20.0, rect.bottom() - 24.0),
        Align2::LEFT_CENTER,
        detail,
        FontId::proportional(theme::font_size::VERSION),
        theme::TEXT_SECONDARY,
    );
    painter.text(
        pos2(rect.right() - 20.0, rect.bottom() - 24.0),
        Align2::RIGHT_CENTER,
        status_text,
        FontId::proportional(theme::font_size::VERSION),
        if highlighted {
            theme::TEXT_LINK
        } else {
            theme::TEXT_DIM
        },
    );
    response
}
