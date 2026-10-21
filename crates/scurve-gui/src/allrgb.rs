//! Display-sized, progressively refined samples of the full AllRGB image.

use std::{ops::Range, time::Duration};

use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use eguidev::{DevUiExt, WidgetMeta, WidgetRole, WidgetRoleMeta};
use serde_json::{Value, json};
use spacecurve::{
    DefaultCoord, DefaultIndex,
    allrgb::{ALL_RGB_SIDE, AllRgbSampler},
    error, registry,
};
use web_time::Instant;

use crate::theme;

/// Work per frame is bounded independently of the requested image size.
const FRAME_BUDGET: Duration = Duration::from_millis(6);
/// Limit texture copies while continuing to process input every frame.
const UPLOAD_INTERVAL: f64 = 0.1;
/// Avoid starting a new render for every intermediate window size.
const RESIZE_DELAY: f64 = 0.15;

/// A snapshot kept with fixture state; the sampler stays on the UI thread.
#[derive(Clone)]
pub struct RenderStatus {
    /// Curve used for planar pixel ordering.
    curve: String,
    /// Curve used to traverse RGB space.
    colormap: String,
    /// Current raster side, limited to the image's width in logical pixels.
    side: usize,
    /// Number of final pixel samples already calculated.
    completed: usize,
    /// Whether a new display size is waiting to settle.
    resizing: bool,
    /// Construction failure, if the requested curves are unsupported.
    error: Option<String>,
}

impl RenderStatus {
    /// Expose readiness and work counts to native smoke tests.
    pub(crate) fn diagnostic(&self) -> Value {
        json!({
            "curve": self.curve,
            "colormap": self.colormap,
            "source_side": ALL_RGB_SIDE,
            "side": self.side,
            "samples_done": self.completed,
            "samples_total": self.side * self.side,
            "complete": self.completed == self.side * self.side && !self.resizing && self.error.is_none(),
            "resizing": self.resizing,
            "error": self.error,
        })
    }
}

/// Visit a coarse lattice, then its missing points at successively finer
/// scales. Every output pixel is sampled exactly once, including
/// non-power-of-two sides.
struct Samples {
    /// Raster side length in pixels.
    side: usize,
    /// Current lattice spacing; zero when exhausted.
    stride: usize,
    /// Coarsest spacing, whose points have no earlier samples to skip.
    first_stride: usize,
    /// Next lattice column.
    x: usize,
    /// Next lattice row.
    y: usize,
}

impl Samples {
    /// Start with at most sixteen samples per axis for a quick first preview.
    fn new(side: usize) -> Self {
        let stride = (side.next_power_of_two() / 16).max(1);
        Self {
            side,
            stride,
            first_stride: stride,
            x: 0,
            y: 0,
        }
    }
}

impl Iterator for Samples {
    type Item = (usize, usize, usize);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.stride == 0 {
                return None;
            }
            if self.y >= self.side {
                self.stride /= 2;
                self.x = 0;
                self.y = 0;
                continue;
            }
            let (x, y, stride) = (self.x, self.y, self.stride);
            self.x += stride;
            if self.x >= self.side {
                self.x = 0;
                self.y += stride;
            }
            if stride == self.first_stride
                || !x.is_multiple_of(stride * 2)
                || !y.is_multiple_of(stride * 2)
            {
                return Some((x, y, stride));
            }
        }
    }
}

/// Use the centre of each display pixel's footprint in the full source image.
fn source_coordinate(pixel: usize, side: usize) -> u32 {
    ((2 * pixel + 1) * ALL_RGB_SIDE as usize / (2 * side)) as u32
}

/// Sample once per logical pixel, with source and GPU texture limits.
/// Display density must not add further refinement passes.
fn display_side(logical_side: f32, texture_limit: usize) -> usize {
    (logical_side.floor() as usize).clamp(1, (ALL_RGB_SIDE as usize).min(texture_limit).max(1))
}

/// Use the selected 3D curve, or Hilbert for curves restricted to the plane.
fn colormap_for(curve: &str) -> &str {
    if registry::validate::<DefaultCoord, DefaultIndex>(curve, 3, 1).is_ok() {
        curve
    } else {
        "hilbert"
    }
}

/// Incremental pixel work and its mutable image buffer.
struct RenderJob {
    /// Exact, random-access source mapping.
    sampler: AllRgbSampler,
    /// Current preview, with coarse blocks where detail is still missing.
    image: ColorImage,
    /// Remaining sample positions in refinement order.
    samples: Samples,
    /// Number of positions already visited.
    completed: usize,
    /// Rows changed since the last texture upload.
    dirty_rows: Option<Range<usize>>,
}

impl RenderJob {
    /// Allocate only the requested preview and bounded sampler caches.
    fn new(curve: &str, colormap: &str, side: usize) -> error::Result<Self> {
        Ok(Self {
            sampler: AllRgbSampler::new(curve, colormap)?,
            image: ColorImage::filled([side, side], theme::CANVAS_BACKGROUND),
            samples: Samples::new(side),
            completed: 0,
            dirty_rows: None,
        })
    }

    /// Whether every preview pixel contains its final colour.
    fn complete(&self) -> bool {
        self.completed == self.image.pixels.len()
    }

    /// Process at most `limit` pixels, yielding when the frame budget expires.
    fn advance(&mut self, limit: usize) {
        let started = Instant::now();
        let side = self.image.size[0];
        for i in 0..limit {
            let Some((x, y, stride)) = self.samples.next() else {
                break;
            };
            let [red, green, blue] = self
                .sampler
                .color_at(source_coordinate(x, side), source_coordinate(y, side));
            let color = Color32::from_rgb(red, green, blue);
            // A coarse sample temporarily covers the finer pixels that have not
            // been visited yet. Its own final pixel will never be recomputed.
            let end_row = (y + stride).min(side);
            for row in y..end_row {
                self.image.pixels[row * side + x..row * side + (x + stride).min(side)].fill(color);
            }
            if let Some(rows) = &mut self.dirty_rows {
                rows.start = rows.start.min(y);
                rows.end = rows.end.max(end_row);
            } else {
                self.dirty_rows = Some(y..end_row);
            }
            self.completed += 1;
            if i.is_multiple_of(16) && started.elapsed() >= FRAME_BUDGET {
                break;
            }
        }
    }
}

/// Retain one curve's render across tab changes, without background work.
#[derive(Default)]
pub struct AllRgbView {
    /// Curve whose render is cached.
    curve: String,
    /// RGB ordering, including the explicit fallback for planar curves.
    colormap: String,
    /// Work retained when another tab is active.
    job: Option<RenderJob>,
    /// Last uploaded preview, retained while a resize settles.
    texture: Option<TextureHandle>,
    /// Failure to construct the current source mapping.
    error: Option<String>,
    /// Latest requested side and the time it was first observed.
    pending_size: Option<(usize, f64)>,
    /// Last texture upload time, measured with egui's input clock.
    last_upload: f64,
    /// Work represented by the current texture.
    uploaded_samples: usize,
}

impl AllRgbView {
    /// Replace the previous render after a curve or settled size change.
    fn start(&mut self, curve: &str, side: usize) {
        let colormap = colormap_for(curve);
        let job = RenderJob::new(curve, colormap, side);
        *self = Self {
            curve: curve.to_owned(),
            colormap: colormap.to_owned(),
            ..Self::default()
        };
        match job {
            Ok(job) => self.job = Some(job),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Resize only once the displayed image size has settled.
    fn prepare(&mut self, curve: &str, side: usize, now: f64) {
        if self.curve != curve {
            self.start(curve, side);
        } else if self
            .job
            .as_ref()
            .is_some_and(|job| job.image.size[0] != side)
        {
            match self.pending_size {
                Some((pending, since)) if pending == side => {
                    if now - since >= RESIZE_DELAY {
                        self.start(curve, side);
                    }
                }
                _ => self.pending_size = Some((side, now)),
            }
        } else {
            self.pending_size = None;
        }
    }

    /// Advance a bounded batch and paint the preview with its progress footer.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        curve: &str,
        status: &mut Option<RenderStatus>,
    ) -> egui::Rect {
        // Fixtures reset the observable state as well as any in-flight render.
        if status.is_none() {
            *self = Self::default();
        }
        let available = ui.available_rect_before_wrap();
        let footer_height = 48.0;
        let canvas = egui::Rect::from_min_max(
            available.min,
            egui::pos2(
                available.max.x,
                (available.max.y - footer_height).max(available.min.y),
            ),
        );
        let logical_side = (canvas.width().min(canvas.height()) - 24.0).max(1.0);
        let image_rect =
            egui::Rect::from_center_size(canvas.center(), egui::Vec2::splat(logical_side));
        let (now, texture_limit) = ui.input(|i| (i.time, i.max_texture_side));
        let side = display_side(logical_side, texture_limit);
        self.prepare(curve, side, now);

        if let Some(job) = &mut self.job {
            if self.pending_size.is_none() && !job.complete() {
                job.advance(16_384);
            }
            if job.completed != self.uploaded_samples
                && (self.texture.is_none()
                    || job.complete()
                    || now - self.last_upload >= UPLOAD_INTERVAL)
            {
                if let Some(texture) = &mut self.texture {
                    let rows = job
                        .dirty_rows
                        .as_ref()
                        .expect("new samples change image rows");
                    let width = job.image.size[0];
                    let update = ColorImage::new(
                        [width, rows.len()],
                        job.image.pixels[rows.start * width..rows.end * width].to_vec(),
                    );
                    texture.set_partial([0, rows.start], update, TextureOptions::NEAREST);
                } else {
                    self.texture = Some(ui.ctx().load_texture(
                        "allrgb",
                        job.image.clone(),
                        TextureOptions::NEAREST,
                    ));
                }
                self.last_upload = now;
                self.uploaded_samples = job.completed;
                job.dirty_rows = None;
            }
            if !job.complete() || self.pending_size.is_some() {
                ui.ctx().request_repaint();
            }
        }

        ui.painter()
            .rect_filled(available, 0.0, theme::CANVAS_BACKGROUND);
        if let Some(texture) = &self.texture {
            ui.painter().image(
                texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        let response = ui.allocate_rect(canvas, egui::Sense::hover());
        eguidev::track_response(
            "pane.allrgb.canvas",
            &response,
            WidgetMeta {
                role: WidgetRoleMeta::Plain(WidgetRole::Unknown),
                label: Some("AllRGB image".to_owned()),
                visible: true,
                ..Default::default()
            },
        );
        response.on_hover_text("A preview sampled from the 4096 × 4096 image containing every 24-bit RGB colour once. Detail follows the available screen resolution.");

        let rendered_side = self.job.as_ref().map_or(side, |job| job.image.size[0]);
        let completed = self.job.as_ref().map_or(0, |job| job.completed);
        let fraction = completed as f32 / (rendered_side * rendered_side) as f32;
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let text = if let Some(error) = &self.error {
                format!("Unable to render: {error}")
            } else if self.pending_size.is_some() {
                "Resizing preview…".to_owned()
            } else if fraction < 1.0 {
                format!(
                    "{rendered_side} × {rendered_side} preview · Refining {:.0}%",
                    fraction * 100.0
                )
            } else if rendered_side == ALL_RGB_SIDE as usize {
                "4096 × 4096 · All 16,777,216 colours".to_owned()
            } else {
                format!("{rendered_side} × {rendered_side} preview · 4096 × 4096 source")
            };
            ui.dev_label(
                "pane.allrgb.status",
                egui::RichText::new(text).color(theme::TEXT_SECONDARY),
            );
            if self.colormap != curve {
                ui.separator();
                ui.dev_label(
                    "pane.allrgb.colormap",
                    "Hilbert RGB ordering (this curve is 2D)",
                );
            }
        });
        // Reserve this space even once complete so the image never changes size
        // as a consequence of its own progress indicator disappearing.
        let (bar, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
        if fraction < 1.0 {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    bar.min,
                    egui::vec2(bar.width() * fraction, bar.height()),
                ),
                0.0,
                theme::TEXT_SECONDARY,
            );
        }
        *status = Some(RenderStatus {
            curve: self.curve.clone(),
            colormap: self.colormap.clone(),
            side: rendered_side,
            completed,
            resizing: self.pending_size.is_some(),
            error: self.error.clone(),
        });
        image_rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refinement_visits_each_pixel_once_and_covers_the_first_preview() {
        for side in [1, 2, 15, 16, 17, 31, 63, 127, 257] {
            let mut seen = vec![false; side * side];
            let mut covered = seen.clone();
            let mut samples = Samples::new(side);
            let first_stride = samples.first_stride;
            let mut checked_preview = false;
            for (x, y, stride) in &mut samples {
                assert!(
                    !seen[y * side + x],
                    "repeated sample at {x},{y} for side {side}"
                );
                seen[y * side + x] = true;
                if stride == first_stride {
                    for row in y..(y + stride).min(side) {
                        covered[row * side + x..row * side + (x + stride).min(side)].fill(true);
                    }
                } else if !checked_preview {
                    assert!(covered.iter().all(|&pixel| pixel));
                    checked_preview = true;
                }
            }
            assert!(seen.iter().all(|&pixel| pixel));
            assert!(covered.iter().all(|&pixel| pixel));
        }
    }

    #[test]
    fn resolution_fits_the_display_with_source_and_texture_limits() {
        assert_eq!(display_side(301.8, 8192), 301);
        assert_eq!(display_side(5000.0, 8192), 4096);
        assert_eq!(display_side(2500.0, 2048), 2048);
        assert_eq!(display_side(0.0, 8192), 1);
        for side in [1, 17, 301, 4096] {
            let coordinates: Vec<_> = (0..side).map(|x| source_coordinate(x, side)).collect();
            assert!(coordinates.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(coordinates.iter().all(|&x| x < ALL_RGB_SIDE));
        }
        for x in 0..4096 {
            assert_eq!(source_coordinate(x, 4096), x as u32);
        }
    }

    #[test]
    fn display_density_does_not_increase_preview_work() {
        for density in [1.0, 2.0, 3.0] {
            let context = egui::Context::default();
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(200.0, 180.0),
                )),
                ..Default::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(density);
            let mut view = AllRgbView::default();
            let mut status = None;
            context
                .run_ui(input, |ui| {
                    let image_rect = view.show(ui, "hilbert", &mut status);
                    assert_eq!(ui.ctx().pixels_per_point(), density);
                    let status = status.as_ref().unwrap();
                    assert_eq!(status.side, image_rect.width().floor() as usize);
                    assert_eq!(status.side, 108);
                })
                .drop_without_applying_deltas();
        }
    }

    #[test]
    fn progressive_image_matches_direct_sampling() {
        for curve in ["hilbert", "loom", "moore"] {
            let mut job = RenderJob::new(curve, colormap_for(curve), 17).unwrap();
            while !job.complete() {
                job.advance(31);
            }
            assert_eq!(job.completed, 17 * 17);
            job.advance(31);
            assert_eq!(
                job.completed,
                17 * 17,
                "completed previews must stop sampling"
            );
            for y in 0..17 {
                for x in 0..17 {
                    let [red, green, blue] = job
                        .sampler
                        .color_at(source_coordinate(x, 17), source_coordinate(y, 17));
                    assert_eq!(job.image[(x, y)], Color32::from_rgb(red, green, blue));
                }
            }
        }
    }

    #[test]
    fn resizing_debounces_and_curve_changes_discard_old_work() {
        let mut view = AllRgbView::default();
        view.prepare("hilbert", 32, 0.0);
        for _ in 0..7 {
            view.job.as_mut().unwrap().advance(1);
        }
        view.prepare("hilbert", 64, 1.0);
        assert_eq!(view.job.as_ref().unwrap().image.size[0], 32);
        view.prepare("hilbert", 65, 1.1);
        view.prepare("hilbert", 65, 1.2);
        assert_eq!(view.job.as_ref().unwrap().completed, 7);
        view.prepare("hilbert", 65, 1.3);
        assert_eq!(view.job.as_ref().unwrap().image.size[0], 65);
        assert_eq!(view.job.as_ref().unwrap().completed, 0);
        view.prepare("moore", 65, 1.4);
        assert_eq!(view.curve, "moore");
        assert_eq!(view.colormap, "hilbert");
        assert!(view.pending_size.is_none());
    }
}
