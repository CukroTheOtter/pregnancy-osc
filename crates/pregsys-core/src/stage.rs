//! Turns pregnancy progress into the value written to the avatar's belly
//! parameter (`stage` in the mapping).

/// Below this the avatar treats the belly as "not pregnant".
pub const MIN_PREGNANT_STAGE: f32 = 0.0002;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageInput {
    /// `None` = not pregnant.
    pub progress: Option<f64>,
    /// Per-avatar belly size multiplier (1 = normal).
    pub belly_scale: f64,
}

impl Default for StageInput {
    fn default() -> Self {
        Self { progress: None, belly_scale: 1.0 }
    }
}

pub fn stage_value(i: StageInput) -> f32 {
    let Some(p) = i.progress else { return 0.0 };
    let v = p.clamp(0.0, 1.0) * i.belly_scale.clamp(0.0, 2.0);
    (v.min(1.0) as f32).max(MIN_PREGNANT_STAGE)
}

/// What progress does an avatar's current belly value mean?
pub fn progress_from_stage(stage: f32) -> f64 {
    stage.clamp(0.0, 1.0) as f64
}

/// Input for the avatar's Extra size (`bellyExtra`): the SDK's Bigger Belly
/// blends to its bigger belly by this much, scaled by Stage on the avatar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtraInput {
    pub progress: f64,
    pub babies: u32,
    /// A litter: its usual size (that size and smaller get no extra).
    pub litter: Option<u32>,
    /// Twins and more make the belly bigger.
    pub multiples: bool,
    /// The belly keeps growing past the due date.
    pub overdue: bool,
    /// How far past due (fraction of the term) it takes to reach full extra size.
    pub max_overdue_fraction: f64,
}

/// Bigger for twins and more, litters off: by how many babies (1 to 4: quads
/// is the most `roll_babies` gives).
const SINGLES: [f64; 4] = [0.0, 0.35, 0.60, 0.80];
/// Bigger for twins and more, litters on: by how many over the usual size (0 to 7).
const LITTERS: [f64; 8] = [0.0, 0.15, 0.30, 0.45, 0.60, 0.70, 0.80, 0.90];

/// Extra size from 0 to 1, in two parts (each one a setting):
/// - Bigger for twins and more: set at conception, from `SINGLES` (by count)
///   or `LITTERS` (by how many over the usual size; the usual size or fewer
///   is a normal belly).
/// - Keep growing when overdue: past the due date, fills the room left up to
///   1, easing in and out (smoothstep) over `max_overdue_fraction` of the term.
pub fn extra_value(i: ExtraInput) -> f32 {
    let max = crate::fertility::MAX_BABIES as usize;
    let base = match (i.multiples, i.litter) {
        (false, _) => 0.0,
        (true, Some(usual)) => LITTERS[(i.babies as usize).min(max).saturating_sub(usual as usize).min(LITTERS.len() - 1)],
        (true, None) => SINGLES[(i.babies as usize).clamp(1, SINGLES.len()) - 1],
    };
    let over = if i.overdue && i.progress > 1.0 {
        let t = ((i.progress - 1.0) / i.max_overdue_fraction.max(1e-6)).min(1.0);
        t * t * (3.0 - 2.0 * t)
    } else {
        0.0
    };
    (base + (1.0 - base) * over) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(p: f64) -> StageInput {
        StageInput { progress: Some(p), ..Default::default() }
    }

    #[test]
    fn not_pregnant_is_zero() {
        assert_eq!(stage_value(StageInput::default()), 0.0);
    }

    #[test]
    fn normal_range() {
        assert_eq!(stage_value(input(0.0)), MIN_PREGNANT_STAGE);
        assert!((stage_value(input(0.5)) - 0.5).abs() < 1e-6);
        assert_eq!(stage_value(input(1.7)), 1.0);
    }

    /// Weeks past due as progress (9 months = 40 weeks).
    fn past(weeks: f64) -> f64 {
        1.0 + weeks / 40.0
    }

    #[test]
    fn extra_size() {
        let mk = |progress, babies| ExtraInput { progress, babies, litter: None, multiples: true, overdue: true, max_overdue_fraction: 0.15 };
        let near = |a: f32, b: f64| (a as f64 - b).abs() < 1e-3;
        assert_eq!(extra_value(mk(0.5, 1)), 0.0);
        assert!(near(extra_value(mk(0.5, 2)), 0.35));
        assert!(near(extra_value(mk(0.5, 3)), 0.60));
        assert!(near(extra_value(mk(0.5, 4)), 0.80));
        assert!(near(extra_value(mk(0.5, 9)), 0.80), "quads is the most");
        // Overdue eases in: nothing at the due date, about a quarter of the room by week 42,
        // half by week 43, full by week 46, then it stops.
        assert_eq!(extra_value(mk(1.0, 1)), 0.0);
        assert!(extra_value(mk(past(0.25), 1)) < 0.01, "no jump at the due date");
        assert!(near(extra_value(mk(past(2.0), 1)), 0.259));
        assert!(near(extra_value(mk(past(3.0), 1)), 0.5));
        assert!(near(extra_value(mk(past(3.0), 2)), 0.675), "twins: half the room left");
        assert_eq!(extra_value(mk(past(6.0), 3)), 1.0);
        assert_eq!(extra_value(mk(2.0, 3)), 1.0);
        // Both off.
        let off = ExtraInput { multiples: false, overdue: false, ..mk(2.0, 3) };
        assert_eq!(extra_value(off), 0.0);
        // Only overdue.
        assert!(near(extra_value(ExtraInput { multiples: false, ..mk(past(3.0), 3) }), 0.5));
    }

    #[test]
    fn a_usual_litter_is_a_normal_belly() {
        let mk = |babies| ExtraInput { progress: 0.5, babies, litter: Some(4), multiples: true, overdue: true, max_overdue_fraction: 0.15 };
        let near = |a: f32, b: f64| (a as f64 - b).abs() < 1e-3;
        assert_eq!(extra_value(mk(3)), 0.0, "smaller than usual");
        assert_eq!(extra_value(mk(4)), 0.0, "the usual size");
        assert!(near(extra_value(mk(5)), 0.15));
        assert!(near(extra_value(mk(6)), 0.30));
        assert!(near(extra_value(mk(8)), 0.60), "the most babies");
        assert!(near(extra_value(ExtraInput { litter: Some(1), ..mk(8) }), 0.90), "7 over usual");
        // Overdue still grows to full.
        assert_eq!(extra_value(ExtraInput { progress: 2.0, ..mk(4) }), 1.0);
        // Usual 8: never bigger than normal for its size.
        assert_eq!(extra_value(ExtraInput { litter: Some(8), ..mk(8) }), 0.0);
    }

    #[test]
    fn belly_scale() {
        let i = StageInput { progress: Some(0.5), belly_scale: 0.5, ..Default::default() };
        assert!((stage_value(i) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn inverse() {
        assert!((progress_from_stage(0.25) - 0.25).abs() < 1e-6);
    }
}
