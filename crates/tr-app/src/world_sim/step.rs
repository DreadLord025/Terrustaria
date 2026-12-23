//! The shared fixed-timestep stepper (plan stage A4): every simulation system
//! advances on a 60 Hz clock with a per-frame step cap, no matter the rendered
//! frame rate.
//!
//! Deliberate port deviation (docs/ANALYSIS.md "Audit 4 FixedStepper catch-up
//! accumulator deviation"): C# `Main.Update` (`Main.cs:17279-17296`) either runs
//! one variable-dt `DoUpdate` per presented frame (`improvedSubtleFrameSkip`
//! default) or — in the non-default `FrameSkipMode.Off`/`!improvedSubtleFrameSkip`
//! branch this accumulator is shaped after — at most ONE update per call
//! (`if (UpdateTimeAccumulator < TARGET_FRAME_TIME) return;`) and clamps
//! `UpdateTimeAccumulator` to `[0, 3 * TARGET_FRAME_TIME]` after subtracting the
//! step (surplus discarded). This port catches up instead: up to `max_steps` (8)
//! fixed steps per frame, and `cap_backlog` keeps up to `max_steps` steps of
//! backlog that the following frames consume as bursts. The C# one-step/
//! 3×-clamped branch is mirrored only by `app/frame.rs::banked_update_step`
//! (`FIXED_STEP_CLOCK_LIVE && !IMPROVED_SUBTLE_FRAME_SKIP`).

/// One fixed-timestep accumulator: [`tick`](Self::tick) runs a callback once
/// per accumulated `step` seconds, never more than `max_steps` times per frame
/// — the shared shape of the six `while acc >= step && steps < 8` loops that
/// used to live in `impl App`.
pub(crate) struct FixedStepper {
    accum: f32,
    step: f32,
    max_steps: u32,
}

impl FixedStepper {
    /// A stepper ticking every `step` seconds, at most `max_steps` times per
    /// frame.
    pub(crate) fn new(step: f32, max_steps: u32) -> Self {
        Self {
            accum: 0.0,
            step,
            max_steps,
        }
    }

    /// Adds `dt` to the accumulator and runs `f(step)` once per due step.
    /// Returns the number of steps run (the waterfall rescan gate reads it).
    pub(crate) fn tick(&mut self, dt: f32, mut f: impl FnMut(f32)) -> u32 {
        self.accum += dt;
        let mut steps = 0;
        while self.accum >= self.step && steps < self.max_steps {
            f(self.step);
            self.accum -= self.step;
            steps += 1;
        }
        steps
    }

    /// The residual accumulator in seconds — the fraction of the next fixed
    /// step already elapsed. (The old render interpolation read it; the draw
    /// now uses the raw fixed-step state, fix/player-motion-blur.)
    #[allow(dead_code)] // kept for the stepper tests; no render consumer since the smear fix
    pub(crate) fn residual(&self) -> f32 {
        self.accum
    }

    /// Caps the backlog at `max_steps` worth of steps (`step * 8.0` for the
    /// live 60 Hz steppers): a long stall drops only the surplus beyond those
    /// `max_steps` steps; the kept backlog is consumed as catch-up bursts (up
    /// to `max_steps` steps per frame) on the following frames. Deliberate
    /// deviation from C#, which clamps `UpdateTimeAccumulator` to
    /// `[0, 3 * TARGET_FRAME_TIME]` after one update (`Main.cs:17294-17295`).
    pub(crate) fn cap_backlog(&mut self) {
        let cap = self.step * self.max_steps as f32;
        if self.accum > cap {
            self.accum = cap;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_runs_at_most_max_steps_per_frame() {
        let mut s = FixedStepper::new(1.0 / 60.0, 8);
        // A long stall runs the cap and the surplus backlog is clamped to
        // `max_steps` worth of steps (the port's 8x catch-up deviation,
        // docs/ANALYSIS.md "Audit 4 FixedStepper catch-up accumulator").
        assert_eq!(s.tick(1.0, |_| {}), 8);
        s.cap_backlog();
        assert!((s.residual() - 8.0 / 60.0).abs() < 1e-4, "{}", s.residual());
        // The next frame's dues come out of the kept backlog.
        let mut s = FixedStepper::new(1.0 / 60.0, 8);
        assert_eq!(s.tick(1.5 / 60.0, |_| {}), 1);
        assert!((s.residual() - 0.5 / 60.0).abs() < 1e-4, "{}", s.residual());
    }
}
