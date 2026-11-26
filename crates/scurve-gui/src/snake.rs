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

/// Fill a preallocated buffer with the indices occupied by the snake overlay.
pub fn fill_snake_segments(
    out: &mut Vec<usize>,
    snake_offset: f32,
    snake_length_percent: f32,
    curve_length: spacecurve::DefaultIndex,
) {
    out.clear();

    let Ok(curve_length) = usize::try_from(curve_length) else {
        return;
    };
    if curve_length == 0 {
        return;
    }

    let start_offset = snake_offset as usize;
    let snake_length = ((snake_length_percent / 100.0) * curve_length as f32).round() as usize;
    let snake_length = snake_length.max(1);

    if out.capacity() < snake_length {
        out.reserve(snake_length - out.capacity());
    }

    for i in 0..snake_length {
        let segment_index = (start_offset + i) % curve_length;
        out.push(segment_index);
    }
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
    use super::{half_segment_end, snake_body_indices};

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
}
