use egui::{
    self,
    epaint::{PathShape, Stroke},
};
use eguidev::{WidgetMeta, WidgetRole, WidgetRoleMeta};

use crate::{
    selection::SelectedCurve,
    snake::{
        SnakeEnd, draw_head_marker, half_segment_end, is_adjacent_2d, snake_endpoint, snake_length,
        snake_runs,
    },
    theme,
};

/// Render the selected curve in the 2D canvas.
pub fn show_2d_pane(
    ui: &mut egui::Ui,
    render_cache: &mut crate::RenderCache,
    selected_curve: &mut SelectedCurve,
    shared_settings: &crate::SharedSettings,
) {
    eguidev::container(ui, "pane.2d", |ui| {
        draw_2d_canvas(ui, render_cache, selected_curve, shared_settings);
    });
}

/// Render the 2D drawing canvas and overlays.
fn draw_2d_canvas(
    ui: &mut egui::Ui,
    render_cache: &mut crate::RenderCache,
    selected_curve: &mut SelectedCurve,
    shared_settings: &crate::SharedSettings,
) {
    let bg = theme::CANVAS_BACKGROUND;
    let available_rect = ui.available_rect_before_wrap();
    let drawing_size = (available_rect.width().min(available_rect.height())
        * theme::canvas_2d::SIZE_FRACTION)
        .max(theme::canvas_2d::MIN_SIZE);
    let drawing_rect =
        egui::Rect::from_center_size(available_rect.center(), egui::Vec2::splat(drawing_size));
    render_cache.last_canvas_rect = Some(drawing_rect);
    let painter = ui.painter_at(available_rect);
    painter.rect_filled(available_rect, 0.0, bg);

    let curve_size = selected_curve.size;
    let snake_offset = selected_curve.snake_offset;
    if let Some(curve_points) = selected_curve.ensure_cached_points() {
        let painter = ui.painter_at(drawing_rect);
        painter.rect_filled(drawing_rect, 5.0, bg);

        let margin = theme::canvas_2d::MARGIN;
        let inner_size = drawing_size - margin * 2.0;
        let scale = inner_size / (curve_size - 1) as f32;

        build_screen_points(
            curve_points,
            drawing_rect,
            scale,
            margin,
            &mut render_cache.cache_2d_screen,
        );
        let screen_points = &render_cache.cache_2d_screen;

        let line_color = theme::curve_color_with_brightness(1.0, shared_settings.curve_opacity);
        let line_width = theme::canvas_2d::LINE_WIDTH;

        if shared_settings.curve_opacity > 0.0 && screen_points.len() > 1 {
            draw_main_curve_segments(
                &painter,
                curve_points,
                screen_points,
                line_width,
                line_color,
                shared_settings.curve_long_jumps,
                &mut render_cache.cache_2d_run,
            );
        }

        if shared_settings.snake_enabled && curve_points.len() > 1 {
            let n = curve_points.len();
            let curve_len = n as f32;
            let snake_len = snake_length(shared_settings.snake_length, n);

            let linked = |i: usize| {
                shared_settings.snake_long_jumps
                    || is_adjacent_2d(&curve_points[i], &curve_points[(i + 1) % n])
            };
            // Each endpoint interpolates along its segment, or sits on the
            // far end of a hidden long jump.
            let endpoint = |pos: f32| {
                let (segment, frac) = snake_endpoint(pos, n, linked);
                let next = (segment + 1) % n;
                SnakeEnd {
                    segment,
                    frac,
                    at: screen_points[segment]
                        + (screen_points[next] - screen_points[segment]) * frac,
                }
            };
            let tail = endpoint(snake_offset % curve_len);
            let head = endpoint((snake_offset + snake_len as f32) % curve_len);

            let snake_color = theme::snake_color_with_brightness(1.0);
            let snake_width = line_width * theme::canvas_2d::SNAKE_WIDTH_MULTIPLIER;
            let snake_stroke = Stroke::new(snake_width, snake_color);

            for run in snake_runs(n, tail, head, |i| screen_points[i], linked) {
                painter.add(PathShape::line(run, snake_stroke));
            }

            // Draw glowing head marker at the front of the snake, at full
            // brightness because 2D has no depth.
            draw_head_marker(&painter, head.at, 1.0);
        }
    }

    let response = ui.allocate_rect(drawing_rect, egui::Sense::hover());
    eguidev::track_response(
        "pane.2d.canvas",
        &response,
        WidgetMeta {
            role: WidgetRoleMeta::Plain(WidgetRole::Unknown),
            label: Some("2D canvas".to_string()),
            visible: true,
            ..Default::default()
        },
    );
}

/// Convert integer curve points to screen positions within the drawing rect.
pub(crate) fn build_screen_points(
    curve_points: &[[u32; 2]],
    drawing_rect: egui::Rect,
    scale: f32,
    margin: f32,
    out: &mut Vec<egui::Pos2>,
) {
    out.clear();
    out.reserve(curve_points.len());
    for p in curve_points {
        out.push(egui::Pos2 {
            x: drawing_rect.min.x + margin + p[0] as f32 * scale,
            y: drawing_rect.min.y + margin + p[1] as f32 * scale,
        });
    }
}

/// Draw the main curve segments and half‑segments for isolated nodes.
pub(crate) fn draw_main_curve_segments(
    painter: &egui::Painter,
    curve_points: &[[u32; 2]],
    screen_points: &[egui::Pos2],
    line_width: f32,
    line_color: egui::Color32,
    show_long_jumps: bool,
    run: &mut Vec<egui::Pos2>,
) {
    let stroke = Stroke::new(line_width, line_color);
    if show_long_jumps {
        painter.add(PathShape::line(screen_points.to_vec(), stroke));
        return;
    }

    run.clear();
    for i in 0..curve_points.len() - 1 {
        if is_adjacent_2d(&curve_points[i], &curve_points[i + 1]) {
            if run.is_empty() {
                run.push(screen_points[i]);
            }
            run.push(screen_points[i + 1]);
        } else if !run.is_empty() {
            // A run starts with both ends of a segment, so a non-empty run
            // is a line.
            painter.add(PathShape::line(run.clone(), stroke));
            run.clear();
        }
    }
    if !run.is_empty() {
        painter.add(PathShape::line(run.clone(), stroke));
    }

    for i in 0..curve_points.len() {
        let has_adjacent_prev = i > 0 && is_adjacent_2d(&curve_points[i - 1], &curve_points[i]);
        let has_adjacent_next =
            i < curve_points.len() - 1 && is_adjacent_2d(&curve_points[i], &curve_points[i + 1]);
        if !has_adjacent_prev && !has_adjacent_next {
            let Some(segment_end) = half_segment_end(screen_points, i) else {
                continue;
            };
            painter.line_segment([screen_points[i], segment_end], stroke);
        }
    }
}
