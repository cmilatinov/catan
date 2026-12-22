//! A damped spring that pulls one number towards a target. It moves by the exact solution
//! of the spring's motion rather than in steps, so any frame rate shows the same movement.

/// How hard a spring pulls and how fast it loses speed, per second for a unit mass. It
/// swings a little past its target before it settles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SpringKind {
    stiffness: f32,
    damping: f32,
}

impl SpringKind {
    /// A spring damped too little to creep to its target, which is the only kind
    /// [`Spring::advance`] solves.
    pub(super) const fn new(stiffness: f32, damping: f32) -> Self {
        assert!(damping * damping < 4.0 * stiffness);
        Self { stiffness, damping }
    }
}

/// Where a spring is pulled to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SpringTarget {
    /// Where the target is once the time advanced by has passed.
    pub(super) at: f32,
    /// How fast the target moved there, per second.
    pub(super) speed: f32,
}

/// A number on a spring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spring {
    pub(super) value: f32,
    speed: f32,
}

impl Spring {
    /// A spring at rest at `value`.
    pub(super) fn at_rest(value: f32) -> Self {
        Self { value, speed: 0.0 }
    }

    /// Moves `seconds` on towards `target`. A new target takes over from the speed the
    /// spring has.
    pub(super) fn advance(&mut self, kind: SpringKind, target: SpringTarget, seconds: f32) {
        let decay = kind.damping * 0.5;
        let swing = (kind.stiffness - decay * decay).sqrt();
        // A spring that follows a moving target trails it by this much.
        let trail = target.speed * kind.damping / kind.stiffness;
        let start = target.at - target.speed * seconds;
        let offset = self.value - start + trail;
        let speed = self.speed - target.speed;
        let (sin, cos) = (swing * seconds).sin_cos();
        let left = (-decay * seconds).exp();
        let push = (speed + decay * offset) / swing;
        let brake = (decay * speed + kind.stiffness * offset) / swing;
        self.value = target.at - trail + left * (offset * cos + push * sin);
        self.speed = target.speed + left * (speed * cos - brake * sin);
    }
}

#[cfg(test)]
mod tests;
