use crate::theme;

// --- Adjacency helpers ---

/// Check if two 2D points are adjacent (Manhattan distance <= 1).
#[inline]
pub fn is_adjacent_2d(a: &[u32; 2], b: &[u32; 2]) -> bool {
    let dx = (a[0] as i32 - b[0] as i32).abs();
    let dy = (a[1] as i32 - b[1] as i32).abs();
    dx + dy <= 1
}

/// Check if two 3D points are adjacent (Manhattan distance <= 1).
#[inline]
pub fn is_adjacent_3d(a: &[u32; 3], b: &[u32; 3]) -> bool {
    let dx = (a[0] as i32 - b[0] as i32).abs();
    let dy = (a[1] as i32 - b[1] as i32).abs();
    let dz = (a[2] as i32 - b[2] as i32).abs();
    dx + dy + dz <= 1
}

/// Advance the snake offset by `increment`, wrapping at `curve_length`.
///
/// Returns the new offset value. If `curve_length` is zero, returns 0.0. If
/// `curve_length` is None, the offset advances without wrapping.
pub fn advance_snake_offset(
    offset: f32,
    increment: f32,
    curve_length: Option<spacecurve::DefaultIndex>,
) -> f32 {
    let Some(len) = curve_length else {
        return offset + increment;
    };
    let len_f = len as f32;
    if len_f <= 0.0 {
        return 0.0;
    }
    let new_offset = offset + increment;
    if new_offset >= len_f {
        new_offset.rem_euclid(len_f)
    } else {
        new_offset
    }
}

/// Number of segments in a snake that covers `percent` of an `n`-point
/// curve, and at least one.
pub(crate) fn snake_length(percent: f32, n: usize) -> usize {
    ((percent / 100.0) * n as f32).round().max(1.0) as usize
}

/// Fill a reusable buffer with the indices of the `snake_length` segments
/// from `snake_offset`, wrapping past the end of an `n`-point curve.
pub fn fill_snake_segments(out: &mut Vec<usize>, snake_offset: f32, snake_length: usize, n: usize) {
    out.clear();
    if n == 0 {
        return;
    }
    let start = snake_offset as usize;
    out.extend((start..start + snake_length).map(|i| i % n));
}

/// Build an O(1) membership mask for fast neighbour lookups without allocation.
pub fn snake_membership_mask<'a>(
    segments: &[usize],
    total_points: usize,
    scratch: &'a mut Vec<bool>,
) -> &'a [bool] {
    if scratch.len() < total_points {
        scratch.resize(total_points, false);
    } else {
        scratch[..total_points].fill(false);
    }

    for &segment_index in segments {
        if segment_index < total_points {
            scratch[segment_index] = true;
        }
    }

    &scratch[..total_points]
}

/// Check membership in a boolean mask safely.
#[inline]
pub fn snake_mask_contains(mask: &[bool], idx: usize) -> bool {
    mask.get(idx).copied().unwrap_or(false)
}

/// Segment and fraction of a snake endpoint at curve position `pos` on an
/// `n`-point curve. Partway along a long jump that the snake hides, the
/// endpoint snaps to the end of the jump. `adjacent(a, b)` reports whether
/// points `a` and `b` are grid neighbours.
pub(crate) fn snake_endpoint(
    pos: f32,
    n: usize,
    show_long_jumps: bool,
    adjacent: impl Fn(usize, usize) -> bool,
) -> (usize, f32) {
    let segment = pos.floor() as usize % n;
    let next = (segment + 1) % n;
    let frac = pos.fract();
    if frac <= 0.0 {
        (segment, 0.0)
    } else if !show_long_jumps && !adjacent(segment, next) {
        (next, 0.0)
    } else {
        (segment, frac)
    }
}

/// End of the half-segment that marks an isolated node at `i`: halfway to the
/// next point, or, for the last point, half a step past it away from the
/// previous one. A single-point curve has none.
pub(crate) fn half_segment_end(points: &[egui::Pos2], i: usize) -> Option<egui::Pos2> {
    let current = points[i];
    if i + 1 < points.len() {
        Some(current + (points[i + 1] - current) * 0.5)
    } else if i > 0 {
        Some(current + (current - points[i - 1]) * 0.5)
    } else {
        None
    }
}

/// Draw the glowing marker at the snake head. Brighter markers are larger.
pub(crate) fn draw_head_marker(painter: &egui::Painter, pos: egui::Pos2, brightness: f32) {
    let scale = 0.7 + 0.3 * brightness;
    painter.circle_filled(
        pos,
        theme::canvas_3d::HEAD_MARKER_GLOW_RADIUS * scale,
        theme::curve_glow_color_alpha(brightness, theme::canvas_3d::HEAD_MARKER_GLOW_ALPHA),
    );
    painter.circle_filled(
        pos,
        theme::canvas_3d::HEAD_MARKER_RADIUS * scale,
        theme::curve_glow_color(brightness),
    );
}

/// Integer point indices covered by the snake body: from the first point at
/// or after the tail through `head_segment`, wrapping past the end of an
/// `n`-point curve.
pub(crate) fn snake_body_indices(
    tail_segment: usize,
    tail_frac: f32,
    head_segment: usize,
    n: usize,
) -> Vec<usize> {
    let first = if tail_frac > 0.0 {
        (tail_segment + 1) % n
    } else {
        tail_segment
    };
    if first <= head_segment {
        (first..=head_segment).collect()
    } else {
        (first..n).chain(0..=head_segment).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        fill_snake_segments, half_segment_end, snake_body_indices, snake_endpoint, snake_length,
    };

    #[test]
    fn snake_covers_a_rounded_share_of_the_curve_and_wraps() {
        assert_eq!(snake_length(5.0, 100), 5);
        assert_eq!(snake_length(0.0, 100), 1);
        assert_eq!(snake_length(12.5, 4), 1);
        assert_eq!(snake_length(37.5, 4), 2);
        let mut out = vec![9];
        fill_snake_segments(&mut out, 6.75, 3, 8);
        assert_eq!(out, [6, 7, 0]);
        fill_snake_segments(&mut out, 0.0, 3, 0);
        assert!(out.is_empty());
    }

    #[test]
    fn body_indices_start_after_a_fractional_tail_and_wrap() {
        assert_eq!(snake_body_indices(2, 0.0, 4, 8), [2, 3, 4]);
        assert_eq!(snake_body_indices(2, 0.5, 4, 8), [3, 4]);
        assert_eq!(snake_body_indices(6, 0.25, 1, 8), [7, 0, 1]);
        assert_eq!(snake_body_indices(7, 0.25, 1, 8), [0, 1]);
    }

    #[test]
    fn half_segments_point_forward_except_at_the_end() {
        let p = egui::pos2;
        let points = [p(0.0, 0.0), p(2.0, 0.0), p(4.0, 2.0)];
        assert_eq!(half_segment_end(&points, 0), Some(p(1.0, 0.0)));
        assert_eq!(half_segment_end(&points, 1), Some(p(3.0, 1.0)));
        assert_eq!(half_segment_end(&points, 2), Some(p(5.0, 3.0)));
        assert_eq!(half_segment_end(&points[..1], 0), None);
    }

    #[test]
    fn endpoints_interpolate_or_snap_past_hidden_long_jumps() {
        let jump_after_two = |a: usize, _b: usize| a != 2;
        assert_eq!(snake_endpoint(1.0, 4, false, jump_after_two), (1, 0.0));
        assert_eq!(snake_endpoint(1.25, 4, false, jump_after_two), (1, 0.25));
        assert_eq!(snake_endpoint(2.5, 4, false, jump_after_two), (3, 0.0));
        assert_eq!(snake_endpoint(2.5, 4, true, jump_after_two), (2, 0.5));
        assert_eq!(snake_endpoint(3.5, 4, false, jump_after_two), (3, 0.5));
    }
}
