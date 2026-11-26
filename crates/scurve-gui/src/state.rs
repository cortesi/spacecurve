//! State management for the GUI application.

use crate::{FixtureState, Pane, snake::advance_snake_offset, theme};

/// Advance time-based state by `delta` seconds and update animations.
pub fn advance(state: &mut FixtureState, delta: f32) {
    let FixtureState {
        app_state,
        shared_settings,
        selected_curve,
        selected_3d_curve,
        ..
    } = state;

    // Static views also leave the inactive curve animations untouched.
    if !matches!(app_state.current_pane, Pane::TwoD | Pane::ThreeD)
        || app_state.paused
        || app_state.mouse_dragging
    {
        return;
    }

    // Convert 0-100 scale to actual rotation speed using base speed
    let actual_rotation_speed =
        theme::animation::BASE_ROTATION_SPEED * (shared_settings.spin_speed / 100.0);
    app_state.rotation_angle += delta * actual_rotation_speed;

    // Snake animation speed from settings
    let snake_increment = delta * shared_settings.snake_speed;

    // Update snake offsets for both 2D and 3D
    if shared_settings.snake_enabled {
        selected_curve.snake_offset = advance_snake_offset(
            selected_curve.snake_offset,
            snake_increment,
            selected_curve.ensure_curve_length(),
        );
        selected_3d_curve.snake_offset = advance_snake_offset(
            selected_3d_curve.snake_offset,
            snake_increment,
            selected_3d_curve.ensure_curve_length(),
        );
    }
}
