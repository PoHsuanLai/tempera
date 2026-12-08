use bevy::prelude::*;

/// Visual config for a NumberField. Controls the dimensions, colors,
/// and rounding of the `[−] [value] [+]` strip. Callers pass the raw
/// values they want — no semantic size variants.
#[derive(Clone, Copy, Debug)]
pub struct NumberFieldConfig {
    /// Width of the value input.
    pub input_width: f32,
    /// Background of the value input.
    pub input_bg: Color,
    /// Height of the strip.
    pub height: f32,
    /// Gap between the segments.
    pub gap: f32,
    /// Stepper background at rest.
    pub bg: Color,
    /// Stepper background while hovered.
    pub bg_hover: Color,
    /// Corner radius of the strip.
    pub border_radius: f32,
    /// Width of each stepper button.
    pub stepper_width: f32,
}

impl Default for NumberFieldConfig {
    fn default() -> Self {
        Self {
            input_width: 80.0,
            input_bg: Color::NONE,
            height: 28.0,
            gap: 2.0,
            bg: Color::NONE,
            bg_hover: Color::NONE,
            border_radius: 4.0,
            stepper_width: 28.0,
        }
    }
}
