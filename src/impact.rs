//! The big hits: when a punch lands really hard, the fight slows down for a
//! moment and the camera pushes in on the struck head, and as a fighter goes
//! down the fall is shown slowly too (the user's idea, 2026-12-26: "maybe some
//! slow motion when some hard hit is happening, for example like in Mortal
//! Kombat"). Any punch that lands fast holds the picture for a few frames as
//! the fist touches, as fighting games do (hit stop), longer the faster it
//! landed.
//!
//! Only how the fight is shown changes. The world's steps are the same ones;
//! fewer of them run a second (`pacing.rs`), so a fight plays out just as it
//! would have.
//!
//! How hard a hit was is the engine's to say: how far the blow changed the
//! head's turning (`rp::World::head_blows`), which it knows three steps after
//! the fist landed, so the head snaps at the fight's own speed first and the
//! slow motion takes over from there. About 67 punches a minute land on heads
//! in a bout and about two turn one by `HARD` or more (`readouts.rs`,
//! `print_hits`). Slowing for every hit would tire the player and take the
//! fight out of their hands: in an experiment with 1,699 players, feedback
//! that followed how well they did made a game more enjoyable, and louder
//! feedback on everything made it less (Kao et al. 2024,
//! doi:10.1145/3613904.3642656). A study of what makes hits feel strong found
//! hit stop, matching sound, and a camera that moves for the big hits to
//! matter most (Lin et al. 2022, arXiv:2208.06155).

use realistic_physics as rp;

use crate::game::{LEFT, RIGHT};

/// How far a blow must change a head's turning to be a hard hit, in radians a
/// second; one of 34 knocks out (the engine's `knockout.rs`).
pub const HARD: f64 = 28.0;
/// One this hard is shown however soon after the last.
const HARDEST: f64 = 31.0;
/// How long after one slow motion ended a hard hit begins the next, in
/// seconds. A fall is always shown.
const REST_SECONDS: f64 = 4.0;
/// How long the picture holds as a fist touches, in seconds, for a punch
/// landing at `HOLD_FROM` metres a second, none, and at `HOLD_TO`, the
/// longest: a fighting game's 5 frames.
const HOLD_SECONDS: f64 = 0.083;
const HOLD_FROM: f64 = 6.5;
const HOLD_TO: f64 = 10.0;
/// How fast the fight runs while the picture holds.
const HOLD_SPEED: f64 = 0.06;

/// What is being shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A fist touching: the picture holds.
    Touch,
    /// A hard hit.
    Hard,
    /// A hit that knocked a fighter out.
    Out,
    /// A fighter going down.
    Fall,
}

/// How a moment goes: how fast the fight runs at first and for how long, how
/// long it takes to get back to its own speed, in seconds of the player's
/// time, and how far the camera pushes in.
struct Course {
    speed: f64,
    slow: f64,
    back: f64,
    push: f64,
}

impl Kind {
    fn course(self) -> Course {
        match self {
            // Its length is the punch's own (`Shown::hold`).
            Kind::Touch => Course {
                speed: HOLD_SPEED,
                slow: 0.0,
                back: 0.0,
                push: 0.0,
            },
            Kind::Hard => Course {
                speed: 0.22,
                slow: 0.55,
                back: 0.35,
                push: 1.0,
            },
            Kind::Out => Course {
                speed: 0.16,
                slow: 1.0,
                back: 0.5,
                push: 1.0,
            },
            Kind::Fall => Course {
                speed: 0.35,
                slow: 0.9,
                back: 0.4,
                push: 0.0,
            },
        }
    }
}

/// How long the camera takes to push in, and to draw back after the slow
/// part, in seconds.
const PUSH_IN_SECONDS: f64 = 0.12;
const PUSH_OUT_SECONDS: f64 = 0.45;

#[derive(Clone, Copy, Debug)]
struct Shown {
    kind: Kind,
    /// Seconds of the player's time since it began, and how long a touch
    /// holds.
    since: f64,
    hold: f64,
}

/// The moment being shown, if any, and what the last steps held.
#[derive(Clone, Debug)]
pub struct Impact {
    shown: Option<Shown>,
    /// How far the camera has pushed in, drawing back once its moment is over,
    /// and on whose head.
    push: f64,
    on: usize,
    /// Seconds since the last slow motion ended.
    rested: f64,
    /// The blows to each fighter's head measured so far, and whether each was
    /// down.
    blows: [u32; 2],
    down: [bool; 2],
    out: [bool; 2],
}

impl Default for Impact {
    fn default() -> Impact {
        Impact {
            shown: None,
            push: 0.0,
            on: LEFT,
            rested: REST_SECONDS,
            blows: [0; 2],
            down: [false; 2],
            out: [false; 2],
        }
    }
}

/// `x` from 0 to 1, slow at both ends.
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Impact {
    /// Takes in what the world's last step held: a punch that landed, how
    /// hard one before it turned out, a fighter knocked out or going down.
    pub fn watch(&mut self, world: &rp::World) {
        for punch in world.landed_punches() {
            let hold =
                HOLD_SECONDS * ((punch.speed - HOLD_FROM) / (HOLD_TO - HOLD_FROM)).clamp(0.0, 1.0);
            let clean = crate::bout::clean(punch.struck);
            if clean && hold > 0.0 && self.shown.is_none() {
                self.begin(Kind::Touch, punch.on, hold);
            }
        }
        for on in [LEFT, RIGHT] {
            let (blows, turn) = world.head_blows(on);
            let measured = blows != self.blows[on];
            self.blows[on] = blows;
            let out = world.knocked_out(on);
            let down = world.fighter_fallen(on);
            if out && !self.out[on] {
                self.begin(Kind::Out, on, 0.0);
            } else if down && !self.down[on] {
                // Only a fall a blow brought about: one who slips just falls.
                if world.head_struck_ago(on) < crate::bout::KNOCKED_DOWN_SECONDS {
                    self.begin(Kind::Fall, on, 0.0);
                }
            } else if measured && !down && turn >= HARD {
                if !self.slowed() && (self.rested >= REST_SECONDS || turn >= HARDEST) {
                    self.begin(Kind::Hard, on, 0.0);
                }
            }
            self.out[on] = out;
            self.down[on] = down;
        }
    }

    fn begin(&mut self, kind: Kind, on: usize, hold: f64) {
        self.shown = Some(Shown {
            kind,
            since: 0.0,
            hold,
        });
        self.on = on;
    }

    /// Lets a frame of `seconds` of the player's time pass, and says how fast
    /// the fight runs in it: 1 at its own speed.
    pub fn pass(&mut self, seconds: f64) -> f64 {
        self.rested += seconds;
        let Some(shown) = &mut self.shown else {
            self.push = (self.push - seconds / PUSH_OUT_SECONDS).max(0.0);
            return 1.0;
        };
        let course = shown.kind.course();
        let slow = course.slow + shown.hold;
        let speed = if shown.since < slow {
            course.speed
        } else {
            let back = smooth((shown.since - slow) / course.back.max(1.0e-9));
            course.speed + (1.0 - course.speed) * back
        };
        if shown.since < slow && course.push > 0.0 {
            self.push = (self.push + seconds / PUSH_IN_SECONDS).min(course.push);
        } else {
            self.push = (self.push - seconds / PUSH_OUT_SECONDS).max(0.0);
        }
        shown.since += seconds;
        if shown.since >= slow + course.back {
            if shown.kind != Kind::Touch {
                self.rested = 0.0;
            }
            self.shown = None;
        }
        speed
    }

    /// How far the camera has pushed in, from 0 to 1, and on whose head.
    pub fn push(&self) -> (f64, usize) {
        (smooth(self.push), self.on)
    }

    /// What is being shown now, if anything.
    pub fn showing(&self) -> Option<Kind> {
        self.shown.map(|shown| shown.kind)
    }

    /// Whether the fight is in slow motion now: more than a fist's touch.
    pub fn slowed(&self) -> bool {
        self.showing().is_some_and(|kind| kind != Kind::Touch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    /// How fast the fight runs on each frame of a moment, until it is over.
    fn course_of(kind: Kind) -> Vec<f64> {
        let mut impact = Impact::default();
        impact.begin(kind, RIGHT, 0.05);
        let mut speeds = Vec::new();
        while impact.showing().is_some() {
            speeds.push(impact.pass(FRAME));
        }
        speeds
    }

    /// A moment slows the fight at once, brings it back smoothly, and is over
    /// within two seconds, so that the player soon has their fight again.
    #[test]
    fn a_moment_slows_the_fight_and_gives_it_back() {
        for kind in [Kind::Touch, Kind::Hard, Kind::Out, Kind::Fall] {
            let speeds = course_of(kind);
            assert!(speeds[0] < 0.5, "{kind:?} begins at {}", speeds[0]);
            assert!(
                speeds.windows(2).all(|pair| pair[1] >= pair[0] - 1.0e-9),
                "{kind:?} slows again on its way back: {speeds:?}"
            );
            assert!(
                speeds.len() as f64 * FRAME < 2.0,
                "{kind:?} takes {} frames",
                speeds.len()
            );
        }
        assert!(course_of(Kind::Touch).len() <= 6);
    }

    /// The camera pushes in during a hard hit and is back where it was within
    /// a second of its end.
    #[test]
    fn the_push_comes_and_goes() {
        let mut impact = Impact::default();
        impact.begin(Kind::Hard, RIGHT, 0.0);
        let mut most = 0.0_f64;
        for _ in 0..120 {
            impact.pass(FRAME);
            most = most.max(impact.push().0);
            assert_eq!(impact.push().1, RIGHT);
        }
        assert!(most > 0.99, "it pushed in {most:.2} of the way");
        assert_eq!(impact.push().0, 0.0);
    }
}
