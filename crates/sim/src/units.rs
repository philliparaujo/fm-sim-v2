//! Units, timing and field geometry.
//!
//! Coordinates: `x` runs the length of the field, from the back of the left end
//! zone (0) to the back of the right end zone ([`TOTAL_LENGTH`]). `y` runs
//! sideline to sideline, 0 at the top sideline as seen in the All-22 view.
//! `z` is height above the turf. The offense always attacks toward +x; facing
//! +x, the offense's left is −y.

/// Simulation ticks per second (physics rate). Decisions run at a lower rate.
pub const TICK_HZ: u32 = 30;
/// Seconds per tick.
pub const DT: f32 = 1.0 / TICK_HZ as f32;
/// Ticks between decision updates (decisions run at 10 Hz, physics at 30 Hz).
pub const DECISION_INTERVAL: u32 = TICK_HZ / 10;

pub const YARDS_PER_METER: f32 = 1.093_613_3;
/// Gravity in yards/s² (9.80665 m/s²).
pub const GRAVITY: f32 = 9.806_65 * YARDS_PER_METER;

/// Goal line to goal line.
pub const FIELD_LENGTH: f32 = 100.0;
pub const ENDZONE_DEPTH: f32 = 10.0;
/// Back line to back line.
pub const TOTAL_LENGTH: f32 = FIELD_LENGTH + 2.0 * ENDZONE_DEPTH;
/// Sideline to sideline (160 ft).
pub const FIELD_WIDTH: f32 = 160.0 / 3.0;
/// NFL hash marks sit 70 ft 9 in from each sideline.
pub const HASH_INSET: f32 = (70.0 + 9.0 / 12.0) / 3.0;

/// Converts an offense-relative yard line (own 25 → 25, opponent's 30 → 70)
/// into a field `x` coordinate.
pub fn yard_line_to_x(yards_from_own_goal: f32) -> f32 {
    ENDZONE_DEPTH + yards_from_own_goal
}

pub fn seconds_to_ticks(seconds: f32) -> u32 {
    (seconds * TICK_HZ as f32).round() as u32
}
