//! The computer opponent: it fights the right fighter while nobody plays it.
//!
//! It sees only what is on the screen, and a moment late, as a person would:
//! how far apart the fighters stand, what the other fighter is doing as the
//! engine shows it (`rp::World::fighter_doing`: a punch on its way, a step, a
//! block), and which punches landed on it (`rp::World::landed_punches`). It never
//! reads the player's keys. A punch arrives in about a tenth of a second,
//! faster than anyone reacts (about a quarter of a second; boxers dodge by
//! reading the body before a punch sets off), so like a boxer it answers what
//! comes before one: as the other steps in it covers up, steps out, or meets
//! it with a punch. It covers up, makes room, or fires back after it is hit,
//! and covers up more the more the other has been punching; a kick, which takes
//! more than twice as long, it may see coming and cover up in time. It counters
//! while the other's arm comes back, feints now and then, follows a fighter who
//! steps back out of reach, and makes room when crowded.
//!
//! Covered up, it holds its block as a player holds the button for it (the user,
//! 2027-01-01: "I actually meant to have a button for blocking"): its arms stop what
//! comes, and hurt for it. Against one who blocks it waits for him to open up as often
//! as it punches, and kicks more, for kicks get past arms more often than punches do.
//!
//! He kicks from where a kick lands, a little farther than a fist reaches, as
//! often as his style has him, and never one kick right after another: in place
//! of a punch or of a step in, as the other steps into it, and into a flurry,
//! which it pushes away. A kick of the other's that has come and gone leaves him
//! on one leg for a moment, which is the time to come in. Folded over a hard one
//! himself, he throws nothing until he can stand straight again.
//!
//! Punching tires a fighter's arms (the engine's `fatigue.rs`), and it fights
//! as a boxer does with that: it paces itself, waiting longer between its
//! punches and countering less the more tired it is; against a fresh fighter
//! throwing punch after punch it makes room out of reach, or covers up where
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
//! 2026-12-29; "it wpuld be nice if fighters can hit a fighter who is down",
//! 2027-01-01). He walks up to him, and kicks him where he lies, for fists do not
//! reach a head near the floor (`LOW_HEAD`); as it comes up he punches again.
//!
//! A fourth level is no opponent at all: the dummy only stands there, for a
//! player who wants to punch as much as they like (the user's wish,
//! 2026-12-22). It gets up when it is knocked down, and does nothing else.

use std::collections::VecDeque;

use realistic_physics as rp;
use rp::Move;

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
                cover_up: 0.35,
                storm_cover: 0.5,
                guard: 0.12,
                attack_gap: (1.0, 2.2),
                combo: 0.10,
                counter_gap: (1.6, 3.0),
                outlast: 0.15,
                press: 0.25,
                kicks: 0.4,
                kick_gap: (4.0, 7.0),
                over_him: 1,
            },
            Level::Normal => Traits {
                reaction: (0.20, 0.32),
                notice: 0.75,
                read_step: 0.70,
                counter: 0.55,
                cover_up: 0.55,
                storm_cover: 0.85,
                guard: 0.25,
                attack_gap: (0.9, 2.0),
                combo: 0.25,
                counter_gap: (1.1, 2.0),
                outlast: 0.45,
                press: 0.5,
                kicks: 0.75,
                kick_gap: (2.5, 4.5),
                over_him: 2,
            },
            Level::Hard => Traits {
                reaction: (0.14, 0.22),
                notice: 0.90,
                read_step: 0.85,
                counter: 0.75,
                cover_up: 0.75,
                storm_cover: 0.97,
                guard: 0.40,
                attack_gap: (0.4, 1.1),
                combo: 0.40,
                counter_gap: (0.8, 1.4),
                outlast: 0.75,
                press: 0.8,
                kicks: 1.0,
                kick_gap: (1.5, 3.0),
                over_him: 3,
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
    /// The chance it covers up after it is hit, against the second punch of a
    /// pair, or against a kick it sees coming.
    cover_up: f64,
    /// The chance it goes behind its block for each punch it notices of one who throws
    /// punch after punch, whatever its style: a style that hardly covered up in them lost
    /// every bout to a player who only hammered PUNCH (2027-01-02).
    storm_cover: f64,
    /// The chance that, with nothing else to do in reach, it keeps its block up
    /// for a while.
    guard: f64,
    /// How long it waits between punches of its own in reach.
    attack_gap: (f64, f64),
    /// The chance a punch of its own has another right behind it.
    combo: f64,
    /// How long it waits after a counter before it counters again, the
    /// shortest and the longest, in seconds: a boxer answers a flurry with a
    /// counter now and then, not with one for each punch.
    counter_gap: (f64, f64),
    /// The chance it answers a fresh fighter's flurry by making room out
    /// of its reach, or covering up, and letting it punch itself out.
    outlast: f64,
    /// How hard it goes after a tired fighter: how much shorter its waits
    /// between punches get, and how much likelier its counters.
    press: f64,
    /// How much of the kicking in his style he does (`Style::kicks`), and how
    /// long after a kick he kicks again at the soonest, the shortest and the
    /// longest, in seconds.
    kicks: f64,
    kick_gap: (f64, f64),
    /// How many kicks it gives the other fighter each time he is down, before it steps back from
    /// him and lets him get up. Kicked on for as long as he lay there, a player did for up to
    /// 17 of a round's 30 seconds (2027-01-02, in bouts on normal).
    over_him: u32,
}

/// Farther apart than this, in body heights between where their feet stand,
/// the fighters' punches fall short: from here on hardly one in five landed
/// (2026-12-21). The fists of the AI that kicks, blocks and punches with the arm it picks
/// land from 0.65 and 0.63, the cross at 16 m/s and more (the engine's `print_reach`,
/// 2027-01-02), not from 0.59 and 0.56: at 0.56 here, nearly half of the hits on an
/// opponent came from where it thought itself out of reach. Measure it anew for each new AI.
pub const REACH: f64 = 0.62;
/// From how near to how far apart a kick is worth a try, in body heights: in
/// 100 random fights 53 to 81 of 100 kicks from there landed, and from farther
/// out 42 and fewer (the engine's `print_kicks_in_fights`, 2027-01-01). Nearer,
/// fists are quicker.
pub const KICKS: (f64, f64) = (0.46, 0.70);
/// How many of his punches go to the body: most go to the head, where they knock out.
const BODY_SHARE: f64 = 0.25;
/// How soon one who may kick from out of his fists' reach does, in seconds, on
/// average, if he kicked whenever he could.
const KICKS_SECONDS: f64 = 0.35;
/// How much likelier he kicks at one who steps into it, or throws punch after
/// punch at him, than in place of a punch of his own; and how soon after the
/// other's step began, in seconds: as he arrives.
const MEETS_WITH_KICK: f64 = 1.5;
const MEETS_KICK_SECONDS: (f64, f64) = (0.05, 0.2);
/// How much nearer one who sets off on a step in has come as a kick that meets him
/// lands, in body heights: half a second later, for the step is seen late, the kick
/// waits for him and lands 0.23 s after its key, and by then a step has carried him 0.21
/// (the engine's `print_ai_walk`, 2027-01-01).
const STEPS_INTO_KICK: f64 = 0.20;
/// One who is kicked at again and again kicks back, whoever he is but for one who never
/// kicks: after `KICKS_TO_LEARN` kicks as often as a style whose `kicks` is `KICKS_BACK`,
/// and again the sooner, by `KICKS_SOONER` of the wait; he has forgotten a kick after
/// `KICK_REMEMBERED` seconds. A player who only hammered the kick won 18 of 18 bouts before
/// it, on every level (2027-01-01).
const KICKS_TO_LEARN: f64 = 3.0;
const KICKS_BACK: f64 = 0.9;
const KICKS_SOONER: f64 = 0.6;
const KICK_REMEMBERED: f64 = 8.0;
/// How much a blow to his body must have hurt him, as a share of what the
/// hardest does, for him to fold over it, and for how long he throws nothing
/// then, in seconds, after one only just so hard and how much longer after the
/// hardest (the engine's `winded.rs`).
const FOLDED_BY: f64 = 0.15;
const GETS_AWAY_SECONDS: f64 = 0.5;
const FOLDED_SECONDS: (f64, f64) = (0.5, 1.4);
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
/// How near his middle it goes to one who is down, in body heights, before it kicks him, and
/// how long it waits over him between its blows, at the
/// least, as a share of its level's own wait. (From there on its fighter goes by himself where
/// a kick reaches one who lies on the floor, 0.58: the engine's `World::goes_there_first`.)
const OVER_HIM: f64 = 0.70;
const OVER_HIM_WAIT: f64 = 0.8;
/// How far from his middle it stands to let him get up.
const ROOM_TO_RISE: f64 = 1.10;
/// How much likelier it kicks at one who blocks than in place of a punch, and how long it
/// waits for him to open up where it does, the shortest and the longest, in seconds.
const KICKS_A_BLOCK: f64 = 1.5;
const WAITS_FOR_IT: (f64, f64) = (0.25, 0.6);
/// The simulation's step, in seconds (`rp::Materials::fixed_dt`).
const STEP_SECONDS: f64 = 1.0 / 60.0;
/// How long the other fighter's punching stays on its mind, in seconds:
/// each punch it saw counts one, fading to nothing over this long.
const PRESSURE_SECONDS: f64 = 3.0;
/// Where an opponent who lurks out of reach waits, in body heights: from
/// farther he comes nearer first, and one step in from there is in reach.
const LURKS_AT: f64 = 0.80;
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
const FEINT_REACH: f64 = 0.60;

/// How long it keeps the other fighter's punches in mind to tell a flurry,
/// in seconds, and how many set off in that long make one: two a second,
/// many times a boxer's pace over a bout (elite amateurs throw about 20 a
/// minute; Davis et al. 2015).
const FLURRY_SECONDS: f64 = 2.0;
const FLURRY_PUNCHES: usize = 4;
/// How much sooner it kicks at one who flurries, from out of his fists' reach.
const KICKS_A_FLURRY: f64 = 3.0;
/// From how far, at the nearest, in body heights.
const KICKS_A_FLURRY_FROM: f64 = 0.57;
/// Into a flurry it steps with its block up as it comes into reach, so long after the step
/// is asked for, and behind it goes back after each blow of its own, for so long each
/// time, the shortest and the longest, in seconds. Walking in to punch, and open after it,
/// it took two or three punches each time, and one who stood and hammered PUNCH won 11 of
/// 11 bouts, 18 hits to 4 (2027-01-02).
const COMES_IN_COVERED: f64 = 0.15;
const BEHIND_ITS_BLOCK: (f64, f64) = (0.7, 1.3);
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
/// How far out of a kick's reach the other may stand for it to come in on him as
/// his leg goes back, in body heights.
const FOLLOWS_KICK: f64 = 0.10;

impl Traits {
    /// These, as a fighter of `style` has them.
    fn shaped(self, style: Style) -> Traits {
        let times = |(least, most): (f64, f64), by: f64| (least * by, most * by);
        Traits {
            counter: (self.counter * style.counters).min(0.97),
            cover_up: self.cover_up * style.covers,
            guard: self.guard * style.covers,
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
/// When the second of two punches follows the first, in seconds: no sooner than
/// that is back, since a fighter throws no punch while one is out.
const COMBO_NEXT: (f64, f64) = (0.34, 0.42);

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
    /// How far ahead of its own hips the other's middle is (half way from his hips to
    /// his jaw), in body heights: where to go to one who lies on the floor.
    pub middle: f64,
    /// A punch of the other's landed on it, on its head or body.
    pub hit: bool,
    /// How much of its arms' strength the other fighter has lost, to tiring and to
    /// blocking, from 0 fresh, as the bar under its tag shows it.
    pub their_tiredness: f64,
    /// Punching does not tire the other fighter (a free fight): there is no
    /// waiting for its flurry to end.
    pub tireless: bool,
    /// The last round is running out and the other fighter has landed more
    /// clean punches, as the score and the clock on the screen show.
    pub losing_late: bool,
}

/// What it does on a step: a move it makes, if any, and whether it holds its block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wish {
    pub makes: Option<Move>,
    pub blocks: bool,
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
    /// The last blow to his body that still hurts: how long ago it landed, in
    /// seconds, and how much it hurt, as a share of what the hardest does.
    pub winded: Option<(f64, f64)>,
}

impl Itself {
    /// Whether he is folded over his belly now.
    fn folded(&self) -> bool {
        self.winded.is_some_and(folds_over)
    }
}

/// Whether a kick thrown now at the other fighter as `seen` lands: he stands from where
/// one does, or will, if he is stepping in.
fn kick_lands(seen: Sight) -> bool {
    let coming = match seen.them.step {
        Some(step) if step.forward => STEPS_INTO_KICK * (1.0 - step.progress),
        _ => 0.0,
    };
    (KICKS.0..=KICKS.1).contains(&(seen.apart - coming)) && !seen.low
}

/// Whether a fighter struck on the body `since` seconds ago, by a blow that `hurts`
/// as much as so large a share of the hardest, still stands folded over it.
pub fn folds_over((since, hurts): (f64, f64)) -> bool {
    hurts >= FOLDED_BY && since < FOLDED_SECONDS.0 + FOLDED_SECONDS.1 * hurts
}

/// Something it has decided to do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Planned {
    Make(Move),
    /// Holds its block for so many seconds, watching the other fighter.
    Cover(f64),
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
    /// For how many seconds more it holds its block, throwing nothing.
    covered: f64,
    /// Seconds until it attacks on its own, in reach.
    attack_in: f64,
    /// How often it has kicked the other fighter since he went down.
    kicks_over_him: u32,
    /// Seconds until it may next decide to keep its block up.
    guard_in: f64,
    /// How much the other fighter has punched lately, a punch counting one
    /// and fading.
    pressure: f64,
    /// How many of the other fighter's kicks he remembers.
    kicked_at: f64,
    /// Seconds since the fight began, and when it saw each of the other
    /// fighter's last punches set off, within `FLURRY_SECONDS`.
    clock: f64,
    punches_seen: VecDeque<f64>,
    /// It is letting a fresh fighter punch itself out: it stays out of its
    /// reach while the flurry lasts.
    outlasting: bool,
    /// When it may counter again, and when he may kick again, on `clock`.
    next_counter: f64,
    next_kick: f64,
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
            covered: 0.0,
            attack_in: 0.0,
            kicks_over_him: 0,
            guard_in: 0.0,
            pressure: 0.0,
            kicked_at: 0.0,
            clock: 0.0,
            punches_seen: VecDeque::new(),
            outlasting: false,
            next_counter: 0.0,
            next_kick: 0.0,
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
        self.covered = 0.0;
        self.pressure = 0.0;
        self.punches_seen.clear();
        self.outlasting = false;
        self.next_counter = 0.0;
        self.attack_in = self.between(self.traits.attack_gap);
        self.guard_in = 0.0;
        self.comes_in = self.style.lurks.map_or(0.0, |lurks| self.between(lurks));
        // The rest has cost one who builds up half of what he had.
        self.going *= 0.5;
    }

    /// Lets `dt` seconds pass with `sight` on the screen and itself as
    /// `me` is, and says what it does now.
    pub fn tick(&mut self, dt: f64, sight: Sight, me: Itself) -> Wish {
        if self.level == Level::Dummy {
            return Wish::default();
        }
        if self.seen.len() == MEMORY {
            self.seen.pop_front();
        }
        self.seen.push_back(sight);
        self.steps += 1;
        self.feel(dt, me);
        self.pressure = (self.pressure - dt / PRESSURE_SECONDS).max(0.0);
        self.kicked_at *= (-dt / KICK_REMEMBERED).exp();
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
        let makes = self.act(dt, me);
        Wish {
            makes,
            blocks: self.covered > 0.0 && makes.is_none(),
        }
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
            .any(|decided| matches!(decided.planned, Planned::Make(Move::Punch | Move::Kick)));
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
        let going_out = |sight: Sight| sight.them.kick.is_some_and(|kick| kick.going_out);
        let their_kick_came = going_out(then) && !going_out(now);
        let their_kick = going_out(now) && !going_out(then);
        if their_kick {
            self.kicked_at += 1.0;
        }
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
        // making room or covering up, and throws nothing into it; once the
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
        } else if their_kick && kick_lands(now) && self.notices() {
            // Its arms up in time, if it saw the leg come soon enough.
            if self.chance(self.traits.cover_up) {
                self.cover_up(0.4, 0.7);
            }
        } else if their_kick_came && self.notices() {
            self.answer_kick(now, me);
        } else if their_punch && in_reach && self.notices() {
            if self.flurrying() && self.kicks(now, MEETS_WITH_KICK) {
                self.kick_in(0.0);
                self.goes_behind_its_block();
            } else if self.makes_room_for(now) && self.chance(self.traits.outlast) {
                self.outlast(me);
            } else if !storm && self.counter(now, me) {
                // Too late for this punch: it punches back while that arm is
                // out.
                self.goes_behind_its_block();
            } else if self.flurrying() {
                // Behind its block between counters while a flurry lasts.
                if self.chance(self.traits.storm_cover) {
                    self.cover_up(BEHIND_ITS_BLOCK.0, BEHIND_ITS_BLOCK.1);
                }
            } else if self.chance(self.traits.cover_up * 0.6) {
                // Or it covers up against the next.
                self.cover_up(0.35, 0.6);
            }
        } else if came_back && in_reach && self.notices() && self.chance(0.5) {
            // A punch it saw too late to answer as it came: one more chance
            // as it comes back.
            self.counter(now, me);
        }
        if step_began(true) && self.notices() && self.chance(self.traits.read_step) {
            self.read_step_in(now, me);
        }
        if step_began(false) && self.notices() {
            // It follows a fighter who steps back out of its reach.
            if now.apart + 0.13 > REACH && self.lurks().is_none() && self.chance(0.8) {
                let wait = self.between((0.05, 0.25));
                self.decide(wait, Planned::Make(Move::StepIn));
            }
        }
    }

    /// It was hit: it covers up, makes room, or fires back; in a fresh
    /// fighter's `storm` of punches it fires nothing back, and covers up
    /// instead.
    fn hit_me(&mut self, me: Itself, storm: bool) {
        let draw = self.unit();
        let covers = if storm { 0.8 } else { self.traits.cover_up };
        let gives = covers + 0.2 * self.style.yields;
        if draw < covers {
            self.cover_up(0.5, 0.9);
        } else if draw < gives && me.room_behind {
            self.forget_plan();
            self.decide(0.0, Planned::Make(Move::StepOut));
        } else if draw < gives + self.style.fires_back && !storm {
            self.forget_plan();
            self.decide(0.0, Planned::Make(Move::Punch));
        }
    }

    /// The other fighter steps in: it covers up, a longer or a shorter while,
    /// makes room, or meets it with a punch, or a kick.
    fn read_step_in(&mut self, now: Sight, me: Itself) {
        if self.kicks(now, MEETS_WITH_KICK) {
            let wait = self.between(MEETS_KICK_SECONDS);
            self.kick_in(wait);
            return;
        }
        // Less likely to cover up or give ground the less he does so at all.
        let share = |weight: f64, by: f64| (weight * by).round() as u32;
        let (covers, yields) = (self.style.covers, self.style.yields);
        let choices = [
            (share(40.0, covers), 0u8),
            (share(15.0, covers), 1),
            (share(20.0, yields), 2),
            (25, 3),
        ];
        match self.weighted(&choices) {
            0 => self.cover_up(0.5, 0.8),
            1 => self.cover_up(0.35, 0.55),
            2 if me.room_behind => {
                self.forget_plan();
                self.decide(0.0, Planned::Make(Move::StepOut));
            }
            _ => {
                self.forget_plan();
                self.decide(0.0, Planned::Make(Move::Punch));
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
        let wait = self.between((0.0, 0.05));
        self.decide(wait, Planned::Make(Move::Punch));
        self.next_counter = self.clock + self.between(self.traits.counter_gap);
        true
    }

    /// How far he has learnt to kick back at one who kicks and kicks, from 0 to 1, or to kick
    /// at one who throws punch after punch: 24 of 29 kicks at such a one landed, his arms being
    /// out, and half of them counted, where his own punches were traded one for one
    /// (`print_bouts`, 2027-01-02).
    fn learnt(&self) -> f64 {
        if self.flurrying() {
            return 1.0;
        }
        (self.kicked_at / KICKS_TO_LEARN).min(1.0)
    }

    /// Whether he kicks now that he has the chance to, `times` as likely as in
    /// place of a punch of his own: from where a kick lands, and only once his
    /// last is long enough ago.
    fn kicks(&mut self, seen: Sight, times: f64) -> bool {
        let style = match self.style.kicks {
            never if never <= 0.0 => 0.0,
            own => own.max(self.learnt() * KICKS_BACK),
        };
        let chance = style * self.traits.kicks * times;
        // (At one who flurries he kicks from where the fists hardly reach him meanwhile.)
        let near = self.flurrying() && seen.apart < KICKS_A_FLURRY_FROM;
        // (One who never kicks draws nothing for it.)
        chance > 0.0
            && !near
            && kick_lands(seen)
            && self.clock >= self.next_kick
            && self.chance(chance.min(0.95))
    }

    /// Decides to kick in `wait` seconds, whatever he had decided before.
    fn kick_in(&mut self, wait: f64) {
        self.forget_plan();
        self.decide(wait, Planned::Make(Move::Kick));
        let gap = self.between(self.traits.kick_gap) * (1.0 - KICKS_SOONER * self.learnt());
        self.next_kick = self.clock + wait + gap;
    }

    /// A kick of the other fighter's has come and gone, and he stands on one
    /// leg still: it kicks back, punches, or steps in with a punch where it is out
    /// of its reach, at its level's chance to counter.
    fn answer_kick(&mut self, now: Sight, me: Itself) {
        if self.kicks(now, MEETS_WITH_KICK) {
            self.kick_in(0.0);
            return;
        }
        if now.apart <= REACH {
            self.counter(now, me);
            return;
        }
        let near = now.apart <= KICKS.1 + FOLLOWS_KICK;
        if near && self.clock >= self.next_counter && self.chance(self.traits.counter) {
            self.forget_plan();
            self.decide(0.0, Planned::Make(Move::StepIn));
            let wait = self.between(PICK_PUNCH_SECONDS);
            self.decide(wait, Planned::Make(Move::Punch));
            self.next_counter = self.clock + self.between(self.traits.counter_gap);
        }
    }

    /// Whether it makes room for the fighter it sees: for one who flurries and can tire, if
    /// it ever gives ground. Punch for punch with one who never stops it takes as many as it
    /// lands, and a kick reaches farther than his fists.
    fn makes_room_for(&self, seen: Sight) -> bool {
        self.flurrying() && !seen.tireless && self.style.yields > 0.0
    }

    /// Whether the other fighter is throwing punch after punch: a flurry.
    fn flurrying(&self) -> bool {
        self.punches_seen.len() >= FLURRY_PUNCHES
    }

    /// It lets the fighter flurrying punch itself out: it steps back out of
    /// its reach and stays out while the flurry lasts, or with no room
    /// behind it covers up.
    fn outlast(&mut self, me: Itself) {
        if me.room_behind {
            self.forget_plan();
            self.decide(0.0, Planned::Make(Move::StepOut));
            self.outlasting = true;
        } else {
            self.cover_up(0.6, 1.0);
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
            self.decide(at, Planned::Make(Move::Punch));
            at += self.between(COMBO_NEXT);
        }
        if self.chance(self.style.leaves) {
            self.decide(at - 0.1, Planned::Make(Move::StepOut));
        }
    }

    /// Into a flurry: a step in, its block up as it comes into reach, at its level's chance to
    /// think of it. It picks its punches from behind it (`take_in`).
    fn step_in_covered(&mut self) -> Move {
        if self.chance(self.traits.storm_cover) {
            let seconds = self.between(BEHIND_ITS_BLOCK);
            self.decide(COMES_IN_COVERED, Planned::Cover(seconds));
        }
        Move::StepIn
    }

    /// In a flurry, its blow decided on, it goes back behind its block as that goes out, at its
    /// level's chance to think of it.
    fn goes_behind_its_block(&mut self) {
        if self.flurrying() && self.chance(self.traits.storm_cover) {
            let seconds = self.between(BEHIND_ITS_BLOCK);
            self.decide(0.1, Planned::Cover(seconds));
        }
    }

    /// Holds its block for between `shortest` and `longest` seconds.
    fn cover_up(&mut self, shortest: f64, longest: f64) {
        self.forget_plan();
        let seconds = self.between((shortest, longest));
        self.decide(0.0, Planned::Cover(seconds));
    }

    /// The move it makes this step: what it decided that is due, or, with
    /// nothing to do, what its place in the fight asks.
    fn act(&mut self, dt: f64, me: Itself) -> Option<Move> {
        if me.doing.fallen {
            self.forget_plan();
            return None;
        }
        if me.folded() {
            // He can do nothing but get away.
            self.forget_plan();
            let gets_away = me.room_behind && me.doing.step.is_none();
            return (gets_away && self.chance(dt / GETS_AWAY_SECONDS)).then_some(Move::StepOut);
        }
        self.covered = (self.covered - dt).max(0.0);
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
                Planned::Cover(seconds) => {
                    self.plan.remove(due);
                    self.covered = seconds;
                }
                Planned::Make(makes) => {
                    self.covered = 0.0;
                    if makes == Move::Kick && !kick_lands(self.last) {
                        // The other has gone, or come too near, meanwhile.
                        self.plan.remove(due);
                    } else if free_to(makes, me.doing) {
                        self.plan.remove(due);
                        made = Some(makes);
                    }
                }
                // Nothing goes out, and nothing decided after it, until its
                // patience runs out.
                Planned::Feint => {}
            }
        } else if self.covered == 0.0 && self.plan.is_empty() {
            made = self.on_its_own(dt, me);
        }
        self.attack_in -= dt;
        self.guard_in -= dt;
        // (Any of his punches, but one at a man on the floor, may go to the body.)
        let body = made == Some(Move::Punch) && !self.last.low && self.chance(BODY_SHARE);
        if body {
            Some(Move::BodyPunch)
        } else {
            made
        }
    }

    /// With nothing decided: out of reach it comes in; in reach it punches
    /// or feints when its time comes, keeps its block up for a while now and
    /// then, and makes room when crowded.
    fn on_its_own(&mut self, dt: f64, me: Itself) -> Option<Move> {
        let seen = self.last;
        // Nothing seen yet, as a round begins, it does nothing: what it last
        // saw is then empty, the fighters no distance apart, and it stepped
        // back from that as from a fighter crowding it.
        if self.taken == 0 {
            return None;
        }
        if me.doing.step.is_some() || me.doing.punch.is_some() || me.doing.kick.is_some() {
            return None;
        }
        if seen.low {
            return self.over_him(dt, seen);
        }
        self.kicks_over_him = 0;
        if seen.apart > REACH {
            let flurry = self.makes_room_for(seen);
            let often = if flurry { KICKS_A_FLURRY } else { 1.0 };
            if self.kicks(seen, often * dt / KICKS_SECONDS) {
                self.kick_in(0.0);
                self.goes_behind_its_block();
                return None;
            }
            // Out of a flurry's reach, it waits for the flurry to end, or,
            // once the fighter throwing it has tired, steps in now and then
            // to pick its punches, at its level's `press`.
            if self.outlasting || flurry {
                // (From farther than a kick reaches, it comes as near as that.)
                let picks = seen.their_tiredness >= TIRED
                    && self.chance(dt * self.traits.press / PICK_SECONDS);
                let far = seen.apart > KICKS.1 && self.chance(dt / 0.25);
                return (picks || far).then(|| self.step_in_covered());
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
                    self.decide(wait, Planned::Make(Move::Punch));
                } else {
                    self.attack(wait);
                }
                return Some(Move::StepIn);
            }
            let comes = !they_come && self.chance(dt / 0.25);
            if comes && self.flurrying() {
                return Some(self.step_in_covered());
            }
            return comes.then_some(Move::StepIn);
        }
        if self.lurks().is_some() && me.room_behind && self.chance(dt / SLIPS_SECONDS) {
            return Some(Move::StepOut);
        }
        let presses = self.style.presses;
        if seen.apart > PRESSED_TO && presses > 0.0 && self.chance(dt * presses) {
            return Some(Move::StepIn);
        }
        let make_room = if seen.apart < CROWDED {
            CROWDED_SECONDS
        } else {
            2.5
        };
        let gives = seen.apart < CROWDED || self.style.yields > 0.0;
        if seen.apart < CLOSE && gives && me.room_behind && self.chance(dt / make_room) {
            return Some(Move::StepOut);
        }
        if self.guard_in <= 0.0 {
            self.guard_in = self.between((0.6, 1.4));
            let guard = (self.traits.guard + 0.08 * self.pressure).min(0.8);
            if self.chance(guard) {
                self.covered = self.between((0.5, 1.2));
                return None;
            }
        }
        if self.attack_in > 0.0 {
            return None;
        }
        self.attack_in = self.between(self.traits.attack_gap) * self.pace(me, seen);
        let blocks = seen.them.blocking;
        if self.kicks(seen, if blocks { KICKS_A_BLOCK } else { 1.0 }) {
            self.kick_in(0.0);
            return None;
        }
        // (Nothing is drawn for it against one who never blocks.)
        if blocks && self.chance(0.5) {
            self.attack_in = self.between(WAITS_FOR_IT);
            return None;
        }
        let feint = self.chance(FEINT_SHARE);
        if feint && seen.apart > FEINT_REACH {
            // Nearer first, the feint after the step.
            let wait = self.between((0.6, 0.75));
            self.decide(wait, Planned::Feint);
            return Some(Move::StepIn);
        }
        if !self.style.burst.is_empty() {
            let wait = if feint { FEINT_SECONDS } else { 0.0 };
            self.attack(wait);
            return None;
        }
        if self.chance(self.traits.combo) {
            // Two of them; behind a feint, the second alone.
            let wait = self.between(COMBO_NEXT);
            self.decide(wait, Planned::Make(Move::Punch));
        }
        if feint {
            self.decide(0.0, Planned::Feint);
            return None;
        }
        Some(Move::Punch)
    }

    /// The other lies on the floor, or is on his way there, or up: it walks up to where he lies,
    /// and kicks him there as its time to attack comes, a few times (`Traits::over_him`), and then
    /// steps back and lets him get up.
    fn over_him(&mut self, dt: f64, seen: Sight) -> Option<Move> {
        if self.kicks_over_him >= self.traits.over_him {
            let near = seen.middle < ROOM_TO_RISE;
            return (near && self.chance(dt / CROWDED_SECONDS)).then_some(Move::StepOut);
        }
        if seen.middle > OVER_HIM {
            return self.chance(dt / CROWDED_SECONDS).then_some(Move::StepIn);
        }
        if self.attack_in > 0.0 || self.style.kicks <= 0.0 {
            return None;
        }
        self.attack_in = OVER_HIM_WAIT * self.between(self.traits.attack_gap);
        self.kicks_over_him += 1;
        Some(Move::Kick)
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
        self.covered = 0.0;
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

/// Whether a fighter doing `doing` can make `makes` now: no punch or kick while
/// one of its own is still out, and no step during another, or on one leg.
fn free_to(makes: Move, doing: rp::Doing) -> bool {
    let strikes = doing.punch.is_some() || doing.kick.is_some();
    match makes {
        Move::Kick => !strikes && doing.step.is_none(),
        Move::StepIn | Move::StepOut => doing.step.is_none() && doing.kick.is_none(),
        _ => !strikes,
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

    /// The other fighter's kick, `age` seconds after its key.
    fn kicking(apart: f64, age: f64) -> Sight {
        Sight {
            apart,
            them: rp::Doing {
                kick: Some(rp::Kicking {
                    age,
                    going_out: age < 0.25,
                    landed: false,
                    pushed: 0.0,
                    hit: 0.0,
                    low: 0.0,
                    into_arms: 0.0,
                    felt: 0.0,
                }),
                ..rp::Doing::default()
            },
            ..Sight::default()
        }
    }

    /// Everything an opponent of `level` with `seed` does over the sights
    /// `sights`, a step each, its own fighter standing free with room
    /// behind it.
    fn watch(level: Level, seed: u64, sights: &[Sight]) -> Vec<Wish> {
        watch_him(level, style::PLAIN, seed, sights, |_| None)
    }

    /// The same of one who fights as `who` does, `winded` saying on which steps
    /// a blow to his body hurts him, and how.
    fn watch_him(
        level: Level,
        who: Style,
        seed: u64,
        sights: &[Sight],
        winded: impl Fn(usize) -> Option<(f64, f64)>,
    ) -> Vec<Wish> {
        let mut opponent = Opponent::new(level, who, seed);
        let mut did = Vec::new();
        for (step, &sight) in sights.iter().enumerate() {
            let me = Itself {
                room_behind: true,
                winded: winded(step),
                ..Itself::default()
            };
            did.push(opponent.tick(DT, sight, me));
        }
        did
    }

    /// The moves it made.
    fn acts(did: &[Wish]) -> Vec<Move> {
        did.iter().filter_map(|wish| wish.makes).collect()
    }

    /// The other fighter `apart`, throwing a punch every `every` seconds for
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
                        .filter(|&&act| act == Move::StepOut)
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
            let acts: Vec<Move> = (1..=8)
                .flat_map(|seed| acts(&watch(Level::Hard, seed, &sights)))
                .collect();
            let count = |wanted: Move| acts.iter().filter(|&&act| act == wanted).count();
            (count(Move::StepOut), count(Move::Punch))
        };
        let ((waits, _), (leaves, punches)) = (answers(false), answers(true));
        assert!(
            leaves * 4 < waits && punches > 24,
            "it stepped out {waits} times from arms that tire and {leaves} from arms that do \
             not, which it threw {punches} punches at in 48 seconds"
        );
    }

    /// How many times each opponent of `level` kicks in a minute of `sights`, over
    /// eight seeds, in the order of `style::ALL`.
    fn kicks_a_minute(level: Level, sights: &[Sight]) -> Vec<f64> {
        let minutes = 8.0 * sights.len() as f64 * DT / 60.0;
        let his = |who: Style| {
            (1..=8)
                .map(|seed| {
                    let did = acts(&watch_him(level, who, seed, sights, |_| None));
                    did.iter().filter(|&&act| act == Move::Kick).count() as f64
                })
                .sum::<f64>()
        };
        style::ALL.map(|who| his(who) / minutes).to_vec()
    }

    /// Every opponent the game draws kicks one who stands from where a kick lands
    /// and from nowhere else: not at one too near for it, nor at one who stands out
    /// of its reach. He kicks more the harder his level,
    /// and never one kick right after another. The plain one never does.
    #[test]
    fn they_kick_from_where_a_kick_lands() {
        let second = |apart: f64| vec![standing(apart); 60 * 60];
        let (easy, normal, hard) = (
            kicks_a_minute(Level::Easy, &second(0.52)),
            kicks_a_minute(Level::Normal, &second(0.52)),
            kicks_a_minute(Level::Hard, &second(0.52)),
        );
        println!("kicks a minute: easy {easy:.1?}, normal {normal:.1?}, hard {hard:.1?}");
        for who in 0..style::ALL.len() {
            let name = style::ALL[who].name;
            assert!(hard[who] > 0.0, "{name} never kicks");
            assert!(hard[who] < 20.0, "{name} kicks {:.0} a minute", hard[who]);
        }
        let sum = |kicks: &[f64]| kicks.iter().sum::<f64>();
        assert!(sum(&easy) < sum(&normal) && sum(&normal) < sum(&hard));
        for sights in [second(0.40), second(0.78)] {
            let kicks = kicks_a_minute(Level::Hard, &sights);
            assert_eq!(sum(&kicks), 0.0, "{kicks:?} from {:.2}", sights[0].apart);
        }
        let plain = acts(&watch(Level::Hard, 5, &second(0.52)));
        assert!(!plain.contains(&Move::Kick), "the plain one kicked");
    }

    /// He meets one who steps in with a kick that lands as he arrives: those who like to
    /// kick, now and then, from where the step brings him into its reach, and never from so
    /// far that he is still out of it.
    #[test]
    fn a_kick_meets_a_step_in() {
        let steps = |from: f64| -> Vec<Sight> {
            let step = |at: usize| {
                let progress = at as f64 / 48.0;
                Sight {
                    them: rp::Doing {
                        step: Some(rp::Stepping {
                            forward: true,
                            progress,
                        }),
                        ..rp::Doing::default()
                    },
                    ..standing(from - 0.25 * progress)
                }
            };
            let once = (0..48).map(step).chain(vec![standing(1.2); 132]);
            (0..20).flat_map(|_| once.clone()).collect()
        };
        let near: f64 = kicks_a_minute(Level::Hard, &steps(0.78)).iter().sum();
        let far: f64 = kicks_a_minute(Level::Hard, &steps(1.1)).iter().sum();
        println!("kicks a minute of all who are drawn: {near:.1} from 0.78, {far:.1} from 1.1");
        assert!(
            near > 20.0,
            "{near:.1} kicks a minute meet a step in from 0.78"
        );
        assert_eq!(
            far, 0.0,
            "{far:.1} kicks a minute meet one from 1.1, out of reach"
        );
    }

    /// Kicked at again and again, he kicks back at least twice as often as at one who only
    /// stands there, whoever he is, and the plain one still never does. He forgets it: half a
    /// minute after the last kick he kicks as before.
    #[test]
    fn kicked_at_again_and_again_he_kicks_back() {
        let kicks: Vec<Sight> = (0..60 * 60)
            .map(|step| step % 72)
            .map(|at| match at {
                0..36 => kicking(0.60, at as f64 * DT),
                _ => standing(0.60),
            })
            .collect();
        let stands = vec![standing(0.60); 60 * 60];
        for level in [Level::Easy, Level::Normal, Level::Hard] {
            let sum = |sights: &[Sight]| kicks_a_minute(level, sights).iter().sum::<f64>();
            let (at_him, at_rest) = (sum(&kicks), sum(&stands));
            assert!(
                at_him > 2.0 * at_rest,
                "{level:?}: {at_him:.0} kicks a minute of all of them at one who kicks and \
                 {at_rest:.0} at one who stands"
            );
        }
        let plain = watch_him(Level::Hard, style::PLAIN, 1, &kicks, |_| None);
        assert!(!acts(&plain).contains(&Move::Kick), "the plain one kicks");
        let after: Vec<Sight> = [&kicks[..], &vec![standing(0.60); 90 * 60][..]].concat();
        let late = |sights: &[Sight], from: usize| {
            let did = |who, seed| watch_him(Level::Hard, who, seed, sights, |_| None);
            (style::ALL.iter())
                .flat_map(|&who| (1..=8).map(move |seed| (who, seed)))
                .map(|(who, seed)| {
                    let did = did(who, seed);
                    did[from..]
                        .iter()
                        .filter(|wish| wish.makes == Some(Move::Kick))
                        .count()
                })
                .sum::<usize>() as f64
        };
        let (then, before) = (late(&after, 90 * 60), late(&stands, 0));
        assert!(
            (0.8..1.25).contains(&(then / before)),
            "{then} kicks in the minute half a minute after the last kick, {before} before any"
        );
    }

    /// Folded over a hard kick to his body he throws nothing until he can stand
    /// straight again, and gets away; one that he hardly feels changes nothing.
    #[test]
    fn folded_over_his_belly_he_only_gets_away() {
        let sights = vec![standing(0.52); 240];
        let at = 120;
        let blow =
            |hurts: f64| move |step: usize| (step >= at).then(|| ((step - at) as f64 * DT, hurts));
        for who in style::ALL {
            let mut got_away = 0;
            for seed in 1..=20 {
                let hurt = watch_him(Level::Hard, who, seed, &sights, blow(0.8));
                let folded = at..at + 95;
                let did = acts(&hurt[folded]);
                assert!(
                    did.iter().all(|&act| act == Move::StepOut),
                    "{} {seed}: folded over he did {did:?}",
                    who.name
                );
                got_away += usize::from(!did.is_empty());
                let calm = watch_him(Level::Hard, who, seed, &sights, |_| None);
                let felt = watch_him(Level::Hard, who, seed, &sights, blow(0.05));
                assert_eq!(calm, felt, "{} {seed}", who.name);
            }
            assert!(got_away > 10, "{} got away {got_away} of 20", who.name);
        }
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
        assert!(made.iter().all(|&wish| wish == Wish::default()));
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

    /// At a fighter whose head is down by the floor it throws no punch: it walks up to
    /// where he lies and kicks him there, more often the harder its level, but for the plain
    /// one, who never kicks; after a few kicks it steps back from him; and as the head comes up
    /// it punches again, more often than not within a second and a half.
    #[test]
    fn it_kicks_one_who_lies_there_and_punches_as_he_comes_up() {
        let low = |middle: f64| Sight {
            low: true,
            middle,
            them: rp::Doing {
                fallen: true,
                ..rp::Doing::default()
            },
            ..standing(0.50)
        };
        let mut kicks = Vec::new();
        for level in Level::FIGHTING {
            let (mut punched, mut kicked) = (0, 0);
            for seed in 1..=40 {
                let mut sights = vec![low(0.40); 240];
                sights.extend(vec![standing(0.50); 90]);
                let made = watch(level, seed, &sights);
                let (over, after) = made.split_at(240);
                assert_eq!(acts(over), [], "{level:?} {seed}");
                let share = level.traits().over_him as usize;
                punched += usize::from(acts(after).contains(&Move::Punch));
                let who = style::ALL[seed as usize % style::ALL.len()];
                let did = acts(&watch_him(level, who, seed, &vec![low(0.40); 240], |_| {
                    None
                }));
                let (kicks_now, then) = did.split_at(did.len().min(share));
                assert!(
                    kicks_now.iter().all(|&act| act == Move::Kick)
                        && then.iter().all(|&act| act == Move::StepOut),
                    "{}: no more than {share} kicks, {did:?}",
                    who.name
                );
                kicked += kicks_now.len();
                let far = acts(&watch_him(level, who, seed, &vec![low(0.80); 240], |_| {
                    None
                }));
                assert!(
                    !far.is_empty() && far.iter().all(|&act| act == Move::StepIn),
                    "{}: too far from him, {far:?}",
                    who.name
                );
            }
            assert!(punched > 20, "{level:?} punched {punched} of 40 getting up");
            kicks.push(kicked);
        }
        assert!(
            kicks[0] > 20 && kicks[0] < kicks[1] && kicks[1] < kicks[2],
            "kicks in 160 seconds over one who lies there, easy to hard: {kicks:?}"
        );
    }

    /// It holds its block now and then for no reason, more the harder its level, and for much of
    /// a flurry (the hard one steps out of it instead); it throws nothing meanwhile. The one who
    /// always comes closer holds it less than the plain one does, but in a flurry every one of
    /// the six does for a good part of it.
    #[test]
    fn it_blocks_more_the_harder_it_is() {
        let share = |level: Level, who: Style, sights: &[Sight]| {
            let did: Vec<Wish> = (1..=12)
                .flat_map(|seed| watch_him(level, who, seed, sights, |_| None))
                .collect();
            assert!(did
                .iter()
                .all(|wish| !(wish.blocks && wish.makes.is_some())));
            did.iter().filter(|wish| wish.blocks).count() as f64 / did.len() as f64
        };
        let bold = style::named("GRAVITY").expect("he is one of them");
        for (sights, calm) in [
            (vec![standing(0.50); 600], true),
            (flurry(0.50, 0.4, 10.0), false),
        ] {
            let shares = Level::FIGHTING.map(|level| share(level, style::PLAIN, &sights));
            println!("blocks {shares:.2?} of the time, easy to hard");
            if calm {
                assert!(shares[0] > 0.02 && shares[0] < shares[1] && shares[1] < shares[2]);
            } else {
                assert!(shares.iter().all(|share| (0.2..0.7).contains(share)));
            }
            if calm {
                assert!(share(Level::Hard, bold, &sights) < shares[2]);
            } else {
                let each = style::ALL.map(|who| share(Level::Hard, who, &sights));
                println!("{each:.2?} of a flurry, each on hard");
                assert!(each.iter().all(|share| *share > 0.2), "{each:.2?}");
            }
        }
    }

    /// Against one who blocks it punches less than at one who stands, for it waits for him to
    /// open up, and kicks more.
    #[test]
    fn against_a_block_it_punches_less_and_kicks_more() {
        let blocking = |blocking: bool| Sight {
            them: rp::Doing {
                blocking,
                ..rp::Doing::default()
            },
            ..standing(0.52)
        };
        let count = |blocks: bool, wanted: Move| {
            let sights = vec![blocking(blocks); 60 * 60];
            (style::ALL.iter())
                .flat_map(|&who| (1..=6).map(move |seed| (who, seed)))
                .map(|(who, seed)| {
                    let did = acts(&watch_him(Level::Hard, who, seed, &sights, |_| None));
                    did.iter().filter(|&&act| act == wanted).count()
                })
                .sum::<usize>()
        };
        let punches = [false, true].map(|blocks| count(blocks, Move::Punch));
        let kicks = [false, true].map(|blocks| count(blocks, Move::Kick));
        assert!(
            punches[1] * 10 < punches[0] * 9 && kicks[1] > kicks[0],
            "standing and blocking: {punches:?} punches, {kicks:?} kicks"
        );
    }

    /// Out of reach it only comes in: it throws no punch that would fall
    /// short.
    #[test]
    fn out_of_reach_it_steps_in() {
        let acts = acts(&watch(Level::Normal, 3, &vec![standing(0.78); 30 * 60]));
        assert!(!acts.is_empty(), "it never stepped in");
        assert!(
            acts.iter().all(|&act| act == Move::StepIn),
            "out of reach it did {acts:?}"
        );
    }

    /// In reach of a fighter doing nothing it punches, more often the harder it
    /// is.
    #[test]
    fn in_reach_it_punches_more_often_the_harder_it_is() {
        let sights = vec![standing(0.55); 120 * 60];
        let mut punches = Vec::new();
        for level in Level::FIGHTING {
            let acts = acts(&watch(level, 11, &sights));
            punches.push(acts.iter().filter(|&&act| act == Move::Punch).count());
        }
        assert!(
            0 < punches[0] && punches[0] < punches[1] && punches[1] < punches[2],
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
                let made = opponent.tick(DT, standing(apart), me).makes;
                let feint = opponent.plan.len() > planned
                    && opponent
                        .plan
                        .last()
                        .is_some_and(|last| last.planned == Planned::Feint);
                shown += usize::from(feint);
                stepped_in += usize::from(feint && made == Some(Move::StepIn));
                punches += usize::from(made == Some(Move::Punch));
            }
            (shown, stepped_in, punches)
        };
        let (shown, stepped_in, punches) = feints(0.46);
        assert!(
            stepped_in == 0 && 8 * shown > punches && 2 * shown < punches,
            "in close: {shown} feints, {stepped_in} with a step in, {punches} punches"
        );
        let (shown, stepped_in, _) = feints(0.5 * (FEINT_REACH + REACH));
        assert!(
            shown > 0 && stepped_in == shown,
            "farther out: {shown} feints, {stepped_in} with a step in"
        );
    }

    /// Hit, it covers up, makes room, or fires back, at its level's chances:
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
            .filter(|&seed| {
                acts(&watch(Level::Normal, seed, &sights)[at..]).contains(&Move::StepIn)
            })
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
        assert!(!free_to(Move::StepOut, stepping));
        assert!(free_to(Move::Punch, stepping));
        let punching = punching(0.6, 0.05).them;
        assert!(!free_to(Move::Punch, punching));
        assert!(free_to(Move::StepIn, punching));
    }
}
