//! How many of the fight's steps each frame runs. The engine steps the fight
//! 60 times a second of fight, whatever the screen draws, so each frame runs
//! the whole number of steps nearest the time it brings and what earlier
//! frames left owed. A frame that comes late owes the next one a step more;
//! and on a phone whose two steps take longer than one refresh of the
//! screen, the frame that runs them comes late too, so the game stays at two
//! or three steps a frame for good: a Galaxy S25 Ultra fell from 60 to 39
//! frames a second that way once it warmed up and slowed itself
//! (2026-11-29). Gaffer on Games' "Fix Your Timestep" names the trap the
//! "spiral of death".
//!
//! So a frame runs at most the steps one refresh of the screen needs (1 on a
//! 60, 90, or 120 Hz screen, 2 on a 30 Hz one), and time owed beyond that is
//! let go: a slow frame costs a moment of the fight, not its smoothness. The
//! refresh is judged only from frames the game finished with time to spare,
//! which then waited for the screen. A phone too slow ever to finish a frame
//! early runs a step a frame, and plays the fight in slow motion, smoothly,
//! as a fighting game on a console slows down, rather than in jerks of
//! several steps at a time.

/// The longest a frame counts for, in seconds: after a pause, or while the
/// browser held the page back, the fight goes on from where it was.
const LONGEST_FRAME: f64 = 0.05;

/// The longest a screen takes to refresh, in seconds: 30 Hz, with a little
/// over for frames timed to the millisecond. A frame with time to spare that
/// came later than this came after a hiccup, not a refresh.
const SLOWEST_REFRESH: f64 = 0.035;

/// How many of the last frames with time to spare the screen's refresh is
/// judged from: the shortest of them, since a hiccup only makes a frame
/// come later.
const FRAMES_REMEMBERED: usize = 60;

/// How much less than a whole step a refresh may be and still be given that
/// step: a 60 Hz screen's frames, measured to the millisecond, come 16 or 17
/// ms apart, and a 50 Hz one's 20 ms apart, which is given two.
const STEP_SLACK: f64 = 0.15;

/// The steps owed to the fight, frame by frame.
#[derive(Clone, Debug)]
pub struct Pacing {
    /// Time the frames have brought that the steps have not covered, in
    /// seconds, within half a step either way: each frame runs the whole
    /// number of steps nearest the time owed, so a 60 Hz screen's frames,
    /// timed to the millisecond 16 or 17 ms apart, run a step each.
    owed: f64,
    /// How long the last frames that came after a frame with time to spare
    /// were, in seconds, oldest overwritten first; at first, none.
    spare: [f64; FRAMES_REMEMBERED],
    next: usize,
    /// How long the last frame's work took, in seconds, once it is told.
    worked: Option<f64>,
}

impl Default for Pacing {
    fn default() -> Self {
        Pacing {
            owed: 0.0,
            spare: [f64::INFINITY; FRAMES_REMEMBERED],
            next: 0,
            worked: None,
        }
    }
}

impl Pacing {
    /// How many steps of `step` seconds a frame runs that came `frame`
    /// seconds after the one before began, the fight running at `speed`: 1 at
    /// its own, less in slow motion (`impact.rs`), where most frames run none
    /// and draw the fight a little further on between two steps (`between`).
    pub fn steps(&mut self, frame: f64, speed: f64, step: f64) -> u32 {
        let frame = frame.clamp(0.0, LONGEST_FRAME);
        // The frame before finished its work in under half the time until
        // this one came: it waited for the screen, and came a refresh or a
        // few before this one.
        if let Some(work) = self.worked.take() {
            if work < frame / 2.0 && frame <= SLOWEST_REFRESH {
                self.spare[self.next] = frame;
                self.next = (self.next + 1) % FRAMES_REMEMBERED;
            }
        }
        let refresh = self.spare.iter().copied().fold(f64::INFINITY, f64::min);
        // A phone that has not had time to spare lately is too busy for
        // more than a step a frame, whatever its screen.
        let most = if refresh.is_finite() {
            ((refresh / step - STEP_SLACK).ceil() as u32).max(1)
        } else {
            1
        };
        self.owed += frame * speed;
        let due = (self.owed / step).round().max(0.0) as u32;
        // A late frame owes more than one refresh's steps: the rest of the
        // time is let go rather than owed on.
        self.owed -= due as f64 * step;
        due.min(most)
    }

    /// Has the next picture show the fight `between` of the way through its
    /// last step, the fight having gone back (`rewind.rs`).
    pub fn show(&mut self, between: f64, step: f64) {
        self.owed = (between.clamp(0.0, 1.0) - 0.5) * step;
    }

    /// Tells how long the frame's work took, its steps and drawing, in
    /// seconds, once it is done.
    pub fn worked(&mut self, seconds: f64) {
        self.worked = Some(seconds);
    }

    /// How far a frame draws the fight between its last two steps, from 0
    /// (where the step before the last left it) to 1 (where the last did):
    /// halfway when the frame comes just as a step is due.
    pub fn between(&self, step: f64) -> f64 {
        (self.owed / step + 0.5).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f64 = 1.0 / 60.0;

    /// Frames as a browser times them, to the millisecond: `refresh_ms`
    /// apart, each rounded as `Date.now()` rounds them.
    fn frames(refresh_ms: f64, count: usize) -> Vec<f64> {
        (0..count)
            .map(|frame| {
                let at = |n: usize| (n as f64 * refresh_ms).floor();
                (at(frame + 1) - at(frame)) / 1000.0
            })
            .collect()
    }

    /// The steps each frame runs, on a computer whose frames take
    /// `work_ms` milliseconds of work.
    fn run(pacing: &mut Pacing, frames: &[f64], work_ms: f64) -> Vec<u32> {
        frames
            .iter()
            .map(|&frame| {
                let steps = pacing.steps(frame, 1.0, STEP);
                pacing.worked(work_ms / 1000.0);
                steps
            })
            .collect()
    }

    /// The frames a phone with a 60 Hz screen draws, and the steps they
    /// run, as `steps_for` decides them from each frame's length and the
    /// last frame's work: each frame takes `step_ms` a step and 1 ms to draw,
    /// and shows on the first refresh after its work is done; frame 100 is
    /// held up 40 ms besides.
    fn play_60_hz(step_ms: f64, steps_for: &mut dyn FnMut(f64, f64) -> u32) -> Vec<u32> {
        let refresh = 1000.0 / 60.0;
        let (mut frame_ms, mut work_ms) = (refresh, 0.0);
        let mut counts = Vec::new();
        for frame in 0..300 {
            let steps = steps_for(frame_ms / 1000.0, work_ms / 1000.0);
            counts.push(steps);
            let held = if frame == 100 { 40.0 } else { 0.0 };
            work_ms = step_ms * steps as f64 + 1.0 + held;
            frame_ms = (work_ms / refresh).ceil().max(1.0) * refresh;
        }
        counts
    }

    /// The steps each frame runs as the game ran them before: every step
    /// the time owed covers.
    fn catching_up() -> impl FnMut(f64, f64) -> u32 {
        let mut owed = 0.0;
        move |frame, _| {
            owed += frame.min(LONGEST_FRAME);
            let mut steps = 0;
            while owed >= STEP {
                owed -= STEP;
                steps += 1;
            }
            steps
        }
    }

    /// The steps each frame runs as `pacing` decides them.
    fn paced(pacing: &mut Pacing) -> impl FnMut(f64, f64) -> u32 + '_ {
        let mut first = true;
        move |frame, work| {
            if !first {
                pacing.worked(work);
            }
            first = false;
            pacing.steps(frame, 1.0, STEP)
        }
    }

    /// On a 60 Hz screen each frame runs one step, though the browser times
    /// its frames 16 or 17 ms apart, and the fight keeps time.
    #[test]
    fn a_60_hz_screen_runs_a_step_a_frame() {
        let mut pacing = Pacing::default();
        let steps = run(&mut pacing, &frames(1000.0 / 60.0, 600), 4.0);
        assert!(steps.iter().all(|&steps| steps == 1), "{steps:?}");
    }

    /// On a 120 Hz screen every other frame runs a step, and on a 30 Hz one,
    /// as a browser saving the battery draws, each frame runs two once the
    /// first frame has shown the screen's pace: the fight goes at its own
    /// speed on both.
    #[test]
    fn a_120_or_30_hz_screen_keeps_the_fights_speed() {
        let mut fast = Pacing::default();
        let total: u32 = run(&mut fast, &frames(1000.0 / 120.0, 1200), 2.0)
            .iter()
            .sum();
        assert!(
            (599..=600).contains(&total),
            "120 Hz: {total} steps in 10 s"
        );
        let mut slow = Pacing::default();
        let steps = run(&mut slow, &frames(1000.0 / 30.0, 300), 8.0);
        assert!(
            steps[1..].iter().all(|&steps| steps == 2),
            "30 Hz: {steps:?}"
        );
    }

    /// In slow motion at a quarter of the fight's speed a 60 Hz screen runs a
    /// step every fourth frame, and each frame draws the fight a quarter of a
    /// step further on, so that it moves as smoothly as at its own speed.
    #[test]
    fn slow_motion_moves_on_with_every_frame() {
        let mut pacing = Pacing::default();
        let (mut steps, mut shown) = (0, Vec::new());
        for _ in 0..240 {
            steps += pacing.steps(1.0 / 60.0, 0.25, STEP);
            pacing.worked(0.004);
            shown.push(f64::from(steps) + pacing.between(STEP));
        }
        assert_eq!(steps, 60);
        for pair in shown.windows(2) {
            assert!((pair[1] - pair[0] - 0.25).abs() < 1.0e-9, "{pair:?}");
        }
    }

    /// A phone at 60 Hz whose step takes 12 ms and drawing 1 ms, so that one
    /// step fits a refresh and two do not, has one frame held up 40 ms. As
    /// it was, the next frame ran three steps, took 37 ms, came late enough
    /// to owe three again, and so on for good: 20 frames a second. Now it
    /// lets the late time go and is back at a step a refresh.
    #[test]
    fn a_late_frame_on_a_busy_phone_does_not_cut_its_frame_rate() {
        let mut pacing = Pacing::default();
        let now = play_60_hz(12.0, &mut paced(&mut pacing));
        assert!(
            now[110..].iter().all(|&steps| steps == 1),
            "after the late frame: {:?}",
            &now[100..120]
        );
        let before = play_60_hz(12.0, &mut catching_up());
        assert!(
            before[110..].iter().all(|&steps| steps > 1),
            "the old way never gets back to a step a frame: {:?}",
            &before[100..120]
        );
    }

    /// A phone at 60 Hz whose step takes 40 ms, three times as long as a
    /// refresh: no frame has time to spare, so each runs one step and the
    /// fight plays in slow motion at 20 frames a second. Catching up ran
    /// three steps a frame, 121 ms of work, and showed 7.5 frames a second,
    /// barely more of the fight for it.
    #[test]
    fn a_phone_too_slow_for_the_fight_plays_it_in_slow_motion_smoothly() {
        let mut pacing = Pacing::default();
        let now = play_60_hz(40.0, &mut paced(&mut pacing));
        assert!(
            now[110..].iter().all(|&steps| steps == 1),
            "{:?}",
            &now[100..120]
        );
        let before = play_60_hz(40.0, &mut catching_up());
        assert!(
            before[110..].iter().all(|&steps| steps == 3),
            "{:?}",
            &before[100..120]
        );
    }
}
