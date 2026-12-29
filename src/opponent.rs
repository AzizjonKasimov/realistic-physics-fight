//! The computer opponent: it fights the right fighter while nobody plays it.
//!
//! It sees only what is on the screen, and a moment late, as a person would:
//! how far apart the fighters stand, what the other fighter is doing as the
//! engine shows it (`rp::World::fighter_doing`: a punch on its way, a step),
//! and which punches landed on it (`rp::World::landed_punches`). It never
//! reads the player's keys. A punch arrives in about a tenth of a second,
//! faster than anyone reacts (about a quarter of a second; boxers dodge by
//! reading the body before a punch sets off), so like a boxer it answers what
//! comes before one: as the other steps in it holds off, steps out, or meets
//! it with a jab. It holds off, makes room, or fires back after it is hit,
//! and holds off more the more the other has been punching. It counters while
//! the other's arm comes back, feints now and then, follows a fighter who
//! steps back out of reach, and makes room when crowded.
//!
//! Punching tires a fighter's arms (the engine's `fatigue.rs`), and it fights
//! as a boxer does with that: it paces itself, waiting longer between its
//! punches and countering less the more tired it is; against a fresh fighter
//! throwing punch after punch it makes room out of reach, or holds off where
//! there is none, and lets the other punch itself out, as boxers make a
//! swarmer miss; and it goes after a fighter whose bar shows it tired,
//! punching and countering more, and stepping in on a tired fighter's
//! flurry to pick its punches. It counters a flurry now and then, not every
//! punch of it, which tired it as much as the fighter flurrying. Its levels
//! differ in how often they do.
//!
//! It is built as simple fighting-game opponents are: a few rules, each
//! picking a move at random by weights, everything it reacts to seen
//! through a delay drawn afresh for each thing it notices (Shadow Fight 3's
//! bots pause before each choice; Street Fighter 6's opponent is made to
//! fumble as a person does). Its mistakes are those a person makes: it
//! notices late or not at all, and picks the wrong answer. Its three levels
//! differ in how late it sees, how often it notices, and how often it
//! picks well, so it can be beaten.
//!
//! Who he is shapes all of that (`style.rs`): one crowds the player, one hits
//! and is gone, one waits for the player's punch, and so on. Hurt, some get
//! angry and some careful, for some seconds; and any of them, behind on
//! punches as the last round runs out, goes all in, as the score and the
//! clock on the screen tell him to.
//!
//! He goes on fighting a player who is down, as the player may him (the user,
//! 2026-12-29). Fists do not reach a head near the floor (`LOW_HEAD`): over it
//! he waits where he stands, and punches as it comes up.
//!
//! A fourth level is no opponent at all: the dummy only stands there, for a
//! player who wants to punch as much as they like (the user's wish,
//! 2026-12-22). It gets up when it is knocked down, and does nothing else.

use std::collections::VecDeque;

use realistic_physics as rp;

use crate::controls::Act;
use crate::style::{self, Style, Temper};

/// How hard the opponent is to beat, chosen before a fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Normal,
    Hard,
    /// It only stands there and never fights back.
    Dummy,
}

impl Level {
    /// Every level, in the order the page numbers them.
    pub const ALL: [Level; 4] = [Level::Easy, Level::Normal, Level::Hard, Level::Dummy];
    /// The levels that fight back.
    #[cfg(test)]
    pub const FIGHTING: [Level; 3] = [Level::Easy, Level::Normal, Level::Hard];

    /// The name the page and the screen show it by.
    pub fn name(self) -> &'static str {
        match self {
            Level::Easy => "easy",
            Level::Normal => "normal",
            Level::Hard => "hard",
            Level::Dummy => "dummy",
        }
    }

    /// The level after it, back to the first after the last: what the
    /// level button switches to.
    pub fn next(self) -> Level {
        match self {
            Level::Easy => Level::Normal,
            Level::Normal => Level::Hard,
            Level::Hard => Level::Dummy,
            Level::Dummy => Level::Easy,
        }
    }

    /// The level at `index` in [`Level::ALL`], as the page says it, if
    /// there is one.
    pub fn from_index(index: usize) -> Option<Level> {
        Level::ALL.get(index).copied()
    }

    /// How a fighter of this level fights. The dummy never does
    /// (`Opponent::tick`), so its own are never used.
    fn traits(self) -> Traits {
        match self {
            Level::Easy | Level::Dummy => Traits {
                reaction: (0.30, 0.45),
                notice: 0.55,
                read_step: 0.45,
                counter: 0.30,
                hold_off: 0.35,
                idle: 0.12,
                attack_gap: (1.0, 2.2),
                combo: 0.10,
                counter_gap: (1.6, 3.0),
                outlast: 0.15,
                press: 0.25,
            },
            Level::Normal => Traits {
                reaction: (0.20, 0.32),
                notice: 0.75,
                read_step: 0.70,
                counter: 0.55,
                hold_off: 0.55,
                idle: 0.25,
                attack_gap: (0.9, 2.0),
                combo: 0.25,
                counter_gap: (1.1, 2.0),
                outlast: 0.45,
                press: 0.5,
            },
            Level::Hard => Traits {
                reaction: (0.14, 0.22),
                notice: 0.90,
                read_step: 0.85,
                counter: 0.75,
                hold_off: 0.75,
                idle: 0.40,
                attack_gap: (0.4, 1.1),
                combo: 0.40,
                counter_gap: (0.8, 1.4),
                outlast: 0.75,
                press: 0.8,
            },
        }
    }
}

/// How a level fights: each a chance from 0 to 1, or seconds.
#[derive(Clone, Copy, Debug)]
struct Traits {
    /// How late it sees what happens, the shortest and the longest: people
    /// react to what they see in about a quarter of a second (0.25 s on
    /// average; Firoiu, Ju and Tenenbaum 2018 tested game agents at it).
    reaction: (f64, f64),
    /// The chance it takes in a thing it could react to at all.
    notice: f64,
    /// The chance it answers the other fighter stepping in.
    read_step: f64,
    /// The chance it counters a punch that came back.
    counter: f64,
    /// The chance it holds off after it is hit, or against the second punch
    /// of a pair.
    hold_off: f64,
    /// The chance that, with nothing else to do in reach, it holds off for a
    /// while.
    idle: f64,
    /// How long it waits between punches of its own in reach.
    attack_gap: (f64, f64),
    /// The chance a punch of its own is a jab with a cross behind it.
    combo: f64,
    /// How long it waits after a counter before it counters again, the
    /// shortest and the longest, in seconds: a boxer answers a flurry with a
    /// counter now and then, not with one for each punch.
    counter_gap: (f64, f64),
    /// The chance it answers a fresh fighter's flurry by making room out
    /// of its reach, or holding off, and letting it punch itself out.
    outlast: f64,
    /// How hard it goes after a tired fighter: how much shorter its waits
    /// between punches get, and how much likelier its counters.
    press: f64,
}

/// Farther apart than this, in body heights between where their feet stand,
/// the fighters' punches fall short: from here on hardly one in five landed
/// (2026-12-21). This and the distances below are 0.04 less than they were on
/// stiff feet: on whole ones the fighters hold their hips and shoulders 7 cm
/// further back over their feet between them, and their farthest jab and cross
/// land from 0.59 and 0.56, not 0.63 and 0.62 (the engine's `print_reach`,
/// 2026-12-24).
pub const REACH: f64 = 0.56;
/// Nearer than this it has little room, and makes room more often.
pub const CLOSE: f64 = 0.44;
/// Nearer than this the two stand chest to chest, and it backs out at once,
/// within `CROWDED_SECONDS` on average: nothing else holds the fighters to
/// any distance, and with the rule for `CLOSE` alone they stood pressed
/// together 42% of the time (2026-12-21).
pub const CROWDED: f64 = 0.38;
const CROWDED_SECONDS: f64 = 0.25;
/// Lower than this, in body heights over the floor, the fighters' fists pass
/// over a head: with one down before the other, 32 punches of 526 asked for
/// landed while its head was under 0.60, and 100 of 314 while it was between
/// there and 0.80 (the engine's `print_hits_on_the_fallen`, 2026-12-29). A
/// little under, since a fighter getting up is higher by the time a punch
/// comes.
pub const LOW_HEAD: f64 = 0.55;
/// How much of its arms' strength the other fighter has lost, as its bar
/// shows, from which on the opponent goes after it.
const TIRED: f64 = 0.075;

/// How many steps of what it saw it remembers: more than its slowest
/// reaction.
const MEMORY: usize = 40;
/// The simulation's step, in seconds (`rp::Materials::fixed_dt`).
const STEP_SECONDS: f64 = 1.0 / 60.0;
/// How long the other fighter's punching stays on its mind, in seconds:
/// each punch it saw counts one, fading to nothing over this long.
const PRESSURE_SECONDS: f64 = 3.0;
/// Where an opponent who lurks out of reach waits, in body heights: from
/// farther he comes nearer first, and one step in from there is in reach.
const LURKS_AT: f64 = 0.74;
/// How soon he steps out again once a player has followed him into reach, in
/// seconds, on average.
const SLIPS_SECONDS: f64 = 0.45;
/// How near an opponent who presses comes, in body heights.
const PRESSED_TO: f64 = 0.48;
/// How long after a blow that hurt him an opponent stays angry or careful, in
/// seconds, how much shorter an angry one's waits are, and how long a careful
/// one stays out of reach at a time.
const TEMPER_SECONDS: f64 = 8.0;
const ANGRY: f64 = 0.45;
const CAREFUL_LURKS: (f64, f64) = (1.6, 3.0);
/// How long before the last bell an opponent who is behind goes all in, in
/// seconds, a third of a round, and how much shorter his waits are then.
pub const LAST_PUSH_SECONDS: f64 = 10.0;
const LAST_PUSH: f64 = 0.5;
/// How much longer than his own the waits of one who builds up are at first,
/// and how much shorter once he is going.
const GATHERS: (f64, f64) = (2.4, 0.35);

/// How often it only feints as its time to punch comes: it throws nothing for
/// so many seconds, and from farther than `FEINT_REACH` it steps in first.
const FEINT_SHARE: f64 = 0.25;
const FEINT_SECONDS: f64 = 0.4;
const FEINT_REACH: f64 = 0.54;

/// How long it keeps the other fighter's punches in mind to tell a flurry,
/// in seconds, and how many set off in that long make one: two a second,
/// many times a boxer's pace over a bout (elite amateurs throw about 20 a
/// minute; Davis et al. 2015).
const FLURRY_SECONDS: f64 = 2.0;
const FLURRY_PUNCHES: usize = 4;
/// How long, at most, it waits out of reach of a tired fighter's flurry
/// before stepping in to pick its punches, in seconds: longer at lower
/// levels, which press less.
const PICK_SECONDS: f64 = 1.5;
/// When the punch it steps in with is thrown, in seconds after the step is
/// asked for: as the step ends (the AI's takes about 0.6 s).
const PICK_PUNCH_SECONDS: (f64, f64) = (0.45, 0.55);
/// How much longer it waits between its own punches for each whole share of
/// its own arms' strength lost: tired by a fifth, twice as long.
const PACING: f64 = 5.0;

impl Traits {
    /// These, as a fighter of `style` has them.
    fn shaped(self, style: Style) -> Traits {
        let times = |(least, most): (f64, f64), by: f64| (least * by, most * by);
        Traits {
            counter: (self.counter * style.counters).min(0.97),
            hold_off: self.hold_off * style.holds_off,
            idle: self.idle * style.holds_off,
            attack_gap: times(self.attack_gap, style.wait),
            counter_gap: times(self.counter_gap, style.counter_wait),
            outlast: (self.outlast * style.yields).min(1.0),
            ..self
        }
    }
}

/// How long a move it decided on may wait while it is busy (its own punch
/// still out, or a step under way) before it gives the move up, in seconds.
const PATIENCE_SECONDS: f64 = 0.25;
/// When the cross of a jab and a cross follows the jab, in seconds: no
/// sooner than the jab is back, since a fighter throws no punch while one is
/// out.
const COMBO_CROSS: (f64, f64) = (0.34, 0.42);

/// What the opponent sees of the fight on a step: what was on the screen,
/// which it takes in a moment later.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    /// How far apart the fighters' hips stand, in body heights.
    pub apart: f64,
    /// What the other fighter is doing.
    pub them: rp::Doing,
    /// Its head is under `LOW_HEAD`.
    pub low: bool,
    /// A punch of the other's landed on it, on its head or body.
    pub hit: bool,
    /// How much of its arms' strength the other fighter has lost to tiring,
    /// from 0 fresh, as the bar under its tag shows it.
    pub their_tiredness: f64,
    /// Punching does not tire the other fighter (a free fight): there is no
    /// waiting for its flurry to end.
    pub tireless: bool,
    /// The last round is running out and the other fighter has landed more
    /// clean punches, as the score and the clock on the screen show.
    pub losing_late: bool,
}

/// What the opponent knows of itself, at once: what it is doing, whether
/// there is room behind it in the ring for a step back, and how much of its
/// arms' strength it has lost to tiring, from 0 fresh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Itself {
    pub doing: rp::Doing,
    pub room_behind: bool,
    pub tiredness: f64,
    /// How many times a blow has hurt him: dazed him, or knocked him down.
    pub hurt: u32,
}

/// Something it has decided to do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Planned {
    Act(Act),
    /// Throws nothing for so many seconds, watching the other fighter.
    HoldOff(f64),
    /// Shows a punch and throws none.
    Feint,
}

/// A move it has decided on: in how many seconds it is due, and how long it
/// may still wait once due while the fighter is busy.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Decided {
    wait: f64,
    patience: f64,
    planned: Planned,
}

/// The opponent's own mind.
#[derive(Clone, Debug)]
pub struct Opponent {
    level: Level,
    /// Who he is, and the way he fights now: his own, but for one who keeps
    /// changing it.
    who: Style,
    style: Style,
    traits: Traits,
    /// Seconds until he takes up another way of fighting, if he does so.
    changes_in: f64,
    /// Seconds until he comes in from where he lurks.
    comes_in: f64,
    /// How far one who builds up has got going, from 0 to 1.
    going: f64,
    /// How many times he has been hurt, and for how many seconds more he
    /// stays angry or careful about the last.
    hurt: u32,
    temper: f64,
    /// The state of its random draws (xorshift64*, Vigna 2016), never zero.
    state: u64,
    /// What it saw on each of the last steps, the newest last, and how many
    /// steps it has seen in all.
    seen: VecDeque<Sight>,
    steps: usize,
    /// The newest step it has taken in, and what it saw there.
    taken: usize,
    last: Sight,
    /// How many steps late it takes things in now.
    late: usize,
    /// What it has decided to do.
    plan: Vec<Decided>,
    /// For how many seconds more it holds off, throwing nothing.
    holding_off: f64,
    /// Seconds until it attacks on its own, in reach.
    attack_in: f64,
    /// Seconds until it may next hold off with nothing else to do.
    idle_in: f64,
    /// How much the other fighter has punched lately, a punch counting one
    /// and fading.
    pressure: f64,
    /// Seconds since the fight began, and when it saw each of the other
    /// fighter's last punches set off, within `FLURRY_SECONDS`.
    clock: f64,
    punches_seen: VecDeque<f64>,
    /// It is letting a fresh fighter punch itself out: it stays out of its
    /// reach while the flurry lasts.
    outlasting: bool,
    /// When it may counter again, on `clock`.
    next_counter: f64,
}

impl Opponent {
    /// An opponent of `level` who fights as `who` does, his decisions
    /// following from `seed`, the same for the same seed.
    pub fn new(level: Level, who: Style, seed: u64) -> Opponent {
        let mut opponent = Opponent {
            level,
            who,
            style: who,
            traits: level.traits().shaped(who),
            changes_in: 0.0,
            comes_in: 0.0,
            going: 0.0,
            hurt: 0,
            temper: 0.0,
            state: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            seen: VecDeque::with_capacity(MEMORY),
            steps: 0,
            taken: 0,
            last: Sight::default(),
            late: 0,
            plan: Vec::new(),
            holding_off: 0.0,
            attack_in: 0.0,
            idle_in: 0.0,
            pressure: 0.0,
            clock: 0.0,
            punches_seen: VecDeque::new(),
            outlasting: false,
            next_counter: 0.0,
        };
        opponent.late = opponent.draw_late();
        opponent.attack_in = opponent.between(opponent.traits.attack_gap);
        opponent
    }

    pub fn level(&self) -> Level {
        self.level
    }

    /// Who he is.
    pub fn who(&self) -> Style {
        self.who
    }

    /// A fresh round: it comes out of its corner with nothing on its mind,
    /// what it saw and decided before the rest forgotten.
    pub fn new_round(&mut self) {
        self.seen.clear();
        self.steps = 0;
        self.taken = 0;
        self.last = Sight::default();
        self.plan.clear();
        self.holding_off = 0.0;
        self.pressure = 0.0;
        self.punches_seen.clear();
        self.outlasting = false;
        self.next_counter = 0.0;
        self.attack_in = self.between(self.traits.attack_gap);
        self.idle_in = 0.0;
        self.comes_in = self.style.lurks.map_or(0.0, |lurks| self.between(lurks));
        // The rest has cost one who builds up half of what he had.
        self.going *= 0.5;
    }

    /// Lets `dt` seconds pass with `sight` on the screen and itself as
    /// `me` is, and says what move it makes now, if any.
    pub fn tick(&mut self, dt: f64, sight: Sight, me: Itself) -> Option<Act> {
        if self.level == Level::Dummy {
            return None;
        }
        if self.seen.len() == MEMORY {
            self.seen.pop_front();
        }
        self.seen.push_back(sight);
        self.steps += 1;
        self.feel(dt, me);
        self.pressure = (self.pressure - dt / PRESSURE_SECONDS).max(0.0);
        self.clock += dt;
        while self
            .punches_seen
            .front()
            .is_some_and(|&at| self.clock - at > FLURRY_SECONDS)
        {
            self.punches_seen.pop_front();
        }
        // Everything it has not taken in yet that is old enough to be seen.
        let newest = self.steps.saturating_sub(self.late);
        while self.taken < newest {
            self.taken += 1;
            let age = self.steps - self.taken;
            // A step already out of its memory is passed over.
            let Some(&now) = self
                .seen
                .len()
                .checked_sub(1 + age)
                .and_then(|index| self.seen.get(index))
            else {
                continue;
            };
            let then = self.last;
            self.last = now;
            self.take_in(then, now, me);
        }
        self.act(dt, me)
    }

    /// What he feels himself, `dt` seconds on: a blow that hurt him, which
    /// some take badly; himself getting going; and, for one who keeps changing
    /// his way of fighting, that it is time to.
    fn feel(&mut self, dt: f64, me: Itself) {
        self.temper = (self.temper - dt).max(0.0);
        if me.hurt != self.hurt {
            self.hurt = me.hurt;
            self.going = 0.0;
            if self.who.temper != Temper::Cool {
                self.temper = TEMPER_SECONDS;
                self.comes_in = 0.0;
            }
        }
        if self.who.gathers > 0.0 && !me.doing.fallen {
            self.going = (self.going + dt / self.who.gathers).min(1.0);
        }
        if let Some(changes) = self.who.changes {
            self.changes_in -= dt;
            if self.changes_in <= 0.0 {
                self.changes_in = self.between(changes);
                let others: Vec<Style> = style::ALL
                    .into_iter()
                    .filter(|other| other.changes.is_none() && other.name != self.style.name)
                    .collect();
                let pick = (self.unit() * others.len() as f64) as usize;
                self.style = others[pick.min(others.len() - 1)];
                self.traits = self.level.traits().shaped(self.style);
                self.comes_in = self.style.lurks.map_or(0.0, |lurks| self.between(lurks));
                self.attack_in = self.attack_in.min(0.6);
            }
        }
    }

    fn angry(&self) -> bool {
        self.temper > 0.0 && self.who.temper == Temper::Angry
    }

    /// How long he stays out of reach before he comes in, if he does: always,
    /// or while he is careful.
    fn lurks(&self) -> Option<(f64, f64)> {
        if self.temper > 0.0 && self.who.temper == Temper::Careful {
            return Some(CAREFUL_LURKS);
        }
        if self.angry() || self.last.losing_late {
            return None;
        }
        self.style.lurks
    }

    /// Whether an attack of his under way goes on although he is hit or
    /// punched at.
    fn shrugs_it_off(&mut self) -> bool {
        let attacking = self
            .plan
            .iter()
            .any(|decided| matches!(decided.planned, Planned::Act(Act::Jab | Act::Cross)));
        attacking && self.style.stubborn > 0.0 && self.chance(self.style.stubborn)
    }

    /// Takes in what changed from `then` to `now`, one step it saw, and
    /// decides what to do about it.
    fn take_in(&mut self, then: Sight, now: Sight, me: Itself) {
        let started = |was: Option<rp::Punching>, is: Option<rp::Punching>| match (was, is) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(was), Some(is)) => is.age < was.age,
        };
        let their_punch = started(then.them.punch, now.them.punch);
        let came_back = then.them.punch.is_some_and(|punch| punch.going_out)
            && !now.them.punch.is_some_and(|punch| punch.going_out);
        let step_began = |forward: bool| {
            now.them.step.is_some_and(|step| {
                step.forward == forward
                    && then
                        .them
                        .step
                        .is_none_or(|was| was.forward != forward || step.progress < was.progress)
            })
        };
        let in_reach = now.apart <= REACH;
        if their_punch {
            self.pressure += 1.0;
            self.punches_seen.push_back(self.clock);
        }
        // A flurry over, there is nothing more to wait out.
        if self.outlasting && !self.flurrying() {
            self.outlasting = false;
        }
        // A fresh fighter throwing punch after punch: it weathers the storm,
        // making room or holding off, and throws nothing into it; once the
        // fighter has tired, it counters, as it does at once against one that
        // never tires: waited out, that one's flurry has no end.
        // One who never gives ground stands in the storm and answers it.
        let storm = self.flurrying()
            && now.their_tiredness < TIRED
            && !now.tireless
            && self.style.yields > 0.0;
        if (now.hit || their_punch) && self.shrugs_it_off() {
            // Nothing stops him now.
        } else if now.hit && self.notices() {
            self.hit_me(me, storm);
        } else if their_punch && in_reach && self.notices() {
            if storm && self.chance(self.traits.outlast) {
                self.outlast(me);
            } else if !storm && self.counter(now, me) {
                // Too late for this punch: it punches back while that arm is
                // out.
            } else if self.flurrying() {
                // It holds off between counters while a flurry lasts.
                if self.chance(self.traits.hold_off) {
                    self.hold_off(0.5, 0.9);
                }
            } else if self.chance(self.traits.hold_off * 0.6) {
                // Or it lets the next one go by.
                self.hold_off(0.35, 0.6);
            }
        } else if came_back && in_reach && self.notices() && self.chance(0.5) {
            // A punch it saw too late to answer as it came: one more chance
            // as it comes back.
            self.counter(now, me);
        }
        if step_began(true) && self.notices() && self.chance(self.traits.read_step) {
            self.read_step_in(me);
        }
        if step_began(false) && self.notices() {
            // It follows a fighter who steps back out of its reach.
            if now.apart + 0.13 > REACH && self.lurks().is_none() && self.chance(0.8) {
                let wait = self.between((0.05, 0.25));
                self.decide(wait, Planned::Act(Act::StepIn));
            }
        }
    }

    /// It was hit: it holds off, makes room, or fires back; in a fresh
    /// fighter's `storm` of punches it fires nothing back, and holds off
    /// instead.
    fn hit_me(&mut self, me: Itself, storm: bool) {
        let draw = self.unit();
        let holds_off = if storm { 0.8 } else { self.traits.hold_off };
        let gives = holds_off + 0.2 * self.style.yields;
        if draw < holds_off {
            self.hold_off(0.5, 0.9);
        } else if draw < gives && me.room_behind {
            self.forget_plan();
            self.decide(0.0, Planned::Act(Act::StepOut));
        } else if draw < gives + self.style.fires_back && !storm {
            self.forget_plan();
            let punch = self.pick_punch();
            self.decide(0.0, Planned::Act(punch));
        }
    }

    /// The other fighter steps in: it holds off, a longer or a shorter while,
    /// makes room, or meets it with a jab.
    fn read_step_in(&mut self, me: Itself) {
        // Less likely to hold off or give ground the less he does so at all.
        let share = |weight: f64, by: f64| (weight * by).round() as u32;
        let (holds, yields) = (self.style.holds_off, self.style.yields);
        let choices = [
            (share(40.0, holds), 0u8),
            (share(15.0, holds), 1),
            (share(20.0, yields), 2),
            (25, 3),
        ];
        match self.weighted(&choices) {
            0 => self.hold_off(0.5, 0.8),
            1 => self.hold_off(0.35, 0.55),
            2 if me.room_behind => {
                self.forget_plan();
                self.decide(0.0, Planned::Act(Act::StepOut));
            }
            _ => {
                // A jab, his quickest, but for one who only crosses.
                let punch = if self.style.crosses < 1.0 {
                    Act::Jab
                } else {
                    Act::Cross
                };
                self.forget_plan();
                self.decide(0.0, Planned::Act(punch));
            }
        }
    }

    /// The other fighter punched: it punches back before that arm is home,
    /// at its level's chance. Whether it does.
    fn counter(&mut self, now: Sight, me: Itself) -> bool {
        if self.clock < self.next_counter {
            return false;
        }
        // Less the more tired it is, and more against a tired fighter.
        let chance = self.traits.counter
            * (1.0 - 2.0 * me.tiredness).max(0.3)
            * (1.0 + 0.5 * self.traits.press * (now.their_tiredness / TIRED).min(1.0));
        let chance = chance.min(0.95);
        if !self.chance(chance) {
            return false;
        }
        self.forget_plan();
        let punch = if self.chance(self.style.crosses.max(0.6)) {
            Act::Cross
        } else {
            Act::Jab
        };
        let wait = self.between((0.0, 0.05));
        self.decide(wait, Planned::Act(punch));
        self.next_counter = self.clock + self.between(self.traits.counter_gap);
        true
    }

    /// Whether the other fighter is throwing punch after punch: a flurry.
    fn flurrying(&self) -> bool {
        self.punches_seen.len() >= FLURRY_PUNCHES
    }

    /// It lets the fighter flurrying punch itself out: it steps back out of
    /// its reach and stays out while the flurry lasts, or with no room
    /// behind it holds off.
    fn outlast(&mut self, me: Itself) {
        if me.room_behind {
            self.forget_plan();
            self.decide(0.0, Planned::Act(Act::StepOut));
            self.outlasting = true;
        } else {
            self.hold_off(0.6, 1.0);
        }
    }

    /// How many times as long as its level's own it waits between its
    /// punches: longer the more tired it is, as a boxer paces himself, and
    /// shorter against a tired fighter, at its level's `press`.
    fn pace(&self, me: Itself, seen: Sight) -> f64 {
        let resting = 1.0 + PACING * me.tiredness;
        let pressing = 1.0 - 0.5 * self.traits.press * (seen.their_tiredness / TIRED).min(1.0);
        let gathering = if self.who.gathers > 0.0 {
            GATHERS.0 + (GATHERS.1 - GATHERS.0) * self.going
        } else {
            1.0
        };
        let angry = if self.angry() { ANGRY } else { 1.0 };
        let pushing = if seen.losing_late { LAST_PUSH } else { 1.0 };
        resting * pressing * gathering * angry * pushing
    }

    /// Decides on an attack whose first punch is thrown in `wait` seconds: as
    /// many punches as his style has it, each as soon as the one before is
    /// back; and after it, if that is his way, a step back out.
    fn attack(&mut self, wait: f64) {
        let burst = self.style.burst;
        let choices: Vec<(u32, usize)> = burst.iter().copied().zip(1..).collect();
        let punches = self.weighted(&choices);
        let mut at = wait;
        for _ in 0..punches {
            let punch = self.pick_punch();
            self.decide(at, Planned::Act(punch));
            at += self.between(COMBO_CROSS);
        }
        if self.chance(self.style.leaves) {
            self.decide(at - 0.1, Planned::Act(Act::StepOut));
        }
    }

    /// Holds off for between `shortest` and `longest` seconds.
    fn hold_off(&mut self, shortest: f64, longest: f64) {
        self.forget_plan();
        let seconds = self.between((shortest, longest));
        self.decide(0.0, Planned::HoldOff(seconds));
    }

    /// The move it makes this step: what it decided that is due, or, with
    /// nothing to do, what its place in the fight asks.
    fn act(&mut self, dt: f64, me: Itself) -> Option<Act> {
        if me.doing.fallen {
            self.holding_off = 0.0;
            self.plan.clear();
            return None;
        }
        self.holding_off = (self.holding_off - dt).max(0.0);
        for decided in &mut self.plan {
            if decided.wait > 0.0 {
                decided.wait -= dt;
            } else {
                decided.patience -= dt;
            }
        }
        self.plan.retain(|decided| decided.patience > 0.0);
        let mut made = None;
        let due = self.plan.iter().position(|decided| decided.wait <= 0.0);
        if let Some(due) = due {
            match self.plan[due].planned {
                Planned::HoldOff(seconds) => {
                    self.plan.remove(due);
                    self.holding_off = seconds;
                }
                Planned::Act(act) => {
                    self.holding_off = 0.0;
                    if free_to(act, me.doing) {
                        self.plan.remove(due);
                        made = Some(act);
                    }
                }
                // Nothing goes out, and nothing decided after it, until its
                // patience runs out.
                Planned::Feint => {}
            }
        } else if self.holding_off == 0.0 && self.plan.is_empty() {
            made = self.on_its_own(dt, me);
        }
        self.attack_in -= dt;
        self.idle_in -= dt;
        made
    }

    /// With nothing decided: out of reach it comes in; in reach it punches
    /// or feints when its time comes, holds off for a while now and then,
    /// and makes room when crowded.
    fn on_its_own(&mut self, dt: f64, me: Itself) -> Option<Act> {
        let seen = self.last;
        // Nothing seen yet, as a round begins, it does nothing: what it last
        // saw is then empty, the fighters no distance apart, and it stepped
        // back from that as from a fighter crowding it.
        if self.taken == 0 {
            return None;
        }
        if me.doing.step.is_some() || me.doing.punch.is_some() {
            return None;
        }
        if seen.low && (seen.apart <= REACH || self.lurks().is_some()) {
            // On the floor, or on his way there: nothing up here to hit yet.
            // He waits by where the other will stand up, not on top of him.
            let over = seen.apart < CROWDED && me.room_behind;
            return (over && self.chance(dt / CROWDED_SECONDS)).then_some(Act::StepOut);
        }
        if seen.apart > REACH {
            // Out of a flurry's reach, it waits for the flurry to end, or,
            // once the fighter throwing it has tired, steps in now and then
            // to pick its punches, at its level's `press`.
            if self.outlasting {
                let picks = seen.their_tiredness >= TIRED
                    && self.chance(dt * self.traits.press / PICK_SECONDS);
                if picks {
                    // In with a punch, thrown once the step is done.
                    let wait = self.between(PICK_PUNCH_SECONDS);
                    let punch = self.pick_punch();
                    self.decide(wait, Planned::Act(punch));
                }
                return picks.then_some(Act::StepIn);
            }
            let they_come = seen.them.step.is_some_and(|step| step.forward);
            if let Some(lurks) = self.lurks().filter(|_| seen.apart <= LURKS_AT) {
                // Out of reach by choice: he waits his time, then comes in
                // with an attack for the end of the step.
                self.comes_in -= dt;
                if self.comes_in > 0.0 {
                    return None;
                }
                self.comes_in = self.between(lurks) * self.pace(me, seen);
                let wait = self.between(PICK_PUNCH_SECONDS);
                if self.style.burst.is_empty() {
                    let punch = self.pick_punch();
                    self.decide(wait, Planned::Act(punch));
                } else {
                    self.attack(wait);
                }
                return Some(Act::StepIn);
            }
            return (!they_come && self.chance(dt / 0.25)).then_some(Act::StepIn);
        }
        if self.lurks().is_some() && me.room_behind && self.chance(dt / SLIPS_SECONDS) {
            return Some(Act::StepOut);
        }
        let presses = self.style.presses;
        if seen.apart > PRESSED_TO && presses > 0.0 && self.chance(dt * presses) {
            return Some(Act::StepIn);
        }
        let make_room = if seen.apart < CROWDED {
            CROWDED_SECONDS
        } else {
            2.5
        };
        let gives = seen.apart < CROWDED || self.style.yields > 0.0;
        if seen.apart < CLOSE && gives && me.room_behind && self.chance(dt / make_room) {
            return Some(Act::StepOut);
        }
        if self.idle_in <= 0.0 {
            self.idle_in = self.between((0.6, 1.4));
            let idle = (self.traits.idle + 0.08 * self.pressure).min(0.8);
            if self.chance(idle) {
                self.holding_off = self.between((0.5, 1.2));
                return None;
            }
        }
        if self.attack_in > 0.0 {
            return None;
        }
        self.attack_in = self.between(self.traits.attack_gap) * self.pace(me, seen);
        let feint = self.chance(FEINT_SHARE);
        if feint && seen.apart > FEINT_REACH {
            // Nearer first, the feint after the step.
            let wait = self.between((0.6, 0.75));
            self.decide(wait, Planned::Feint);
            return Some(Act::StepIn);
        }
        if !self.style.burst.is_empty() {
            let wait = if feint { FEINT_SECONDS } else { 0.0 };
            self.attack(wait);
            return None;
        }
        let punch = self.pick_punch();
        if punch == Act::Jab && self.chance(self.traits.combo) {
            // A jab and a cross; behind a feinted jab, the cross alone.
            let wait = self.between(COMBO_CROSS);
            self.decide(wait, Planned::Act(Act::Cross));
        }
        if feint {
            self.decide(0.0, Planned::Feint);
            return None;
        }
        Some(punch)
    }

    /// A punch of its own: a jab, or a cross as often as its style has it.
    fn pick_punch(&mut self) -> Act {
        if self.chance(1.0 - self.style.crosses) {
            Act::Jab
        } else {
            Act::Cross
        }
    }

    /// Decides to do `planned` in `wait` seconds.
    fn decide(&mut self, wait: f64, planned: Planned) {
        let patience = match planned {
            Planned::Feint => FEINT_SECONDS,
            _ => PATIENCE_SECONDS,
        };
        self.plan.push(Decided {
            wait,
            patience,
            planned,
        });
    }

    /// Lets go of what it had decided, for something that matters more now.
    fn forget_plan(&mut self) {
        self.plan.clear();
        self.holding_off = 0.0;
    }

    /// Whether it takes in something it could react to, and if it does,
    /// how late it sees the next thing.
    fn notices(&mut self) -> bool {
        self.late = self.draw_late();
        self.chance(self.traits.notice)
    }

    /// How many steps late it takes things in, drawn from its reaction.
    fn draw_late(&mut self) -> usize {
        let seconds = self.between(self.traits.reaction);
        ((seconds / STEP_SECONDS).round() as usize).clamp(1, MEMORY - 1)
    }

    /// One of `choices`' second halves, each picked by its weight.
    fn weighted<T: Copy>(&mut self, choices: &[(u32, T)]) -> T {
        let total: u32 = choices.iter().map(|&(weight, _)| weight).sum();
        let mut draw = (self.unit() * f64::from(total)) as u32;
        for &(weight, choice) in choices {
            if draw < weight {
                return choice;
            }
            draw -= weight;
        }
        choices[choices.len() - 1].1
    }

    fn chance(&mut self, chance: f64) -> bool {
        self.unit() < chance
    }

    /// A draw spread evenly from 0 up to 1.
    fn unit(&mut self) -> f64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        let draw = self.state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        draw as f64 / (1u64 << 53) as f64
    }

    /// A draw spread evenly between `bounds`.
    fn between(&mut self, bounds: (f64, f64)) -> f64 {
        bounds.0 + (bounds.1 - bounds.0) * self.unit()
    }
}

/// Whether a fighter doing `doing` can make `act` now: no punch while its
/// own is still out, and no step during another.
fn free_to(act: Act, doing: rp::Doing) -> bool {
    match act {
        Act::Jab | Act::Cross => doing.punch.is_none(),
        Act::StepIn | Act::StepOut => doing.step.is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 60.0;

    /// The other fighter standing `apart`, doing nothing.
    fn standing(apart: f64) -> Sight {
        Sight {
            apart,
            ..Sight::default()
        }
    }

    /// The other fighter's punch, `age` seconds into its way out.
    fn punching(apart: f64, age: f64) -> Sight {
        Sight {
            apart,
            them: rp::Doing {
                punch: Some(rp::Punching {
                    kind: rp::PunchKind::Jab,
                    age,
                    going_out: age < 0.11,
                    landed: false,
                }),
                ..rp::Doing::default()
            },
            ..Sight::default()
        }
    }

    /// Everything an opponent of `level` with `seed` does over the sights
    /// `sights`, a step each, its own fighter standing free with room
    /// behind it.
    fn watch(level: Level, seed: u64, sights: &[Sight]) -> Vec<Option<Act>> {
        let mut opponent = Opponent::new(level, style::PLAIN, seed);
        let me = Itself {
            doing: rp::Doing::default(),
            room_behind: true,
            tiredness: 0.0,
            hurt: 0,
        };
        sights
            .iter()
            .map(|&sight| opponent.tick(DT, sight, me))
            .collect()
    }

    fn acts(made: &[Option<Act>]) -> Vec<Act> {
        made.iter().copied().flatten().collect()
    }

    /// The other fighter `apart`, throwing a jab every `every` seconds for
    /// `seconds`, each out for a third of a second.
    fn flurry(apart: f64, every: f64, seconds: f64) -> Vec<Sight> {
        (0..(seconds / DT).round() as usize)
            .map(|step| {
                let age = (step as f64 * DT) % every;
                if age < 0.33 {
                    punching(apart, age)
                } else {
                    standing(apart)
                }
            })
            .collect()
    }

    /// Against a fighter throwing punch after punch, the hard opponent
    /// makes room out of its reach and lets it punch itself out, more
    /// often than the easy one does.
    #[test]
    fn it_makes_room_against_a_flurry() {
        let room = |level: Level| {
            (1..=8)
                .map(|seed| {
                    acts(&watch(level, seed, &flurry(0.55, 0.4, 6.0)))
                        .iter()
                        .filter(|&&act| act == Act::StepOut)
                        .count()
                })
                .sum::<usize>()
        };
        let (easy, hard) = (room(Level::Easy), room(Level::Hard));
        assert!(
            hard >= 6 && hard > easy,
            "easy stepped out {easy} times, hard {hard}"
        );
    }

    /// Against a fighter whose arms never tire there is nothing to wait for:
    /// the hard opponent stays in its reach and fights on, where it steps out
    /// of the reach of one whose flurry will end.
    #[test]
    fn it_does_not_wait_out_a_fighter_who_never_tires() {
        let answers = |tireless: bool| {
            let sights: Vec<Sight> = flurry(0.55, 0.4, 6.0)
                .into_iter()
                .map(|sight| Sight { tireless, ..sight })
                .collect();
            let acts: Vec<Act> = (1..=8)
                .flat_map(|seed| acts(&watch(Level::Hard, seed, &sights)))
                .collect();
            let count = |wanted: &[Act]| acts.iter().filter(|act| wanted.contains(act)).count();
            (count(&[Act::StepOut]), count(&[Act::Jab, Act::Cross]))
        };
        let ((waits, _), (leaves, punches)) = (answers(false), answers(true));
        assert!(
            leaves * 4 < waits && punches > 24,
            "it stepped out {waits} times from arms that tire and {leaves} from arms that do \
             not, which it threw {punches} punches at in 48 seconds"
        );
    }

    /// The dummy only stands there: whatever the other fighter does, near or
    /// far, and however often it is hit, it makes no move.
    #[test]
    fn the_dummy_does_nothing() {
        let mut sights = vec![standing(0.78); 120];
        sights.extend(vec![standing(0.40); 120]);
        sights.extend(flurry(0.55, 0.4, 20.0));
        for sight in sights.iter_mut().step_by(24) {
            sight.hit = true;
        }
        let made = watch(Level::Dummy, 3, &sights);
        assert!(made.iter().all(Option::is_none));
    }

    /// The levels go round, the dummy after the hardest, and the page's
    /// numbers name them in the same order.
    #[test]
    fn the_levels_go_round() {
        for (index, level) in Level::ALL.into_iter().enumerate() {
            assert_eq!(Level::from_index(index), Some(level));
            assert_eq!(level.next(), Level::ALL[(index + 1) % Level::ALL.len()]);
        }
        assert_eq!(Level::from_index(Level::ALL.len()), None);
    }

    /// What it does follows from its seed: the same for the same seed, and
    /// different for another.
    #[test]
    fn it_does_the_same_for_the_same_seed() {
        let sights = vec![standing(0.55); 60 * 60];
        assert_eq!(
            watch(Level::Normal, 7, &sights),
            watch(Level::Normal, 7, &sights)
        );
        assert_ne!(
            watch(Level::Normal, 7, &sights),
            watch(Level::Normal, 8, &sights)
        );
    }

    /// It never answers what it has not seen yet: shown a punch at a moment,
    /// it does exactly what it would have done without it until its quickest
    /// reaction has passed, and then, more often than not, answers it.
    #[test]
    fn it_sees_a_punch_no_sooner_than_a_person_would() {
        let at = 120;
        let calm = vec![standing(0.55); 240];
        let mut punched = calm.clone();
        for (step, sight) in punched.iter_mut().enumerate().skip(at).take(20) {
            *sight = punching(0.55, (step - at) as f64 * DT);
        }
        for level in Level::FIGHTING {
            let quickest = (level.traits().reaction.0 / DT).round() as usize;
            let mut answered = 0;
            for seed in 1..=100 {
                let (before, after) = (watch(level, seed, &calm), watch(level, seed, &punched));
                let parted = (0..before.len()).find(|&step| before[step] != after[step]);
                if let Some(parted) = parted {
                    assert!(
                        parted >= at + quickest,
                        "{level:?} {seed}: answered a punch {} steps after it set off",
                        parted - at
                    );
                    answered += 1;
                }
            }
            assert!(
                answered > 40,
                "{level:?} answered {answered} of 100 punches"
            );
        }
    }

    /// Over a fighter whose head is down by the floor it throws nothing, and
    /// makes room where it stands on top of it; and as the head comes up it
    /// punches again, more often than not within a second and a half.
    #[test]
    fn it_waits_over_a_low_head_and_punches_as_it_comes_up() {
        let low = |apart: f64| Sight {
            low: true,
            them: rp::Doing {
                fallen: true,
                ..rp::Doing::default()
            },
            ..standing(apart)
        };
        let is_punch = |act: &Act| matches!(act, Act::Jab | Act::Cross);
        for level in Level::FIGHTING {
            let mut punched = 0;
            for seed in 1..=40 {
                let mut sights = vec![low(0.50); 240];
                sights.extend(vec![standing(0.50); 90]);
                let made = watch(level, seed, &sights);
                let (over, after) = made.split_at(240);
                assert_eq!(acts(over), [], "{level:?} {seed}");
                punched += usize::from(acts(after).iter().any(is_punch));
                let on_top = acts(&watch(level, seed, &vec![low(0.30); 240]));
                assert!(
                    !on_top.is_empty() && on_top.iter().all(|&act| act == Act::StepOut),
                    "{level:?} {seed}: on top of it, {on_top:?}"
                );
            }
            assert!(punched > 20, "{level:?} punched {punched} of 40 getting up");
        }
    }

    /// Out of reach it only comes in: it throws no punch that would fall
    /// short.
    #[test]
    fn out_of_reach_it_steps_in() {
        let acts = acts(&watch(Level::Normal, 3, &vec![standing(0.78); 30 * 60]));
        assert!(!acts.is_empty(), "it never stepped in");
        assert!(
            acts.iter().all(|&act| act == Act::StepIn),
            "out of reach it did {acts:?}"
        );
    }

    /// In reach of a fighter doing nothing it punches with both hands, and
    /// more often the harder it is.
    #[test]
    fn in_reach_it_punches_more_often_the_harder_it_is() {
        let sights = vec![standing(0.55); 120 * 60];
        let mut punches = Vec::new();
        for level in Level::FIGHTING {
            let acts = acts(&watch(level, 11, &sights));
            let count = |wanted: Act| acts.iter().filter(|&&act| act == wanted).count();
            let (jabs, crosses) = (count(Act::Jab), count(Act::Cross));
            assert!(
                jabs > 0 && crosses > 0,
                "{level:?}: {jabs} jabs, {crosses} crosses"
            );
            punches.push(jabs + crosses);
        }
        assert!(
            punches[0] < punches[1] && punches[1] < punches[2],
            "punches thrown in two minutes, easy to hard: {punches:?}"
        );
    }

    /// Its time to punch come, it now and then only feints: from in close it
    /// throws nothing for a while, and from farther out it steps in first.
    #[test]
    fn it_feints_now_and_then() {
        let feints = |apart: f64| {
            let mut opponent = Opponent::new(Level::Hard, style::PLAIN, 4);
            let me = Itself {
                room_behind: true,
                ..Itself::default()
            };
            let (mut shown, mut stepped_in, mut punches) = (0, 0, 0);
            for _ in 0..240 * 60 {
                let planned = opponent.plan.len();
                let made = opponent.tick(DT, standing(apart), me);
                let feint = opponent.plan.len() > planned
                    && opponent
                        .plan
                        .last()
                        .is_some_and(|last| last.planned == Planned::Feint);
                shown += usize::from(feint);
                stepped_in += usize::from(feint && made == Some(Act::StepIn));
                punches += usize::from(matches!(made, Some(Act::Jab | Act::Cross)));
            }
            (shown, stepped_in, punches)
        };
        let (shown, stepped_in, punches) = feints(0.46);
        assert!(
            stepped_in == 0 && 8 * shown > punches && 2 * shown < punches,
            "in close: {shown} feints, {stepped_in} with a step in, {punches} punches"
        );
        let (shown, stepped_in, _) = feints(0.55);
        assert!(
            shown > 0 && stepped_in == shown,
            "farther out: {shown} feints, {stepped_in} with a step in"
        );
    }

    /// Hit, it holds off, makes room, or fires back, at its level's chances:
    /// the harder it is, the more often it answers at all.
    #[test]
    fn hit_it_answers_more_often_the_harder_it_is() {
        let at = 60;
        let mut sights = vec![standing(0.55); 150];
        sights[at].hit = true;
        let calm = vec![standing(0.55); 150];
        let mut answered = Vec::new();
        for level in Level::FIGHTING {
            let count = (1..=200)
                .filter(|&seed| watch(level, seed, &sights) != watch(level, seed, &calm))
                .count();
            answered.push(count);
        }
        assert!(
            answered[0] < answered[1] && answered[1] < answered[2],
            "of 200 hits, easy to hard answered {answered:?}"
        );
    }

    /// A fighter stepping back out of its reach is followed in.
    #[test]
    fn it_follows_a_fighter_who_steps_back() {
        let at = 60;
        let mut sights = vec![standing(0.55); 120];
        for (step, sight) in sights.iter_mut().enumerate().skip(at) {
            let progress = ((step - at) as f64 * DT / 0.6).min(1.0);
            sight.apart = 0.55 + 0.17 * progress;
            if progress < 1.0 {
                sight.them.step = Some(rp::Stepping {
                    forward: false,
                    progress,
                });
            }
        }
        let followed = (1..=100)
            .filter(|&seed| acts(&watch(Level::Normal, seed, &sights)[at..]).contains(&Act::StepIn))
            .count();
        assert!(followed > 60, "followed {followed} of 100 steps back");
    }

    /// It never steps during another step, nor punches while its own punch is
    /// out: a move decided then waits, or is given up.
    #[test]
    fn it_waits_to_be_free_before_it_moves() {
        let stepping = rp::Doing {
            step: Some(rp::Stepping {
                forward: true,
                progress: 0.4,
            }),
            ..rp::Doing::default()
        };
        assert!(!free_to(Act::StepOut, stepping));
        assert!(free_to(Act::Jab, stepping));
        let punching = punching(0.6, 0.05).them;
        assert!(!free_to(Act::Cross, punching));
        assert!(free_to(Act::StepIn, punching));
    }
}
