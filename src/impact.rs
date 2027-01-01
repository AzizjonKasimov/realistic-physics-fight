//! The big hits: a punch or a kick that lands really hard is shown in slow
//! motion from before its fist or foot touches, near what it strikes, and if it
//! dazes the fighter, knocks him out, or folds him over his belly, until his
//! legs have given way. The user's idea
//! (2026-12-26): "maybe some slow motion when some hard hit is happening, for
//! example like in Mortal Kombat". Any other punch that lands fast holds the
//! picture for a few frames as the fist touches, as fighting games do (hit
//! stop), longer the faster it landed.
//!
//! The first version began once the blow had been measured, after the fist had
//! landed, ran at 0.22 of the fight's speed, and was over in under a second.
//! The user, having played it: "it's not slow enough", "it's very momentarily
//! happens", and "it feels like the slow-mo starts after the major hit. But it
//! would be nice, if slow motion starts before the major hit so that we can see
//! the major hit in slow motion." So the fight now goes back to just before a
//! hard hit (`rewind.rs`): the picture cuts to a nearer one with the fist on
//! its way, time slows down, stands still for a blink as the fist touches, and
//! stays slow while the head goes back. A fall had a slow motion of its own,
//! from the moment the fighter counted as down, on his knees by then: too late
//! as well. Of 21 falls in ten minutes of bouts, 18 came within a second of the
//! blow that dazed him and most within half of one, so the hit's own slow
//! motion now goes on to them.
//!
//! Only how the fight is shown changes. The world's steps are the same ones;
//! fewer of them run a second (`pacing.rs`), so a fight plays out just as it
//! would have.
//!
//! About 70 punches a minute land on heads in a bout and two or three turn one
//! by `HARD` or more (`readouts.rs`, `print_hits`). Slowing for every hit would
//! tire the player and take the fight out of their hands: in an experiment with
//! 1,699 players, feedback that followed how well they did made a game more
//! enjoyable, and louder feedback on everything made it less (Kao et al. 2024,
//! doi:10.1145/3613904.3642656). A study of what makes hits feel strong found
//! hit stop, matching sound, and a camera that moves for the big hits to
//! matter most (Lin et al. 2022, arXiv:2208.06155). Peggle, too, slows down
//! and comes near while its ball is still about to touch the last peg.

use realistic_physics as rp;

use crate::game::{LEFT, RIGHT};

/// How far a blow must change a head's turning to be a hard hit, in radians a
/// second; one of 34 knocks out (the engine's `knockout.rs`).
pub const HARD: f64 = 28.0;
/// One this hard is shown however soon after the last.
const HARDEST: f64 = 31.0;
/// How much energy a kick must drive into a belly or a chest to be a hard hit,
/// in joules; one of 250 hurts as much as a blow there can, and nearly every
/// one over 230 puts a fighter down (the engine's `winded.rs`). One over that is
/// shown however soon after the last.
pub const HARD_KICK: f64 = 190.0;
const HARDEST_KICK: f64 = 230.0;
/// How long after one slow motion ended a hard hit begins the next, in
/// seconds. A knockout is always shown.
const REST_SECONDS: f64 = 5.0;
/// How long the picture holds as a fist touches, in seconds, for a punch
/// landing at `HOLD_FROM` metres a second, none, and at `HOLD_TO`, the
/// longest: a fighting game's 5 frames.
const HOLD_SECONDS: f64 = 0.083;
const HOLD_FROM: f64 = 6.5;
const HOLD_TO: f64 = 10.0;

/// The fight's steps a second of its own time.
pub const STEPS_A_SECOND: f64 = 60.0;
/// How many steps before its fist touches a hard hit is shown from: 0.1
/// seconds, in which the fist comes in over about half a metre.
pub const FROM_BEFORE: f64 = 6.0;
/// How many steps after its landing's a punch may still turn out hard: its
/// blow is over by then.
const JUDGED_WITHIN: u64 = 2;
/// How long the fight takes to change its speed, in seconds of the player's
/// time to all but a third of the way: into slow motion, and faster again.
const SLOWS_IN: f64 = 0.035;
const QUICKENS_IN: f64 = 0.10;

/// What is being shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A fist or a foot touching: the picture holds.
    Touch,
    /// A hard hit on a head.
    Hard,
    /// A hit that knocked a fighter out.
    Out,
    /// A hard kick to a body, which folds him over it.
    Kick,
}

/// What of a fighter a hit struck, where the camera pushes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Head,
    Body,
}

/// How a moment goes from the touch on, in seconds of the player's time, and
/// how far the camera pushes in.
struct Course {
    /// How long the picture stands still on the touch.
    still: f64,
    /// How fast the fight runs then, and for how long.
    speed: f64,
    slow: f64,
    /// How fast it runs after that while the legs of a fighter dazed or knocked
    /// out give way, and for how long.
    legs: f64,
    give: f64,
    /// How long it takes to get back to its own speed.
    back: f64,
    push: f64,
}

impl Kind {
    fn course(self) -> Course {
        match self {
            // Its length is the punch's own (`Shown::holds`).
            Kind::Touch => Course {
                still: 0.0,
                speed: 0.06,
                slow: 0.0,
                legs: 1.0,
                give: 0.0,
                back: 0.0,
                push: 0.0,
            },
            Kind::Hard => Course {
                still: 0.09,
                speed: 0.13,
                slow: 1.1,
                legs: 0.32,
                give: 1.2,
                back: 0.55,
                push: 1.0,
            },
            Kind::Out => Course {
                still: 0.13,
                speed: 0.09,
                slow: 1.8,
                legs: 0.28,
                give: 1.5,
                back: 0.6,
                push: 1.0,
            },
            // He folds over it at once, and his legs go half a second of the
            // fight later: it runs 0.64 seconds of it until the end of `give`.
            Kind::Kick => Course {
                still: 0.09,
                speed: 0.13,
                slow: 0.8,
                legs: 0.36,
                give: 1.5,
                back: 0.55,
                push: 1.0,
            },
        }
    }
}

/// How much longer the slow part goes on once a dazed fighter is down, in
/// seconds: he counts as down on his knees, and the rest of him follows.
const DOWN_SECONDS: f64 = 0.7;

/// How far the camera is in as the picture cuts to a hard hit, how long it
/// takes to go all the way in from its own place, and how long to draw back
/// after the slow part, in seconds.
const CUT_IN: f64 = 0.62;
const PUSH_IN_SECONDS: f64 = 1.4;
const PUSH_OUT_SECONDS: f64 = 0.55;

/// A punch that has just turned out a hard hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub by: usize,
    pub on: usize,
    pub place: Place,
    /// When its fist or foot touched, in steps of the fight.
    pub touched: f64,
    pub out: bool,
}

/// A punch or a kick that landed clean: in which step, when in it, whose, on
/// what, and how long the picture holds for a punch.
#[derive(Clone, Copy, Debug)]
struct Landing {
    step: u64,
    touched: f64,
    by: usize,
    place: Place,
    kick: bool,
    holds: f64,
}

impl Landing {
    /// What a kick has driven into the belly or the chest it landed on so far,
    /// in joules.
    fn driven(&self, world: &rp::World) -> f64 {
        let kick = world.fighter_doing(self.by).and_then(|doing| doing.kick);
        kick.map_or(0.0, |kick| kick.hit)
    }

    /// Whether it has turned out a hard hit on `on` by now, and one so hard
    /// that it is shown however soon after the last.
    fn hard(&self, world: &rp::World, on: usize) -> (bool, bool) {
        let (is, hard, hardest) = match self.place {
            Place::Head => (world.head_blow_so_far(on), HARD, HARDEST),
            Place::Body if self.kick => (self.driven(world), HARD_KICK, HARDEST_KICK),
            Place::Body => return (false, false),
        };
        (is >= hard, is >= hardest)
    }

    /// How long the picture holds on its touch, in seconds: for a punch the
    /// longer the faster it landed, for a kick to the body the more it drives
    /// in.
    fn held(&self, world: &rp::World) -> f64 {
        if self.kick && self.place == Place::Body {
            // (From the lightest that hurts, which counts.)
            let felt = crate::bout::COUNTING_KICK;
            let share = (self.driven(world) - felt) / (HARD_KICK - felt);
            return HOLD_SECONDS * share.clamp(0.0, 1.0);
        }
        self.holds
    }
}

#[derive(Clone, Copy, Debug)]
struct Shown {
    kind: Kind,
    /// When the fist of a hard hit touches, in steps of the fight, while the
    /// screen has not come to it.
    touches: Option<f64>,
    /// Seconds of the player's time since the touch, or since it began where
    /// there is none, and how long a `Kind::Touch` holds.
    since: f64,
    holds: f64,
    /// How long the legs' part lasts, none for a hit he takes standing.
    give: f64,
}

/// The moment being shown, if any, and what the last steps held.
#[derive(Clone, Debug)]
pub struct Impact {
    shown: Option<Shown>,
    /// How fast the fight runs now.
    speed: f64,
    /// How far the camera has pushed in, drawing back once its moment is over,
    /// on whom, and on what of him.
    push: f64,
    on: usize,
    place: Place,
    /// Seconds since the last slow motion ended.
    rested: f64,
    /// The last punch that landed on each fighter, while its blow passes; how
    /// often each has been dazed; and whether each was down and out after the
    /// last step.
    landings: [Option<Landing>; 2],
    dazed: [u32; 2],
    down: [bool; 2],
    out: [bool; 2],
}

impl Default for Impact {
    fn default() -> Impact {
        Impact {
            shown: None,
            speed: 1.0,
            push: 0.0,
            on: LEFT,
            place: Place::Head,
            rested: REST_SECONDS,
            landings: [None; 2],
            dazed: [0; 2],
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

/// `speed` on its way to `wanted` after `seconds`: quickly down, more slowly
/// up, by even shares of how many times slower the fight runs, as the eye
/// takes it.
fn eased(speed: f64, wanted: f64, seconds: f64) -> f64 {
    let settles = if wanted < speed {
        SLOWS_IN
    } else {
        QUICKENS_IN
    };
    speed * (wanted / speed).powf(1.0 - (-seconds / settles).exp())
}

impl Impact {
    /// Takes in what the world's last step held, the fight's `step`th: a punch
    /// that landed, a fighter dazed, knocked out, or going down; and says when a
    /// punch has just turned out a hard hit that is worth showing.
    pub fn watch(&mut self, world: &rp::World, step: u64) -> Option<Hit> {
        for punch in world.landed_punches() {
            // (A kick is judged by what it drives in, whatever its foot touched first.)
            let kick = punch.kind == rp::PunchKind::Kick;
            if kick || crate::bout::clean(punch.struck) {
                let fast = (punch.speed - HOLD_FROM) / (HOLD_TO - HOLD_FROM);
                let place = if punch.struck == rp::Struck::Head {
                    Place::Head
                } else {
                    Place::Body
                };
                self.landings[punch.on] = Some(Landing {
                    step,
                    touched: step as f64 - 1.0 + punch.at,
                    by: punch.by,
                    place,
                    kick,
                    holds: HOLD_SECONDS * fast.clamp(0.0, 1.0),
                });
            }
        }
        let mut hit = None;
        for on in [LEFT, RIGHT] {
            let was = (self.dazed[on], self.down[on], self.out[on]);
            self.note(world, on);
            let went_out = self.out[on] && !was.2;
            let landing = self.landings[on];
            if let Some(landing) = landing {
                let (hard, hardest) = landing.hard(world, on);
                let rested = self.rested >= REST_SECONDS || hardest;
                let out = went_out && landing.place == Place::Head;
                if !self.slowed() && (out || hard && rested) {
                    self.landings[on] = None;
                    hit = Some(Hit {
                        by: landing.by,
                        on,
                        place: landing.place,
                        touched: landing.touched,
                        out,
                    });
                    continue;
                }
            }
            let mine = self.on == on;
            let slowed = self.shown.as_mut();
            match slowed.filter(|shown| mine && shown.kind != Kind::Touch) {
                // The hard hit being shown knocks him out, or dazes him, and
                // his legs give way under him.
                Some(shown) if went_out => shown.go_out(),
                Some(shown) if shown.kind == Kind::Out => {}
                Some(shown) => {
                    if self.dazed[on] > was.0 {
                        shown.give = shown.kind.course().give;
                    }
                    if self.down[on] && !was.1 {
                        shown.went_down();
                    }
                }
                None if went_out => self.begin(Kind::Out, on, Place::Head, 0.0),
                None => {
                    // Not hard so far, a step after it landed: the picture
                    // holds on its touch.
                    let landed = landing.filter(|landing| step == landing.step + 1);
                    let holds = landed.map_or(0.0, |landing| landing.held(world));
                    if let Some(landing) = landed.filter(|_| holds > 0.0) {
                        if self.shown.is_none() {
                            self.begin(Kind::Touch, on, landing.place, holds);
                        }
                    }
                }
            }
            if landing.is_some_and(|landing| step >= landing.step + JUDGED_WITHIN) {
                self.landings[on] = None;
            }
        }
        hit
    }

    /// Begins to show `hit`, from before its fist touches if the fight could go
    /// back there.
    pub fn show(&mut self, hit: &Hit, from_before: bool) {
        let kind = match hit.place {
            _ if hit.out => Kind::Out,
            Place::Head => Kind::Hard,
            Place::Body => Kind::Kick,
        };
        self.begin(kind, hit.on, hit.place, 0.0);
        if let Some(shown) = self.shown.as_mut().filter(|_| from_before) {
            shown.touches = Some(hit.touched);
            self.push = CUT_IN;
        }
        self.speed = 1.0;
    }

    /// The fight went back to `world`, as it was before.
    pub fn go_back(&mut self, world: &rp::World) {
        self.landings = [None; 2];
        for fighter in [LEFT, RIGHT] {
            self.note(world, fighter);
        }
    }

    /// Notes how `fighter` is in `world`.
    fn note(&mut self, world: &rp::World, fighter: usize) {
        self.dazed[fighter] = world.rocked(fighter).0;
        self.down[fighter] = world.fighter_fallen(fighter);
        self.out[fighter] = world.knocked_out(fighter);
    }

    /// Whether a hard hit would be shown from before it if one came soon.
    pub fn ready(&self) -> bool {
        !self.slowed()
    }

    fn begin(&mut self, kind: Kind, on: usize, place: Place, holds: f64) {
        self.shown = Some(Shown {
            kind,
            touches: None,
            since: 0.0,
            holds,
            give: match kind {
                Kind::Out | Kind::Kick => kind.course().give,
                Kind::Hard | Kind::Touch => 0.0,
            },
        });
        (self.on, self.place) = (on, place);
    }

    /// Lets a frame of `seconds` of the player's time pass, the screen having
    /// shown the fight at `now`, in its steps, and says how fast the fight
    /// runs in it: 1 at its own speed.
    pub fn pass(&mut self, seconds: f64, now: f64) -> f64 {
        self.rested += seconds;
        let Some(shown) = &mut self.shown else {
            self.speed = 1.0;
            self.push = (self.push - seconds / PUSH_OUT_SECONDS).max(0.0);
            return 1.0;
        };
        let course = shown.kind.course();
        if let Some(touches) = shown.touches {
            // The fist is on its way.
            self.push = (self.push + seconds / PUSH_IN_SECONDS).min(course.push);
            self.speed = eased(self.speed, course.speed, seconds);
            let left = touches - now;
            if seconds * self.speed * STEPS_A_SECOND < left {
                return self.speed;
            }
            // This frame shows the touch itself, and the picture stands still
            // on it.
            shown.touches = None;
            return (left / (seconds * STEPS_A_SECOND).max(1.0e-9)).clamp(0.0, self.speed);
        }
        // A moment's parts, one after another.
        let since = shown.since;
        shown.since += seconds;
        let slow = course.still + course.slow + shown.holds;
        let given = slow + shown.give;
        self.push = if since < slow && course.push > 0.0 {
            (self.push + seconds / PUSH_IN_SECONDS).min(course.push)
        } else {
            (self.push - seconds / PUSH_OUT_SECONDS).max(0.0)
        };
        let speed = if since < course.still {
            0.0
        } else if shown.kind == Kind::Touch {
            course.speed
        } else if since < slow {
            eased(self.speed, course.speed, seconds)
        } else if since < given {
            eased(self.speed, course.legs, seconds)
        } else {
            let last = if shown.give > 0.0 {
                course.legs
            } else {
                course.speed
            };
            last.powf(1.0 - smooth((since - given) / course.back.max(1.0e-9)))
        };
        if speed > 0.0 {
            self.speed = speed;
        }
        if shown.since >= given + course.back {
            if shown.kind != Kind::Touch {
                self.rested = 0.0;
            }
            self.shown = None;
        }
        speed
    }

    /// How far the camera has pushed in, from 0 to 1, on whom, and on what of
    /// him.
    pub fn push(&self) -> (f64, usize, Place) {
        (smooth(self.push), self.on, self.place)
    }

    /// What is being shown now, if anything.
    pub fn showing(&self) -> Option<Kind> {
        self.shown.map(|shown| shown.kind)
    }

    /// What is being shown now, once its fist has touched.
    pub fn struck(&self) -> Option<Kind> {
        self.shown
            .filter(|shown| shown.touches.is_none())
            .map(|shown| shown.kind)
    }

    /// When the fist of the hard hit being shown touches, in steps of the
    /// fight, while the screen has not come to it.
    #[cfg(test)]
    pub fn touches(&self) -> Option<f64> {
        self.shown.and_then(|shown| shown.touches)
    }

    /// Whether the fight is in slow motion now: more than a fist's touch.
    pub fn slowed(&self) -> bool {
        self.showing().is_some_and(|kind| kind != Kind::Touch)
    }
}

impl Shown {
    /// The hit turns out to knock him out.
    fn go_out(&mut self) {
        self.kind = Kind::Out;
        self.give = self.kind.course().give;
    }

    /// He is down: the legs' part lasts `DOWN_SECONDS` longer from now, and no
    /// more, unless it is over already.
    fn went_down(&mut self) {
        let course = self.kind.course();
        let slow = course.still + course.slow;
        if self.since < slow + self.give {
            self.give = (self.since - slow).max(0.0) + DOWN_SECONDS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    /// A moment played frame by frame until it is over: how fast the fight ran
    /// in each frame, how far the camera was in after it, and in which frame
    /// the screen came to the touch, for a hit shown from before it.
    fn play(kind: Kind, from_before: bool) -> (Vec<f64>, Vec<f64>, Option<usize>) {
        let mut impact = Impact::default();
        let hit = Hit {
            by: LEFT,
            on: RIGHT,
            place: if kind == Kind::Kick {
                Place::Body
            } else {
                Place::Head
            },
            touched: 100.4,
            out: kind == Kind::Out,
        };
        let mut now = hit.touched;
        if matches!(kind, Kind::Hard | Kind::Out | Kind::Kick) {
            impact.show(&hit, from_before);
            now -= if from_before { FROM_BEFORE } else { 0.0 };
        } else {
            impact.begin(kind, RIGHT, Place::Head, 0.05);
        }
        let (mut speeds, mut pushes, mut touch) = (Vec::new(), Vec::new(), None);
        while impact.showing().is_some() {
            let coming = impact.struck().is_none();
            speeds.push(impact.pass(FRAME, now));
            now += speeds.last().unwrap() * FRAME * STEPS_A_SECOND;
            pushes.push(impact.push().0);
            if coming && impact.struck().is_some() {
                assert!((now - hit.touched).abs() < 1.0e-9, "it stopped at {now}");
                touch = Some(speeds.len());
            }
            assert!(speeds.len() < 600, "{kind:?} never ends");
        }
        (speeds, pushes, touch)
    }

    /// A hard hit is seen coming for half a second or more in slow motion, the
    /// picture stands still on its touch, and the head goes back slowly for a
    /// second; a knockout's is slower and longer still, and gives the fall time
    /// too, as a hard kick's does.
    #[test]
    fn a_hard_hit_is_shown_slowly_from_before_its_touch() {
        for (kind, slowest, before, after) in [
            (Kind::Hard, 0.14, 0.5..0.9, 1.0..1.3),
            (Kind::Out, 0.10, 0.7..1.2, 1.6..2.1),
            (Kind::Kick, 0.14, 0.5..0.9, 0.7..1.0),
        ] {
            let (speeds, _, touch) = play(kind, true);
            let touch = touch.expect("it never came to the touch");
            let seconds = |frames: usize| frames as f64 * FRAME;
            assert!(before.contains(&seconds(touch)), "{kind:?}: {touch} before");
            assert_eq!(speeds[touch], 0.0, "{kind:?} does not stop on the touch");
            let slow = speeds[touch..]
                .iter()
                .filter(|&&speed| speed > 0.0 && speed < slowest)
                .count();
            assert!(after.contains(&seconds(slow)), "{kind:?}: {slow} after");
        }
    }

    /// Every moment gives the fight back at its own speed, smoothly, and none
    /// keeps the player waiting: a hard hit three seconds at the most, a hard
    /// kick, which may take his legs, four, and a knockout six.
    #[test]
    fn a_moment_gives_the_fight_back() {
        for (kind, most) in [
            (Kind::Touch, 0.1),
            (Kind::Hard, 3.0),
            (Kind::Kick, 4.0),
            (Kind::Out, 6.0),
        ] {
            let (speeds, ..) = play(kind, true);
            let lasts = speeds.len() as f64 * FRAME;
            assert!(lasts <= most, "{kind:?} takes {lasts:.2} s");
            if kind != Kind::Touch {
                assert!(speeds[speeds.len() - 1] > 0.9, "{kind:?} ends slow");
                let jump = speeds
                    .windows(2)
                    .map(|pair| pair[1] - pair[0])
                    .fold(0.0, f64::max);
                assert!(jump < 0.2, "{kind:?} jumps faster by {jump:.2}");
            }
        }
    }

    /// A hit that dazes him stays half slow while his legs give way, longer if
    /// he goes down at the end of it, and never for good.
    #[test]
    fn a_dazing_hit_shows_his_legs_give_way() {
        let lasts = |down_after: Option<f64>| {
            let mut impact = Impact::default();
            impact.begin(Kind::Hard, RIGHT, Place::Head, 0.0);
            impact.shown.as_mut().unwrap().give = Kind::Hard.course().give;
            let (mut frames, mut legs) = (0, 0);
            while let Some(shown) = &mut impact.shown {
                if down_after.is_some_and(|after| (shown.since - after).abs() < 0.5 * FRAME) {
                    shown.went_down();
                }
                let speed = impact.pass(FRAME, 0.0);
                legs += u32::from((0.3..0.34).contains(&speed));
                frames += 1;
            }
            (f64::from(frames) * FRAME, f64::from(legs) * FRAME)
        };
        let (stands, legs) = lasts(None);
        assert!((0.8..1.3).contains(&legs), "his legs have {legs:.2} s");
        let (falls, legs) = lasts(Some(2.3));
        assert!(legs > 1.5, "with the fall his legs have {legs:.2} s");
        assert!(
            stands < 3.1 && (stands + 0.4..4.0).contains(&falls),
            "{falls:.2}"
        );
    }

    /// The camera is near at once as the picture cuts to a hard hit, comes all
    /// the way in, and is back in its own place soon after.
    #[test]
    fn the_camera_cuts_in_and_draws_back() {
        let (speeds, pushes, touch) = play(Kind::Hard, true);
        assert!(pushes[0] > 0.6, "it cuts to only {:.2}", pushes[0]);
        let touch = touch.unwrap();
        assert!(
            pushes[touch] > 0.9,
            "at the touch it is {:.2} in",
            pushes[touch]
        );
        assert!(pushes[speeds.len() - 1] < 0.1, "it is still in at the end");
    }
}
