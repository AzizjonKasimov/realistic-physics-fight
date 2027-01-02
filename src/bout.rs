//! A bout: three rounds of thirty seconds each, with five seconds between them,
//! the fighters back in their corners. Only its last bell ends it. A fighter
//! knocked down or out stops nothing: the engine's fighters get up on their
//! own (`rp::World::fighter_fallen`), and meanwhile the other may go on
//! punching, his punches counting as ever. (Until v0.27 a referee counted over
//! a fighter knocked down, ten seconds down ended the bout, and so did a third
//! knockdown. The user, 2026-12-29: "I really don't want to stop the fight when
//! a knockdown happens ... And I don't want to count 10 or 8 anymore.")
//!
//! When the last round ends, the fighter who landed more clean hits wins, as
//! Olympic boxing's computer scoring counted punches from 1992 to 2012: a punch
//! or a kick counts that lands on the head or the body, and lands hard. Amateur
//! boxing's rules count a blow only with the weight of the body or the
//! shoulder behind it, and the counting machine was dropped in 2013 for
//! rewarding light, quick touches; a hit landing slower than
//! `COUNTING_SPEED`, as a tired arm's may, does not count, nor does a kick
//! below the belt, a foul. Equal counts are a draw. What a hit struck, and how
//! fast, is the engine's to say (`rp::World::landed_punches`).
//!
//! A fight may also be free (`Stage::Free`): no clock and no winner. The
//! players who keep fighting once a bout is over fight so, and a player does
//! against a dummy from the start.

use realistic_physics as rp;

/// The slowest a clean hit may land and still count, in metres a second: low
/// enough that nearly every clean punch counts, and every kick. A fresh fighter's lands
/// at 6.6 to 7.9 m/s from within its reach (the engine's
/// `print_ai_punch_speeds`), but the game's first AI, walked in on a fighter
/// standing still, landed its crosses at 3.1 to 4.0 (2026-12-04), and counted
/// from 5.9 no fight of its could be won on points.
pub const COUNTING_SPEED: f64 = 3.0;
/// What a kick to the body must drive into the belly or the chest to count, in joules:
/// from there on it hurts him (the engine's `winded.rs`).
pub const COUNTING_KICK: f64 = 60.0;
/// How many steps after its first touch a kick to the body is judged, by where it has
/// driven in by then: 50 ms, in which a kick does nearly all it does. A foot is as long as
/// a belly is high: in one bout of 2027-01-01 three of five kicks touched the shorts
/// first, and two of those folded the other over his belly.
pub const JUDGED_AFTER: u32 = 3;

/// Says which blows are judged to have landed, and on what: a punch, and a kick to the
/// head, as they touch, and a kick to the body once it shows what it did.
#[derive(Clone, Debug, Default)]
pub struct Judge {
    /// Each fighter's kick that is still to be judged, and for how many steps more.
    kicks: [Option<(u32, rp::LandedPunch)>; 2],
    judged: Vec<rp::LandedPunch>,
}

impl Judge {
    /// Takes in the world's last step.
    pub fn watch(&mut self, world: &rp::World) {
        self.judged.clear();
        for by in 0..2 {
            let Some((left, mut kick)) = self.kicks[by].take() else {
                continue;
            };
            let did = world.fighter_doing(by).and_then(|doing| doing.kick);
            let Some(did) = did else {
                continue;
            };
            if left > 0 {
                self.kicks[by] = Some((left - 1, kick));
            } else if did.hit >= COUNTING_KICK || did.low > did.hit {
                kick.struck = if did.low > did.hit {
                    rp::Struck::Low
                } else {
                    rp::Struck::Body
                };
                self.judged.push(kick);
            }
        }
        for blow in world.landed_punches() {
            let waits = blow.kind == rp::PunchKind::Kick && blow.struck != rp::Struck::Head;
            match self.kicks.get_mut(blow.by).filter(|_| waits) {
                Some(kick) => *kick = Some((JUDGED_AFTER - 1, *blow)),
                None => self.judged.push(*blow),
            }
        }
    }

    /// What was judged to have landed at the last step.
    pub fn landed(&self) -> &[rp::LandedPunch] {
        &self.judged
    }
}

/// How many seconds after a clean hit lands a fighter going down counts as
/// knocked down by it, rather than slipping: a knocked-out fighter is on the
/// floor within about a second, as one is whose legs a hard kick to the body
/// takes, and one pushed off its feet by a punch sooner.
const KNOCKED_DOWN_SECONDS: f64 = 2.0;

/// How long a bout is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub rounds: u32,
    /// How long a round lasts, and the rest between two, in seconds.
    pub round_seconds: f64,
    pub break_seconds: f64,
}

impl Default for Rules {
    /// Three rounds of thirty seconds. They were a minute long while a referee
    /// stopped the fight for his counts; now that nothing stops it, "1 minute per
    /// each round is too long" (the user, 2026-12-29). And five seconds between two, ten
    /// until 2027-01-02: "Let's wait just maximum 5 seconds. 10 seconds feels too much."
    fn default() -> Rules {
        Rules {
            rounds: 3,
            round_seconds: 30.0,
            break_seconds: 5.0,
        }
    }
}

/// Where a bout stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Round `n`, counted from 1, under way.
    Round(u32),
    /// The rest after round `n`.
    Break(u32),
    /// Over, and how it ended.
    Over(Outcome),
    /// A free fight, with no rounds and no end.
    Free,
}

/// How a bout ended, at its last bell: the fighter with more clean hits won, or
/// none, a draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub winner: Option<usize>,
}

/// Something a step of a bout marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bell {
    RoundOver(u32),
    RoundBegins(u32),
    BoutOver,
    /// A fighter was knocked down: the fight goes on.
    Knockdown(usize),
}

/// A bout under way.
#[derive(Clone, Debug, PartialEq)]
pub struct Bout {
    pub rules: Rules,
    stage: Stage,
    /// Seconds left in the round or the rest, and seconds since the bout
    /// ended once it has.
    clock: f64,
    /// Clean hits each fighter landed in each round, the left fighter's first.
    clean: Vec<[u32; 2]>,
    /// How often each fighter has been knocked down so far.
    knockdowns: [u32; 2],
    /// Seconds since a clean hit last landed on each fighter.
    hit: [Option<f64>; 2],
    /// Whether each fighter was down on the last step.
    was_down: [bool; 2],
}

impl Bout {
    pub fn new(rules: Rules) -> Bout {
        Bout {
            rules,
            stage: Stage::Round(1),
            clock: rules.round_seconds,
            clean: vec![[0; 2]],
            knockdowns: [0; 2],
            hit: [None; 2],
            was_down: [false; 2],
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Goes on as a free fight, with no clock and no winner, the clean hits
    /// counted afresh.
    pub fn go_free(&mut self) {
        *self = Bout {
            stage: Stage::Free,
            clock: 0.0,
            // A fighter still lying where the bout left it does not go down
            // again as the free fight begins.
            was_down: [true; 2],
            ..Bout::new(self.rules)
        };
    }

    /// Whether it is a free fight.
    pub fn free(&self) -> bool {
        self.stage == Stage::Free
    }

    /// How it ended, and how many seconds ago, once it has.
    pub fn outcome(&self) -> Option<(Outcome, f64)> {
        match self.stage {
            Stage::Over(outcome) => Some((outcome, self.clock)),
            _ => None,
        }
    }

    /// How often each fighter has been knocked down so far.
    pub fn knockdowns(&self) -> [u32; 2] {
        self.knockdowns
    }

    /// The round under way, or the last one fought.
    pub fn round(&self) -> u32 {
        match self.stage {
            Stage::Round(round) | Stage::Break(round) => round,
            Stage::Over(_) | Stage::Free => self.clean.len() as u32,
        }
    }

    /// Seconds left in the round or the rest under way; none once over, and
    /// none in a free fight.
    pub fn seconds_left(&self) -> Option<f64> {
        match self.stage {
            Stage::Over(_) | Stage::Free => None,
            _ => Some(self.clock.max(0.0)),
        }
    }

    /// Clean hits each fighter has landed in the whole bout.
    pub fn clean(&self) -> [u32; 2] {
        self.clean
            .iter()
            .fold([0; 2], |sum, round| [sum[0] + round[0], sum[1] + round[1]])
    }

    /// Clean hits each fighter landed in round `round`.
    pub fn clean_in(&self, round: u32) -> [u32; 2] {
        self.clean
            .get(round.saturating_sub(1) as usize)
            .copied()
            .unwrap_or_default()
    }

    /// Lets `dt` seconds of the bout pass, the punches and kicks `landed` this
    /// step counted while a round or a free fight is under way, whether the one
    /// they struck stands or is `down`, as the engine has it: what the bell
    /// marks, or a fighter knocked down, if anything.
    pub fn tick(&mut self, dt: f64, landed: &[rp::LandedPunch], down: [bool; 2]) -> Option<Bell> {
        if let Stage::Over(_) = self.stage {
            self.clock += dt;
            return None;
        }
        for since in self.hit.iter_mut().flatten() {
            *since += dt;
        }
        for punch in landed.iter().filter(|punch| clean(punch.struck)) {
            if let Some(since) = self.hit.get_mut(punch.on) {
                *since = Some(0.0);
            }
            if !counts(punch) {
                continue;
            }
            if let (Stage::Round(_) | Stage::Free, Some(tally)) =
                (self.stage, self.clean.last_mut())
            {
                if let Some(count) = tally.get_mut(punch.by) {
                    *count += 1;
                }
            }
        }
        // A fighter going down just after a clean hit landed on it is knocked
        // down; with none, it slipped.
        let knocked_down = (0..2).find(|&fighter| {
            down[fighter]
                && !self.was_down[fighter]
                && self.hit[fighter].is_some_and(|since| since <= KNOCKED_DOWN_SECONDS)
        });
        self.was_down = down;
        if let Some(fighter) = knocked_down {
            self.knockdowns[fighter] += 1;
        }
        self.ring(dt).or(knocked_down.map(Bell::Knockdown))
    }

    /// Lets `dt` seconds pass on the clock of a round or a rest: the bell, if
    /// it rings.
    fn ring(&mut self, dt: f64) -> Option<Bell> {
        if self.free() {
            return None;
        }
        self.clock -= dt;
        if self.clock > 0.0 {
            return None;
        }
        match self.stage {
            Stage::Round(round) if round >= self.rules.rounds => {
                let [left, right] = self.clean();
                let winner = match left.cmp(&right) {
                    std::cmp::Ordering::Greater => Some(0),
                    std::cmp::Ordering::Less => Some(1),
                    std::cmp::Ordering::Equal => None,
                };
                self.stage = Stage::Over(Outcome { winner });
                self.clock = 0.0;
                Some(Bell::BoutOver)
            }
            // What the step ran past the bell goes on into what follows it, so
            // that the bells keep time over a whole bout.
            Stage::Round(round) => {
                self.stage = Stage::Break(round);
                self.clock += self.rules.break_seconds;
                Some(Bell::RoundOver(round))
            }
            Stage::Break(round) => {
                self.stage = Stage::Round(round + 1);
                self.clock += self.rules.round_seconds;
                self.clean.push([0; 2]);
                Some(Bell::RoundBegins(round + 1))
            }
            Stage::Over(_) | Stage::Free => None,
        }
    }
}

/// Whether a punch or a kick that struck `struck` landed clean: on the head or
/// the body, not below the belt nor on a leg.
pub fn clean(struck: rp::Struck) -> bool {
    matches!(struck, rp::Struck::Head | rp::Struck::Body)
}

/// Whether a landed punch or kick counts toward the decision: clean, and hard,
/// its fist or foot landing at `COUNTING_SPEED` or faster.
pub fn counts(punch: &rp::LandedPunch) -> bool {
    clean(punch.struck) && punch.speed >= COUNTING_SPEED
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 60.0;

    fn punch(by: usize, struck: rp::Struck) -> rp::LandedPunch {
        rp::LandedPunch {
            by,
            kind: rp::PunchKind::Jab,
            on: 1 - by,
            struck,
            speed: 8.0,
            weight: 3.0,
            at: 0.5,
        }
    }

    /// Plays `seconds` of `bout`, the punches `landed` landing on the first
    /// step: every bell it rang, with the step it rang on.
    fn play(bout: &mut Bout, seconds: f64, landed: &[rp::LandedPunch]) -> Vec<(usize, Bell)> {
        let mut bells = Vec::new();
        for step in 0..(seconds / DT).round() as usize {
            let now: &[rp::LandedPunch] = if step == 0 { landed } else { &[] };
            if let Some(bell) = bout.tick(DT, now, [false; 2]) {
                bells.push((step, bell));
            }
        }
        bells
    }

    /// Three rounds of thirty seconds with five between, then a decision for the
    /// fighter who landed more clean punches: a punch on a leg does
    /// not count.
    #[test]
    fn three_rounds_then_a_decision_on_clean_punches() {
        let mut bout = Bout::new(Rules::default());
        let first = [
            punch(0, rp::Struck::Head),
            punch(0, rp::Struck::Leg),
            punch(1, rp::Struck::Body),
            punch(1, rp::Struck::Head),
        ];
        // A step either way: the clock counts down a sixtieth at a time.
        let near = |step: usize, wanted: usize| step.abs_diff(wanted) <= 1;
        let bells = play(&mut bout, 35.5, &first);
        assert!(
            matches!(bells[..], [(over, Bell::RoundOver(1)), (begins, Bell::RoundBegins(2))]
                if near(over, 1799) && near(begins, 2099)),
            "{bells:?}"
        );
        assert_eq!(bout.clean_in(1), [1, 2]);
        play(
            &mut bout,
            35.0,
            &[punch(0, rp::Struck::Head), punch(0, rp::Struck::Body)],
        );
        assert_eq!(bout.clean(), [3, 2]);
        assert_eq!(bout.stage(), Stage::Round(3));
        let bells = play(&mut bout, 31.0, &[]);
        assert!(
            matches!(bells[..], [(over, Bell::BoutOver)] if near(over, 1769)),
            "{bells:?}"
        );
        assert_eq!(
            bout.outcome().map(|(outcome, _)| outcome),
            Some(Outcome { winner: Some(0) })
        );
    }

    /// A kick to the body or the head counts as a punch does, and one below the
    /// belt does not.
    #[test]
    fn a_kick_counts_but_not_below_the_belt() {
        let mut bout = Bout::new(Rules::default());
        let kick = |by: usize, struck: rp::Struck| rp::LandedPunch {
            kind: rp::PunchKind::Kick,
            speed: 14.0,
            ..punch(by, struck)
        };
        let landed = [
            kick(0, rp::Struck::Body),
            kick(0, rp::Struck::Head),
            kick(1, rp::Struck::Low),
            kick(1, rp::Struck::Leg),
        ];
        play(&mut bout, 1.0, &landed);
        assert_eq!(bout.clean(), [2, 0]);
    }

    /// A clean punch landing slower than `COUNTING_SPEED` does not count; it
    /// still makes a fall just after it a knockdown.
    #[test]
    fn a_slow_punch_does_not_count() {
        let mut bout = Bout::new(Rules::default());
        let mut slow = punch(0, rp::Struck::Head);
        slow.speed = COUNTING_SPEED - 0.5;
        play(&mut bout, 1.0, &[slow, punch(1, rp::Struck::Head)]);
        assert_eq!(bout.clean(), [0, 1]);
        let mut slow = punch(1, rp::Struck::Head);
        slow.speed = COUNTING_SPEED - 0.5;
        let bells = (0..3)
            .filter_map(|step| {
                let landed = if step == 0 { vec![slow] } else { vec![] };
                bout.tick(DT, &landed, [step > 0, false])
            })
            .collect::<Vec<_>>();
        assert_eq!(bells, [Bell::Knockdown(0)]);
    }

    /// Nothing counts during the rest between rounds, and equal counts at
    /// the end are a draw.
    #[test]
    fn the_rest_counts_nothing_and_equal_counts_draw() {
        let rules = Rules {
            rounds: 2,
            round_seconds: 2.0,
            break_seconds: 1.0,
        };
        let mut bout = Bout::new(rules);
        play(&mut bout, 2.1, &[punch(1, rp::Struck::Head)]);
        assert_eq!(bout.stage(), Stage::Break(1));
        play(&mut bout, 0.5, &[punch(1, rp::Struck::Head)]);
        assert_eq!(bout.clean(), [0, 1]);
        play(&mut bout, 0.5, &[]);
        assert_eq!(bout.stage(), Stage::Round(2));
        play(&mut bout, 1.0, &[punch(0, rp::Struck::Body)]);
        play(&mut bout, 1.1, &[]);
        assert_eq!(
            bout.outcome().map(|(outcome, _)| outcome),
            Some(Outcome { winner: None })
        );
    }

    /// Plays `seconds` of `bout` with each fighter `down` or not, a clean
    /// punch landing on `hit` first if any: every bell it rang, with the
    /// second it rang at.
    fn play_down(
        bout: &mut Bout,
        seconds: f64,
        hit: Option<usize>,
        down: [bool; 2],
    ) -> Vec<(f64, Bell)> {
        let mut bells = Vec::new();
        for step in 0..(seconds / DT).round() as usize {
            let landed: Vec<rp::LandedPunch> = hit
                .filter(|_| step == 0)
                .map(|on| punch(1 - on, rp::Struck::Head))
                .into_iter()
                .collect();
            if let Some(bell) = bout.tick(DT, &landed, down) {
                bells.push((step as f64 * DT, bell));
            }
        }
        bells
    }

    /// A fighter knocked down stops nothing: the knockdown is marked once and
    /// counted against it, the clock runs on however long it lies and however
    /// often it goes down, and a punch landing on it there counts as any other.
    #[test]
    fn a_knockdown_stops_nothing() {
        let mut bout = Bout::new(Rules {
            round_seconds: 60.0,
            ..Rules::default()
        });
        play_down(&mut bout, 5.0, None, [false; 2]);
        for knocked in 1..=5 {
            // Down for eleven seconds, hit once more there.
            let bells = play_down(&mut bout, 1.0, Some(1), [false, true]);
            assert_eq!(bells, [(0.0, Bell::Knockdown(1))]);
            assert_eq!(play_down(&mut bout, 9.0, Some(1), [false, true]), []);
            assert_eq!(play_down(&mut bout, 0.5, None, [false; 2]), []);
            assert_eq!(bout.knockdowns(), [0, knocked]);
            assert_eq!(bout.clean(), [2 * knocked, 0]);
        }
        assert_eq!(bout.stage(), Stage::Round(1));
        let left = bout.seconds_left().unwrap();
        assert!((left - 2.5).abs() < 0.1, "{left:.2} s left of the round");
    }

    /// The bell rings on time over a fighter lying on the floor, a round's and
    /// the last one, which decides the bout on clean punches as ever, whoever
    /// is down.
    #[test]
    fn the_bell_waits_for_no_one() {
        let rules = Rules {
            rounds: 2,
            round_seconds: 20.0,
            break_seconds: 5.0,
        };
        let mut bout = Bout::new(rules);
        play_down(&mut bout, 1.0, Some(0), [false; 2]);
        play_down(&mut bout, 1.0, Some(0), [false; 2]);
        play_down(&mut bout, 13.0, None, [false; 2]);
        let near = |at: f64, wanted: f64| (at - wanted).abs() < 0.05;
        let bells = play_down(&mut bout, 11.0, Some(1), [false, true]);
        assert!(
            matches!(bells[..], [(0.0, Bell::Knockdown(1)), (over, Bell::RoundOver(1)), (begins, Bell::RoundBegins(2))]
                if near(over, 5.0) && near(begins, 10.0)),
            "{bells:?}"
        );
        let bells = play_down(&mut bout, 20.0, None, [false, true]);
        assert!(
            matches!(bells[..], [(over, Bell::BoutOver)] if near(over, 19.0)),
            "{bells:?}"
        );
        assert_eq!(bout.clean(), [1, 2]);
        assert_eq!(
            bout.outcome().map(|(outcome, _)| outcome),
            Some(Outcome { winner: Some(1) })
        );
    }

    /// A fighter going down with no punch landing on it slipped: that is no
    /// knockdown.
    #[test]
    fn a_fall_with_no_punch_is_a_slip() {
        let mut bout = Bout::new(Rules::default());
        play_down(&mut bout, 1.0, Some(1), [false; 2]);
        // A punch long before does not make it a knockdown.
        play_down(&mut bout, 3.0, None, [false; 2]);
        let bells = play_down(&mut bout, 6.0, None, [false, true]);
        assert!(bells.is_empty(), "{bells:?}");
        assert_eq!(bout.knockdowns(), [0, 0]);
        play_down(&mut bout, 1.0, None, [false; 2]);
        assert_eq!(bout.stage(), Stage::Round(1));
    }

    /// A free fight has no clock and no end: its punches are counted from
    /// nothing, a knockdown is marked, and one that lay there as it began was
    /// not knocked down again.
    #[test]
    fn a_free_fight_has_no_clock_and_no_end() {
        let rules = Rules {
            rounds: 1,
            round_seconds: 2.0,
            break_seconds: 1.0,
        };
        let mut bout = Bout::new(rules);
        play_down(&mut bout, 2.1, Some(1), [false, true]);
        assert!(bout.outcome().is_some(), "the last bell ends a bout");
        bout.go_free();
        assert!(bout.free() && bout.outcome().is_none());
        assert_eq!((bout.clean(), bout.seconds_left()), ([0, 0], None));
        assert_eq!(play_down(&mut bout, 1.0, None, [false, true]), []);
        for _ in 0..5 {
            play_down(&mut bout, 1.0, None, [false; 2]);
            let bells = play_down(&mut bout, 20.0, Some(1), [false, true]);
            assert_eq!(bells, [(0.0, Bell::Knockdown(1))]);
        }
        assert_eq!(play_down(&mut bout, 600.0, None, [false; 2]), []);
        assert!(bout.free());
        assert_eq!((bout.clean(), bout.knockdowns()), ([5, 0], [0, 5]));
    }
}
