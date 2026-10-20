//! State management for the GUI application.

use crate::{
    Pane, Selected3DCurve, SelectedCurve, SharedSettings, snake::advance_snake_offset, theme,
};

/// Logic controller for updating application state.
pub struct AnimationController;

impl AnimationController {
    /// Advance time-based state by `delta` seconds and update animations.
    pub fn update(
        delta: f32,
        app_state: &mut crate::AppState,
        shared_settings: &SharedSettings,
        selected_curve: &mut SelectedCurve,
        selected_3d_curve: &mut Selected3DCurve,
    ) {
        // Static views also leave the inactive curve animations untouched.
        if !matches!(app_state.current_pane, Pane::TwoD | Pane::ThreeD)
            || app_state.paused
            || app_state.mouse_dragging
        {
            return;
        }

        app_state.animation_time += delta;

        // Convert 0-100 scale to actual rotation speed using base speed
        let actual_rotation_speed =
            theme::animation::BASE_ROTATION_SPEED * (shared_settings.spin_speed / 100.0);
        app_state.rotation_angle += delta * actual_rotation_speed;

        // Update snake animation timing
        app_state.snake_time += delta;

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
}
