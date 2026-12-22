//! A fight: two fighters on the engine, seen from the side and facing each
//! other, the left one driven by its player's moves, and the right by a
//! second player's, or by the computer opponent while nobody plays it
//! (`opponent.rs`). The moves are the engine's: a jab, a cross, a step in
//! and a step back, and, held, a block, a duck, and a lean back. A punch
//! goes through the other fighter's open hands and lands on its head; a
//! held block stops it on the forearms. Blows hurt the fighters as they
//! hurt bodies in the sandbox, and a blow that turns the head hard enough
//! knocks a fighter out (the engine's `knockout.rs`): it goes down, lies
//! limp for longer the harder the blow, and gets up on its own, as a fighter
//! that falls does (the engine's `rise.rs`). The fight is a bout of rounds
//! (`bout.rs`): a fighter knocked down gets a referee's count while the
//! other goes back to its corner, and is knocked out if still down at ten;
//! three knockdowns end the bout; otherwise more clean punches wins when the
//! last round ends. Between rounds both fighters go back to their corners.
//! Once it is over the players may keep fighting, or start afresh, by hand.
//!
//! Kept going, a fight is free (`Game::keep_fighting`): no rounds, no count,
//! no winner, and arms that never tire, for the fun of it (the user's idea,
//! 2026-12-22). Against the dummy (`Level::Dummy`) it is so from the start.

use realistic_physics as rp;
use rp::scenarios::SCENARIO_WIDTH;

use crate::bout::{self, Bell, Bout, Outcome, Rules};
use crate::camera::Camera;
use crate::controls::{Act, Hold};
use crate::opponent::{self, Fighters, Itself, Level, Opponent, Sight};
use crate::pacing::Pacing;
use crate::page::{self, Moment};

/// The fighter standing on the left, whom a player alone plays.
pub const LEFT: usize = 0;
/// The fighter standing on the right, a second player's or the computer
/// opponent's.
pub const RIGHT: usize = 1;

/// How long the right fighter's keys may rest before the computer opponent
/// takes it back from a second player, in seconds.
pub const SECOND_PLAYER_IDLE: f64 = 10.0;

/// How far from the ring's middle a fighter may stand, in body heights
/// between the middle and its hips: two steps back from where it starts.
/// A step back that would carry it past the ring's edge is not taken.
pub const RING_HALF: f64 = 0.66;
/// How far a step carries a fighter, in body heights, as the engine steps
/// it (its `mover.rs`).
const STEP: f64 = 0.13;
/// The same for the fighters the engine's movement AI moves, whose steps are
/// longer (its `one_ai::STEP_PLACE`): with a hand-written fighter's ring and
/// step, a second step back from where they start would have been refused
/// (2026-12-21, the user: "the AI would not want to step back"). A fighter
/// that far out still stands clear of the world's sides, 1.13 from its middle.
const AI_RING_HALF: f64 = 0.80;
const AI_STEP: f64 = 0.17;

/// How long real boxers rest between rounds, in seconds: a break rests the
/// arms of the fighters the engine's movement AI moves as long as that,
/// however short it is on the clock.
const BOXERS_BREAK: f64 = 60.0;

/// What the opponent knows of the fighters' bodies, by who moves them.
fn fighters(materials: &rp::Materials) -> Fighters {
    if materials.fighters_by_ai {
        opponent::BY_AI
    } else {
        opponent::BY_HAND
    }
}

/// Something a fighter's player feels through a controller that rumbles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feel {
    /// The fighter's punch landed clean, on the head or the body.
    Landed(usize),
    /// The fighter was hit clean.
    Hit(usize),
    /// The fighter was knocked down.
    Down(usize),
}

impl Feel {
    /// The fighter whose player feels it.
    pub fn fighter(self) -> usize {
        match self {
            Feel::Landed(fighter) | Feel::Hit(fighter) | Feel::Down(fighter) => fighter,
        }
    }
}

/// The game's version as players see it: v0.2 for 0.2.0, v0.1.2 for 0.1.2.
pub fn version_label() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match version.strip_suffix(".0") {
        Some(short) if short.matches('.').count() == 1 => format!("v{short}"),
        _ => format!("v{version}"),
    }
}

/// A fight and everything that drives it.
pub struct Game {
    pub world: rp::World,
    /// The skin's silhouette edge, which the fighters are drawn with.
    pub rim: rp::draw::SkinRim,
    /// How much of the ring the screen shows, following the fighters.
    pub camera: Camera,
    /// Where everything was before the last step, and where it really is
    /// while a frame draws it between the two.
    earlier: rp::MotionSnapshot,
    actual: rp::MotionSnapshot,
    /// How many steps each frame runs (`pacing.rs`).
    pacing: Pacing,
    pub running: bool,
    /// The sound is switched off.
    pub muted: bool,
    /// The moves each fighter's player pressed since the last step, in
    /// [`Act::ALL`]'s order.
    acts: [[bool; 4]; 2],
    /// The moves each fighter's player holds, in [`Hold::ALL`]'s order, and
    /// what each fighter was last told to hold.
    holds: [[bool; 3]; 2],
    told: [[bool; 3]; 2],
    /// The step each fighter's player holds, on its key, its button, or a
    /// controller, which it keeps taking, a step at a time, while it is held.
    walking: [Option<Act>; 2],
    /// What the fighters' players have felt since the last frame took it.
    feels: Vec<Feel>,
    opponent: Opponent,
    /// How long since a second player last pressed the right fighter's
    /// keys, in seconds; none while nobody has.
    second_player: Option<f64>,
    /// The names typed on the phones that play the fighters, for their
    /// tags; none for a fighter no phone plays.
    names: [Option<String>; 2],
    /// What the next fight's opponent's decisions follow from.
    seed: u64,
    /// The rounds, the clean punches, and how the fight ended.
    pub bout: Bout,
    /// Where each fighter stood as the fight began, across the world: its
    /// corner, where it goes back between rounds.
    corners: [f64; 2],
    /// The settings the world was built on, for the next fight.
    materials: rp::Materials,
}

impl Game {
    /// Two fighters ready to fight a bout against an opponent of `level`,
    /// its decisions following from `seed`. The engine keeps its solver's
    /// work from each substep's first pass for the others
    /// (`reuse_soft_work`): the same fight to the last bit, each step about
    /// a sixth quicker for one fight played alone, as here. The bout trial
    /// plays its many bouts at once without it, where the work kept would
    /// crowd the memory they share.
    #[cfg(test)]
    pub fn new(seed: u64, level: Level) -> Game {
        Game::chosen(seed, level, false)
    }

    /// That game, its fighters moved by the engine's movement AI if
    /// `ai_moves` (`rp::Materials::fighters_by_ai`, chosen on the page's
    /// start card): they stand, step, jab, and cross as recorded people
    /// did, and take no notice of a block, a duck, or a lean back, which no
    /// AI has learned yet.
    pub fn chosen(seed: u64, level: Level, ai_moves: bool) -> Game {
        let materials = rp::Materials {
            reuse_soft_work: true,
            fighters_by_ai: ai_moves,
            ..rp::Materials::default()
        };
        Game::with(seed, level, Rules::default(), materials)
    }

    /// A fight of `rules` on the engine's settings `materials`: for tests
    /// and films with short rounds, and tests that lower the knockout limit
    /// as the engine's own tests do.
    pub fn with(seed: u64, level: Level, rules: Rules, materials: rp::Materials) -> Game {
        let world = new_fighters(materials.clone());
        let mut earlier = rp::MotionSnapshot::default();
        world.capture_motion(&mut earlier);
        let corners = [LEFT, RIGHT].map(|fighter| world.fighter_stands(fighter).unwrap_or(0.0));
        let mut bout = Bout::new(rules);
        if materials.fighters_by_ai {
            bout.counting = bout::AI_COUNTING_SPEED;
        }
        let mut game = Game {
            rim: rp::draw::SkinRim::of(&world),
            camera: Camera::default(),
            world,
            earlier,
            actual: rp::MotionSnapshot::default(),
            pacing: Pacing::default(),
            running: true,
            muted: false,
            acts: [[false; 4]; 2],
            holds: [[false; 3]; 2],
            told: [[false; 3]; 2],
            walking: [None; 2],
            feels: Vec::new(),
            opponent: Opponent::new(level, seed).with(fighters(&materials)),
            second_player: None,
            names: [None, None],
            seed,
            bout,
            corners,
            materials,
        };
        if level == Level::Dummy {
            game.go_free();
            page::tell(Moment::Dummy);
        }
        game
    }

    /// The distances its fighters fight at and how they tire, for the bout
    /// trial.
    #[cfg(test)]
    pub fn fighters(&self) -> Fighters {
        fighters(&self.materials)
    }

    /// How the fight ended and how many seconds ago, once it has.
    pub fn outcome(&self) -> Option<(Outcome, f64)> {
        self.bout.outcome()
    }

    /// The computer opponent's level.
    pub fn level(&self) -> Level {
        self.opponent.level()
    }

    /// Whether the engine's movement AI moves the fighters, which have no
    /// block, duck, or lean back (`Game::chosen`).
    pub fn ai_moves(&self) -> bool {
        self.materials.fighters_by_ai
    }

    /// The fight afresh: unhurt fighters where they first stood, the first
    /// round to come, against an opponent of `level`. A second player
    /// playing keeps playing, and phone players keep their names.
    pub fn restart_at(&mut self, level: Level) {
        let second_player = self.second_player;
        let names = std::mem::take(&mut self.names);
        let muted = self.muted;
        let (rules, materials) = (self.bout.rules, self.materials.clone());
        *self = Game::with(self.seed.wrapping_add(1), level, rules, materials);
        self.second_player = second_player;
        self.names = names;
        self.muted = muted;
        page::tell(Moment::Restart);
    }

    /// The fight afresh against an opponent of the same level.
    pub fn restart(&mut self) {
        self.restart_at(self.level());
    }

    /// The players keep fighting once the fight is over: it goes on as a free
    /// one from where the fighters stand, hurt as they are, their arms fresh
    /// again. A fight still under way goes on as it is.
    pub fn keep_fighting(&mut self) {
        if self.outcome().is_some() {
            self.go_free();
            page::tell(Moment::KeepFighting);
        }
    }

    /// The fight is a free one from here on (`Bout::go_free`): both fighters'
    /// arms are fresh and never tire, in this world alone, so that the next
    /// fight tires them as ever, and the opponent begins with nothing on its
    /// mind.
    fn go_free(&mut self) {
        self.bout.go_free();
        self.opponent.new_round();
        for fighter in [LEFT, RIGHT] {
            self.world.rest_arms(fighter, f64::INFINITY);
        }
        self.world
            .set_setting("muscle_fatigue", "0")
            .expect("the engine's setting for how fast arms tire");
    }

    /// `fighter`'s player presses for `act`, made on the next step.
    pub fn press(&mut self, fighter: usize, act: Act) {
        self.acts[fighter][act.index()] = true;
        self.played(fighter);
        if fighter == LEFT {
            page::tell(match act {
                Act::Jab | Act::Cross => Moment::Punch,
                Act::StepIn | Act::StepOut => Moment::Step,
            });
        }
    }

    /// Whether `fighter`'s player holds `hold` now.
    pub fn hold(&mut self, fighter: usize, hold: Hold, held: bool) {
        self.holds[fighter][hold.index()] = held;
        if held {
            self.played(fighter);
            if fighter == LEFT {
                page::tell(match hold {
                    Hold::Block => Moment::Block,
                    Hold::Duck => Moment::Duck,
                    Hold::Lean => Moment::Lean,
                });
            }
        }
    }

    /// Whether `fighter`'s player holds a step, on its key, its button, or a
    /// controller, toward the other fighter or away from it: the fighter
    /// keeps stepping that way, a step at a time, while it is held (toward
    /// wins if both are).
    pub fn walk(&mut self, fighter: usize, toward: bool, away: bool) {
        self.walking[fighter] = if toward {
            Some(Act::StepIn)
        } else if away {
            Some(Act::StepOut)
        } else {
            None
        };
        if self.walking[fighter].is_some() {
            self.played(fighter);
        }
    }

    /// What the fighters' players felt since this was last asked: punches
    /// landed and taken clean, and knockdowns, for the controllers to rumble.
    pub fn take_feels(&mut self) -> Vec<Feel> {
        std::mem::take(&mut self.feels)
    }

    /// Each fighter whose player holds a step takes its next step once the
    /// last is done, unless a step back would leave the ring.
    fn keep_walking(&mut self) {
        for fighter in [LEFT, RIGHT] {
            let Some(act) = self.walking[fighter] else {
                continue;
            };
            let free = self
                .world
                .fighter_doing(fighter)
                .is_some_and(|doing| doing.step.is_none() && !doing.fallen);
            let pressed =
                self.acts[fighter][Act::StepIn.index()] || self.acts[fighter][Act::StepOut.index()];
            if free && !pressed && (act == Act::StepIn || self.room_behind(fighter)) {
                self.press(fighter, act);
            }
        }
    }

    /// A second player takes the right fighter, as pressing its keys does:
    /// for the capture mode's scripts and the tests.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub fn second_player_joins(&mut self) {
        self.played(RIGHT);
    }

    /// A player pressed `fighter`'s keys or buttons: the right fighter's
    /// make a second player its player.
    fn played(&mut self, fighter: usize) {
        if fighter == RIGHT {
            if !self.second_player_plays() {
                page::tell(Moment::SecondPlayer);
            }
            self.second_player = Some(0.0);
        }
    }

    /// Whether a second player plays the right fighter now, rather than the
    /// computer opponent.
    pub fn second_player_plays(&self) -> bool {
        self.second_player
            .is_some_and(|idle| idle < SECOND_PLAYER_IDLE)
    }

    /// The names typed on the phones that play the fighters
    /// (`page::pad_name`), each frame: none for a fighter no phone plays. A
    /// phone playing the right fighter keeps it a second player's while it
    /// is connected, even while its player stands still, so the computer
    /// never takes over from a phone.
    pub fn set_phones(&mut self, names: [Option<String>; 2]) {
        if names[RIGHT].is_some() {
            self.played(RIGHT);
        }
        self.names = names;
    }

    /// The name of the phone player who plays `fighter`, if a phone does.
    pub fn phone_name(&self, fighter: usize) -> Option<&str> {
        self.names[fighter].as_deref()
    }

    /// How far apart the fighters stand, in body heights between their
    /// hips.
    pub fn apart(&self) -> f64 {
        let stands = |fighter| self.world.fighter_stands(fighter).unwrap_or(0.0);
        (stands(RIGHT) - stands(LEFT)).abs() / rp::world_frame().height
    }

    /// Where `fighter` stands across the ring, in body heights from its
    /// middle, the left side below 0: the step it is taking counted as taken
    /// (the engine's `World::fighter_stands`).
    pub fn stands(&self, fighter: usize) -> f64 {
        self.world.fighter_stands(fighter).map_or(0.0, |stands| {
            (stands - SCENARIO_WIDTH * 0.5) / rp::world_frame().height
        })
    }

    /// Whether `fighter` has room in the ring for a step back.
    pub fn room_behind(&self, fighter: usize) -> bool {
        let Some(stands) = self.world.fighter_stands(fighter) else {
            return false;
        };
        let out = (stands - SCENARIO_WIDTH * 0.5).abs() / rp::world_frame().height;
        let (half, step) = self.ring();
        out + step <= half
    }

    /// How far from the ring's middle a fighter may stand, and how far a step
    /// carries it, in body heights, for whoever moves the fighters.
    fn ring(&self) -> (f64, f64) {
        if self.materials.fighters_by_ai {
            (AI_RING_HALF, AI_STEP)
        } else {
            (RING_HALF, STEP)
        }
    }

    /// Runs the simulation steps a frame `frame_dt` seconds long brings,
    /// each at the engine's fixed step, `hear` hearing each, and returns how
    /// many it ran (`pacing.rs`).
    pub fn advance(&mut self, frame_dt: f64, mut hear: impl FnMut(&rp::World)) -> u32 {
        if !self.running {
            return 0;
        }
        let steps = self.pacing.steps(frame_dt, self.world.materials().fixed_dt);
        for _ in 0..steps {
            self.step();
            hear(&self.world);
        }
        steps
    }

    /// Tells the frames' pacing how long this frame's work took, its steps
    /// and drawing, in seconds: whether frames have time to spare decides how
    /// many steps the next may run (`pacing.rs`).
    pub fn worked(&mut self, seconds: f64) {
        self.pacing.worked(seconds);
    }

    /// What the computer opponent sees of the fight now: how far apart the
    /// fighters stand, what the left fighter is doing, and which of its
    /// punches landed on the right fighter on the last step.
    fn sight(&self) -> Sight {
        let landed = self.world.landed_punches();
        let on_it = |clean: bool| {
            landed
                .iter()
                .any(|punch| punch.on == RIGHT && bout::clean(punch.struck) == clean)
        };
        Sight {
            apart: self.apart(),
            them: self.world.fighter_doing(LEFT).unwrap_or_default(),
            hit: on_it(true),
            blocked: on_it(false),
            hit_body: landed
                .iter()
                .any(|punch| punch.on == RIGHT && punch.struck == rp::Struck::Body),
            their_tiredness: self.tiredness(LEFT),
            tireless: self.bout.free(),
        }
    }

    /// How much of `fighter`'s arms' strength it has lost to tiring, from 0
    /// fresh: what the bar under its tag shows (the engine's `fatigue.rs`).
    pub fn tiredness(&self, fighter: usize) -> f64 {
        self.world
            .fighter_stamina(fighter)
            .map_or(0.0, |stamina| 1.0 - stamina.both())
    }

    /// Between rounds both fighters go back to their corners, a step at a
    /// time, and stand there with their guards let go of; nobody's moves
    /// count.
    fn walk_to_corners(&mut self) {
        for fighter in [LEFT, RIGHT] {
            self.walk_to(fighter, self.corners[fighter]);
        }
    }

    /// While the other fighter is down, `fighter` goes back to the ring's
    /// edge on its side, as a boxer goes to a neutral corner while the
    /// referee counts, out of the way of the fighter getting up. Sent to
    /// where it began the fight instead, a step out of the other's reach, it
    /// stood over the fighter down, which got up under it.
    fn walk_to_neutral_corner(&mut self, fighter: usize) {
        let side = if fighter == LEFT { -1.0 } else { 1.0 };
        let (half, step) = self.ring();
        let edge = SCENARIO_WIDTH * 0.5 + side * (half - 0.5 * step) * rp::world_frame().height;
        self.walk_to(fighter, edge);
    }

    /// `fighter` goes to `place` across the world, a step at a time, and
    /// stands there with its guard let go of; its player's moves do not
    /// count.
    fn walk_to(&mut self, fighter: usize, place: f64) {
        self.acts[fighter] = [false; 4];
        self.holds[fighter] = [false; 3];
        let (Some(stands), Some(doing)) = (
            self.world.fighter_stands(fighter),
            self.world.fighter_doing(fighter),
        ) else {
            return;
        };
        if doing.fallen || doing.step.is_some() || doing.lean > 0.2 || doing.duck > 0.2 {
            return;
        }
        let height = rp::world_frame().height;
        let middle = SCENARIO_WIDTH * 0.5;
        // How far nearer the ring's middle than that place it stands.
        let ahead = ((place - middle).abs() - (stands - middle).abs()) / height;
        let (_, step) = self.ring();
        if ahead > 0.5 * step {
            self.acts[fighter][Act::StepOut.index()] = true;
        } else if ahead < -0.5 * step {
            self.acts[fighter][Act::StepIn.index()] = true;
        }
    }

    /// One simulation step: the players' and the computer opponent's moves,
    /// then the world moving on, the bout's clock and count, and the camera
    /// following it. Returns the moves the step gave the engine, each with
    /// its fighter, which a bout recorded and replayed (`step_moves`) plays
    /// step for step.
    pub fn step(&mut self) -> Vec<(usize, rp::Move)> {
        let dt = self.world.materials().fixed_dt;
        if let Some(idle) = &mut self.second_player {
            *idle += dt;
        }
        self.keep_walking();
        if matches!(self.bout.stage(), bout::Stage::Break(_)) {
            self.walk_to_corners();
        } else if let Some(count) = self.bout.count() {
            // The referee counts over the fighter down, which gets up on its
            // own, while the other waits in its corner.
            self.acts[count.down] = [false; 4];
            self.holds[count.down] = [false; 3];
            self.walk_to_neutral_corner(1 - count.down);
        } else if !self.second_player_plays() {
            // Once the fight is over the opponent stops, its guard let go
            // of, and stands in its stance.
            if self.bout.outcome().is_some() {
                self.holds[RIGHT] = [false; 3];
            } else if self.bout.free() && self.world.fighter_fallen(LEFT) {
                // Nobody counts in a free fight, but the opponent gives the
                // player the same room to get up, and starts afresh after.
                self.opponent.new_round();
                self.walk_to_neutral_corner(RIGHT);
            } else {
                let me = Itself {
                    doing: self.world.fighter_doing(RIGHT).unwrap_or_default(),
                    room_behind: self.room_behind(RIGHT),
                    tiredness: self.tiredness(RIGHT),
                };
                let wish = self.opponent.tick(dt, self.sight(), me);
                self.holds[RIGHT] = wish.holds;
                if let Some(act) = wish.act {
                    self.acts[RIGHT][act.index()] = true;
                }
            }
        }
        // Every move reaches the engine in the step's input, a hold's start
        // and end too: the step notes which arms already lie across the
        // other fighter before any move changes what they do, and two
        // fighters stepping in at once share the room between them.
        let mut moves: Vec<(usize, rp::Move)> = Vec::new();
        for fighter in [LEFT, RIGHT] {
            // A punch opens the guard until it is back, for either fighter:
            // the forearm that stays up beside a punch otherwise stopped
            // every answer, and blocking while punching beat every level of
            // the opponent, which drops its guard to punch.
            let punching = self.acts[fighter][Act::Jab.index()]
                || self.acts[fighter][Act::Cross.index()]
                || self
                    .world
                    .fighter_doing(fighter)
                    .is_some_and(|doing| doing.punch.is_some());
            for hold in Hold::ALL {
                let held = self.holds[fighter][hold.index()] && !(hold == Hold::Block && punching);
                if held != self.told[fighter][hold.index()] {
                    self.told[fighter][hold.index()] = held;
                    let made = match hold {
                        Hold::Block => rp::Move::Block(held),
                        Hold::Duck => rp::Move::Duck(held),
                        Hold::Lean => rp::Move::LeanBack(held),
                    };
                    moves.push((fighter, made));
                }
            }
            let acts = std::mem::take(&mut self.acts[fighter]);
            let pressed = |act: Act| acts[act.index()];
            let step = if pressed(Act::StepIn) {
                Some(rp::Move::StepIn)
            } else if pressed(Act::StepOut) && self.room_behind(fighter) {
                Some(rp::Move::StepOut)
            } else {
                None
            };
            let punch = if pressed(Act::Jab) {
                Some(rp::Move::Jab)
            } else if pressed(Act::Cross) {
                Some(rp::Move::Cross)
            } else {
                None
            };
            moves.extend(
                [step, punch]
                    .into_iter()
                    .flatten()
                    .map(|made| (fighter, made)),
            );
        }
        // Each fighter is told at most three holds, a step, and a punch.
        debug_assert!(moves.len() <= rp::MOVES_A_STEP);
        self.step_world(&moves);
        moves
    }

    /// One simulation step with exactly `moves` given to the engine, as a
    /// step recorded from a bout gave them (`last_moves`): neither player's
    /// keys nor the computer opponent play, and the game's rules change
    /// none of them, so a recorded bout plays again step for step as it
    /// did. The bout's clock and count and the camera go on as in `step`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn step_moves(&mut self, moves: &[(usize, rp::Move)]) {
        self.step_world(moves);
    }

    /// The world moving on a step with `moves`, then the bout's clock and
    /// count and the camera following it.
    fn step_world(&mut self, moves: &[(usize, rp::Move)]) {
        let dt = self.world.materials().fixed_dt;
        let mut input = rp::InputState::default();
        for (slot, &made) in input.moves.iter_mut().zip(moves) {
            *slot = Some(made);
        }
        self.world.capture_motion(&mut self.earlier);
        self.world.step(dt, &input, SCENARIO_WIDTH);
        self.rim.refresh(&self.world);
        self.camera.follow(&self.world, dt);
        let down = [LEFT, RIGHT].map(|fighter| self.world.fighter_fallen(fighter));
        for punch in self.world.landed_punches() {
            if bout::clean(punch.struck) {
                self.feels
                    .extend([Feel::Landed(punch.by), Feel::Hit(punch.on)]);
            }
        }
        if self.ai_moves() && matches!(self.bout.stage(), bout::Stage::Break(_)) {
            // The break's seconds each rest the arms as their share of a
            // boxer's minute does. Left to the seconds alone, a break gave
            // back one or two points in a hundred of the arms' strength, the
            // stance working them all the while, and by the third round the
            // punches hurt nobody (2026-12-22).
            let seconds = dt * BOXERS_BREAK / self.bout.rules.break_seconds;
            for fighter in [LEFT, RIGHT] {
                self.world.rest_arms(fighter, seconds);
            }
        }
        let bell = self.bout.tick(dt, self.world.landed_punches(), down);
        match bell {
            Some(Bell::BoutOver) => {
                if matches!(self.bout.outcome(), Some((Outcome::KnockedOut { .. }, _))) {
                    page::tell(Moment::Knockout);
                }
            }
            // The fight goes on after a count, or a round begins: the
            // opponent starts afresh.
            Some(Bell::RoundBegins(_) | Bell::Box) => self.opponent.new_round(),
            Some(Bell::Knockdown(fighter)) => self.feels.push(Feel::Down(fighter)),
            Some(Bell::RoundOver(_)) | None => {}
        }
    }

    /// Moves everything to where this frame shows it, between the last two
    /// steps, so it moves as smoothly as the screen refreshes; `restore`
    /// puts it back before the world steps again.
    pub fn blend(&mut self) {
        let alpha = self.pacing.between(self.world.materials().fixed_dt);
        self.world
            .blend_motion(&self.earlier, alpha, &mut self.actual);
    }

    /// Puts everything back where it really is after `blend`.
    pub fn restore(&mut self) {
        self.world.restore_motion(&self.actual);
    }
}

/// Two unhurt fighters facing each other, a step out of each other's reach,
/// the right built as the left's mirror image. The engine builds a fighter
/// for these settings once, which takes half a second and more, and makes
/// every later fight's two from it (its `kept.rs`), so only the first fight
/// waits for them.
fn new_fighters(materials: rp::Materials) -> rp::World {
    rp::create_side_fighters(materials)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(game: &mut Game, count: usize) {
        for _ in 0..count {
            game.step();
        }
    }

    /// A fight between two players, so that the right fighter moves only as
    /// the test says, with the left fighter a step in, in reach.
    fn in_reach() -> Game {
        let mut game = Game::new(1, Level::Normal);
        game.second_player_joins();
        game.press(LEFT, Act::StepIn);
        steps(&mut game, 30);
        game.second_player_joins();
        game
    }

    /// A fight whose fighters the engine's movement AI moves, between two
    /// players, so that the right fighter moves only as the test says.
    fn moved_by_ai(rules: Rules) -> Game {
        let materials = rp::Materials {
            reuse_soft_work: true,
            fighters_by_ai: true,
            ..rp::Materials::default()
        };
        let mut game = Game::with(1, Level::Normal, rules, materials);
        game.second_player_joins();
        game
    }

    /// The player walks in on the other fighter, a step pressed every half
    /// second, until it stops short of it, the distance read only between
    /// steps: read during one, with the step counted as taken, a fighter the
    /// one AI moves read 0.55 apart and stood 0.65 once its step was over.
    fn walk_in(game: &mut Game) {
        for _ in 0..16 {
            let stepping = game
                .world
                .fighter_doing(LEFT)
                .is_some_and(|doing| doing.step.is_some());
            if game.apart() < 0.56 {
                if !stepping {
                    break;
                }
                // Near enough already: let the step end rather than press
                // another. Pressed again mid-step, the faster steps of engine
                // v0.24's AI carried its fighter into the other's, 0.13 body
                // heights apart, where the two tangled and it fell.
            } else {
                game.press(LEFT, Act::StepIn);
            }
            steps(game, 30);
            game.second_player_joins();
        }
        steps(game, 60);
    }

    /// With the AI moving the fighters, the player walks in on a fighter
    /// standing still, stopping short of it, and its cross lands and counts,
    /// hard enough for the AI's own punches (`bout::AI_COUNTING_SPEED`);
    /// a block, which no AI has learned, changes nothing. (Left out for the
    /// AIs of engines v0.23 and v0.24, of which one fell walking in and the
    /// other stopped nearer than asked.)
    #[test]
    fn with_ai_moves_a_cross_lands_and_counts() {
        let mut game = moved_by_ai(Rules::default());
        assert!(game.ai_moves());
        // The AI takes the fighters after a second standing in their stance.
        steps(&mut game, 70);
        walk_in(&mut game);
        assert!(
            (0.48..0.58).contains(&game.apart()),
            "walked in, the fighters stand {:.2} body heights apart",
            game.apart()
        );
        game.hold(RIGHT, Hold::Block, true);
        steps(&mut game, 2);
        assert!(
            !game
                .world
                .fighter_doing(RIGHT)
                .is_some_and(|doing| doing.blocking),
            "a fighter the AI moves blocked"
        );
        game.press(LEFT, Act::Cross);
        steps(&mut game, 90);
        assert!(
            game.bout.clean()[LEFT] >= 1,
            "the cross did not count: clean punches {:?}",
            game.bout.clean()
        );
        assert!(!game.world.fighter_fallen(LEFT), "the player fell");
    }

    /// With the AI moving the fighters, the buttons for a block, a duck,
    /// and a lean back are left out.
    #[test]
    fn with_ai_moves_the_hold_buttons_are_left_out() {
        let layout = crate::hud::Layout::without_buttons(1280.0, 720.0, true).without_holds();
        assert!(layout
            .buttons
            .iter()
            .all(|(button, _)| !matches!(button, crate::controls::Button::Hold(..))));
        assert_eq!(
            layout.buttons.len(),
            4,
            "step in, step back, jab, and cross"
        );
    }

    /// With the AI moving the fighters, a phone's BLOCK, DUCK, and LEAN
    /// BACK, whose buttons its page then leaves out, do nothing: held on a
    /// phone on each side and read as the game reads phones, they reach
    /// neither the fighters nor the engine, while a phone's jab still does.
    /// In Classic the same phones hold all three.
    #[test]
    fn with_ai_moves_a_phones_holds_are_left_out() {
        use crate::pads::{standard, tests::phone, Pads};
        use macroquad::prelude::KeyCode;
        // BLOCK, DUCK, and LEAN BACK held, then JAB pressed too, as
        // phones.js sends them.
        let holds = [standard::R1, standard::DOWN, standard::UP];
        let holds_and_jab = [standard::R1, standard::DOWN, standard::UP, standard::LEFT];
        let no_keys = crate::controls::Keys {
            pressed: |_: KeyCode| false,
            down: |_: KeyCode| false,
        };
        for ai_moves in [true, false] {
            let mut game = if ai_moves {
                moved_by_ai(Rules::default())
            } else {
                Game::new(1, Level::Normal)
            };
            let mut pads = Pads::default();
            // As `main.rs` sets it each frame.
            pads.phone_holds_left_out = game.ai_moves();
            let mut frame = |buttons: &[u32]| {
                let read = pads.read(&[phone(32, LEFT, buttons), phone(33, RIGHT, buttons)]);
                let intents = crate::controls::intents_from(&[], &[], &no_keys, &read);
                crate::apply(&mut game, &intents);
                (intents.holds, game.step())
            };
            let is_hold = |made: &rp::Move| {
                matches!(
                    made,
                    rp::Move::Block(_) | rp::Move::Duck(_) | rp::Move::LeanBack(_)
                )
            };
            let (held, told) = frame(&holds);
            let told_holds: Vec<_> = told.iter().filter(|(_, made)| is_hold(made)).collect();
            if ai_moves {
                assert_eq!(
                    held, [[false; 3]; 2],
                    "the phones' holds reached the fighters"
                );
                assert!(told_holds.is_empty(), "the engine was told {told_holds:?}");
            } else {
                assert_eq!(held, [[true; 3]; 2], "in Classic the phones held {held:?}");
                assert_eq!(
                    told_holds.len(),
                    6,
                    "in Classic the engine was told {told:?}"
                );
            }
            let (_, told) = frame(&holds_and_jab);
            let jabs = told
                .iter()
                .filter(|(_, made)| matches!(made, rp::Move::Jab))
                .count();
            assert_eq!(jabs, 2, "the phones' jabs: the engine was told {told:?}");
            assert!(
                !ai_moves || !told.iter().any(|(_, made)| is_hold(made)),
                "the engine was told {told:?}"
            );
        }
    }

    /// With the AI moving the fighters, a player who walks in and throws
    /// crosses wins a short bout on clean punches against one who stands.
    #[test]
    fn with_ai_moves_a_fight_can_be_won() {
        let mut game = moved_by_ai(Rules {
            rounds: 1,
            round_seconds: 15.0,
            break_seconds: 1.0,
        });
        steps(&mut game, 70);
        walk_in(&mut game);
        for _ in 0..15 * 60 {
            if game.outcome().is_some() {
                break;
            }
            if game
                .world
                .fighter_doing(LEFT)
                .is_some_and(|doing| doing.punch.is_none() && !doing.fallen)
            {
                game.press(LEFT, Act::Cross);
            }
            game.step();
            game.second_player_joins();
        }
        steps(&mut game, 120);
        let won = match game.outcome() {
            Some((Outcome::Decision { winner }, _)) => winner == Some(LEFT),
            Some((Outcome::KnockedOut { down, .. } | Outcome::Stopped { down, .. }, _)) => {
                down == RIGHT
            }
            None => false,
        };
        assert!(
            won,
            "the player did not win: {:?}, clean punches {:?}",
            game.outcome(),
            game.bout.clean()
        );
    }

    /// The player's cross lands on the other fighter and bruises it.
    #[test]
    fn the_players_cross_lands() {
        let mut game = in_reach();
        game.press(LEFT, Act::Cross);
        steps(&mut game, 45);
        assert!(
            game.world.stats().contusion_events > 0,
            "the cross bruised nothing"
        );
    }

    /// From where the fighters start, a step apart, a punch falls short:
    /// the player has to step in first.
    #[test]
    fn a_punch_from_where_the_fighters_start_falls_short() {
        let mut game = Game::new(1, Level::Normal);
        game.second_player_joins();
        steps(&mut game, 10);
        game.press(LEFT, Act::Cross);
        steps(&mut game, 45);
        assert_eq!(
            game.world.stats().contusion_events,
            0,
            "a cross from out of reach landed"
        );
    }

    /// Leaning back while the other fighter's punch comes, the player is
    /// not touched.
    #[test]
    fn leaning_back_makes_a_punch_fall_short() {
        let mut game = in_reach();
        game.hold(LEFT, Hold::Lean, true);
        steps(&mut game, 25);
        game.press(RIGHT, Act::Cross);
        steps(&mut game, 45);
        assert_eq!(
            game.world.stats().contusion_events,
            0,
            "the punch reached the leaning fighter"
        );
    }

    /// A fighter steps back no further than the ring's edge, and forward no
    /// nearer the other than fighters stand.
    #[test]
    fn the_ring_and_the_other_fighter_bound_a_fighters_steps() {
        let mut game = Game::new(1, Level::Normal);
        game.second_player_joins();
        let middle = SCENARIO_WIDTH * 0.5;
        let height = rp::world_frame().height;
        let out = |game: &Game| (middle - game.world.fighter_stands(LEFT).unwrap()) / height;
        for _ in 0..5 {
            game.press(LEFT, Act::StepOut);
            steps(&mut game, 30);
            game.second_player_joins();
        }
        assert!(
            out(&game) <= RING_HALF && out(&game) > RING_HALF - STEP,
            "stepping back five times, the fighter stands {:.2} body heights from the middle",
            out(&game)
        );
        for _ in 0..8 {
            game.press(LEFT, Act::StepIn);
            steps(&mut game, 30);
            game.second_player_joins();
        }
        assert!(
            (0.49..0.53).contains(&game.apart()),
            "stepping in eight times, the fighters stand {:.2} body heights apart",
            game.apart()
        );
    }

    /// Left alone, the right fighter is the computer opponent's: it comes
    /// into reach and lands a punch on a player who does nothing.
    #[test]
    fn the_opponent_comes_in_and_punches() {
        let mut game = Game::new(5, Level::Normal);
        let started = game.apart();
        let mut nearest = started;
        for _ in 0..12 * 60 {
            game.step();
            nearest = nearest.min(game.apart());
            if game.world.stats().contusion_events > 0 {
                break;
            }
        }
        assert!(
            nearest < started - 0.1,
            "the opponent never stepped in from {started:.2} body heights"
        );
        assert!(
            game.world.stats().contusion_events > 0,
            "the opponent landed nothing in twelve seconds"
        );
    }

    /// The engine's settings with the knockout limit lowered so that a
    /// landed cross knocks a fighter out, as the engine's own knockout tests
    /// lower it: at the real limit knockouts are rare, as in real fights.
    fn easy_knockouts() -> rp::Materials {
        let mut materials = rp::Materials::default();
        materials.knockout_turn = 10.0;
        materials
    }

    /// A fight against an opponent of `level` whose decisions follow from
    /// `seed`, with the knockout limit lowered (`easy_knockouts`).
    fn knockouts_easy(seed: u64) -> Game {
        Game::with(seed, Level::Normal, Rules::default(), easy_knockouts())
    }

    /// The player's cross knocks the other fighter down, knocked out: the
    /// referee counts over it while the player goes back to its corner,
    /// moving on its own, whatever its keys say, and throws nothing at it.
    /// It gets up, and the fight goes on once the count has reached eight;
    /// the knockdown is counted against it.
    #[test]
    fn a_knockdown_is_counted_and_the_fighter_gets_up() {
        let mut game = knockouts_easy(1);
        game.second_player_joins();
        game.press(LEFT, Act::StepIn);
        steps(&mut game, 40);
        game.second_player_joins();
        let stood = game.world.fighter_stands(LEFT);
        game.press(LEFT, Act::Cross);
        let mut counted = false;
        for _ in 0..60 {
            game.step();
            counted |= game.bout.count().is_some_and(|count| count.down == RIGHT);
        }
        assert!(counted, "the cross knocked nobody down");
        assert!(
            game.world.knocked_out(RIGHT),
            "the right fighter is not out"
        );
        assert!(
            game.take_feels().contains(&Feel::Down(RIGHT)),
            "the knockdown was not felt"
        );
        let mut resumed = None;
        for step in 0..12 * 60 {
            // The player presses its punches while the other is down.
            if step % 20 == 0 {
                game.press(LEFT, Act::Cross);
                game.second_player_joins();
            }
            game.step();
            assert_ne!(
                game.world.striking_body(),
                Some(LEFT),
                "the player punched a fighter down, {step} steps on"
            );
            if game.bout.count().is_none() {
                resumed = Some(step);
                break;
            }
        }
        assert!(
            resumed.is_some_and(|step| step > 60) && !game.world.fighter_fallen(RIGHT),
            "the count ended on step {resumed:?}, the fighter down: {}",
            game.world.fighter_fallen(RIGHT)
        );
        assert!(
            game.world.fighter_stands(LEFT) != stood,
            "the player stayed where it stood during the count"
        );
        assert_eq!(game.bout.knockdowns(), [0, 1]);
        assert_eq!(game.outcome(), None, "the fight ended at the knockdown");
    }

    /// A fighter still down at the count of ten is knocked out and the
    /// fight is over; the opponent that knocked it out stops: it lets go of
    /// whatever it held and throws nothing more.
    #[test]
    fn still_down_at_ten_ends_the_fight_and_the_opponent_stops() {
        let mut materials = easy_knockouts();
        // Out for long enough that the count reaches ten.
        materials.knockout_seconds = 30.0;
        let mut game = Game::with(5, Level::Normal, Rules::default(), materials);
        for _ in 0..30 * 60 {
            game.step();
            if game.outcome().is_some() {
                break;
            }
        }
        let Some((outcome, _)) = game.outcome() else {
            panic!("the opponent knocked nobody out in thirty seconds");
        };
        assert!(
            matches!(outcome, Outcome::KnockedOut { down: LEFT, .. }),
            "{outcome:?}"
        );
        // A step it was in the middle of finishes.
        steps(&mut game, 50);
        for step in 0..180 {
            game.step();
            assert_eq!(game.holds[RIGHT], [false; 3], "it held something");
            assert_ne!(
                game.world.striking_body(),
                Some(RIGHT),
                "it threw a punch {step} steps on"
            );
        }
    }

    /// A bout of one round `seconds` long, against an opponent of the
    /// normal level.
    fn short_bout(seed: u64, seconds: f64, materials: rp::Materials) -> Game {
        let rules = Rules {
            rounds: 1,
            round_seconds: seconds,
            break_seconds: 1.0,
        };
        Game::with(seed, Level::Normal, rules, materials)
    }

    /// Once a fight is over the players may keep fighting: it goes on with no
    /// clock, no count, and no end, both fighters' arms full and never
    /// tiring, and the opponent, which had stopped, fights back. The next
    /// fight is a bout again, whose arms tire. A fight still under way is
    /// not kept going.
    #[test]
    fn kept_going_a_fight_is_free_and_the_opponent_fights_back() {
        let mut game = short_bout(5, 8.0, rp::Materials::default());
        let punch_on = |game: &mut Game, count: usize| {
            for step in 0..count {
                if step % 25 == 0 {
                    game.press(LEFT, Act::Cross);
                }
                game.step();
            }
        };
        punch_on(&mut game, 60);
        game.keep_fighting();
        assert!(!game.bout.free(), "it let a fight under way go free");
        punch_on(&mut game, 12 * 60);
        assert!(game.outcome().is_some(), "the bout is not over");
        assert!(game.tiredness(LEFT) > 0.0, "the punches tired nobody");
        game.keep_fighting();
        assert!(game.bout.free() && game.outcome().is_none());
        let mut punched = false;
        for _ in 0..30 * 60 {
            punch_on(&mut game, 1);
            assert_eq!(
                [LEFT, RIGHT].map(|fighter| game.tiredness(fighter)),
                [0.0; 2]
            );
            assert!(game.bout.free() && game.bout.count().is_none());
            punched |= game.world.striking_body() == Some(RIGHT);
        }
        assert!(punched, "the opponent never fought back");
        game.restart();
        assert!(matches!(game.bout.stage(), bout::Stage::Round(1)));
        punch_on(&mut game, 5 * 60);
        assert!(game.tiredness(LEFT) > 0.0, "the next fight tires nobody");
    }

    /// In a free fight nobody counts over a player knocked down, but the
    /// opponent leaves room to get up: it goes back and throws nothing until
    /// the player stands, and then fights on.
    #[test]
    fn in_a_free_fight_the_opponent_lets_the_player_get_up() {
        let mut game = short_bout(5, 0.5, easy_knockouts());
        steps(&mut game, 40);
        game.keep_fighting();
        let mut down_for = 0;
        let mut knockdowns = 0;
        let mut punches_after = 0;
        for _ in 0..90 * 60 {
            game.step();
            assert!(game.bout.count().is_none() && game.outcome().is_none());
            if game.world.fighter_fallen(LEFT) {
                down_for += 1;
                // The punch that knocked it down comes back first.
                assert!(
                    down_for < 40 || game.world.striking_body() != Some(RIGHT),
                    "it punched a player {down_for} steps after they went down"
                );
                if down_for == 180 {
                    knockdowns += 1;
                    assert!(
                        game.apart() > opponent::BY_HAND.reach,
                        "it stood {:.2} body heights from the player down",
                        game.apart()
                    );
                }
            } else {
                down_for = 0;
                if knockdowns > 0 && game.world.striking_body() == Some(RIGHT) {
                    punches_after += 1;
                }
            }
            if knockdowns > 1 && punches_after > 0 {
                break;
            }
        }
        assert!(
            knockdowns > 0 && punches_after > 0,
            "{knockdowns} knockdowns, then {punches_after} steps of punching"
        );
    }

    /// The dummy only stands there. The fight against it is free from the
    /// start: it stays where it is while nobody touches it, the player's
    /// punches land and are counted, one that knocks it down brings no count,
    /// and it gets up again and still does nothing.
    #[test]
    fn the_dummy_takes_punches_and_never_fights_back() {
        let mut game = Game::with(3, Level::Dummy, Rules::default(), easy_knockouts());
        assert!(game.bout.free());
        let stood = game.stands(RIGHT);
        steps(&mut game, 10 * 60);
        assert!(
            (game.stands(RIGHT) - stood).abs() < 0.01,
            "left alone it moved from {stood:.3} to {:.3}",
            game.stands(RIGHT)
        );
        let mut falls = 0;
        let mut was_down = false;
        for step in 0..60 * 60 {
            if step % 40 == 0 {
                game.press(
                    LEFT,
                    if game.apart() > 0.62 {
                        Act::StepIn
                    } else {
                        Act::Cross
                    },
                );
            }
            let moves = game.step();
            assert!(
                moves.iter().all(|&(fighter, _)| fighter == LEFT),
                "the dummy did {moves:?}"
            );
            assert!(game.bout.free() && game.bout.count().is_none());
            let down = game.world.fighter_fallen(RIGHT);
            falls += usize::from(down && !was_down);
            was_down = down;
        }
        assert!(falls > 0, "a minute of crosses never knocked it down");
        assert!(game.bout.clean()[LEFT] > 3, "{:?}", game.bout.clean());
        assert_eq!(game.bout.clean()[RIGHT], 0);
        assert_eq!(game.tiredness(LEFT), 0.0);
        steps(&mut game, 15 * 60);
        assert!(!game.world.fighter_fallen(RIGHT), "it never got up");
    }

    /// Between rounds the arms of the fighters the engine's movement AI
    /// moves get back what a boxer's do in a minute, most of what they lost,
    /// however short the break is on the clock; a break of the hand-written
    /// fighters gives back only what its own seconds do.
    #[test]
    fn a_break_rests_the_ais_arms_as_a_boxers_minute_does() {
        // How much of the strength the player's arms lost in a round they
        // get back in the break after it.
        let given_back = |ai_moves: bool| {
            let rules = Rules {
                rounds: 2,
                round_seconds: 10.0,
                break_seconds: 3.0,
            };
            let materials = rp::Materials {
                fighters_by_ai: ai_moves,
                ..rp::Materials::default()
            };
            let mut game = Game::with(1, Level::Normal, rules, materials);
            game.world.set_setting("muscle_fatigue", "120").unwrap();
            let mut lost = 0.0;
            loop {
                game.second_player_joins();
                match game.bout.stage() {
                    bout::Stage::Round(1) => {
                        game.press(LEFT, Act::Cross);
                        lost = game.tiredness(LEFT);
                    }
                    bout::Stage::Break(_) => {}
                    _ => return (lost, 1.0 - game.tiredness(LEFT) / lost),
                }
                game.step();
            }
        };
        let (lost, back) = given_back(true);
        assert!(
            lost > 0.05 && (0.5..0.95).contains(&back),
            "of {lost:.3} lost, the break gave back {back:.2}"
        );
        let (lost, back) = given_back(false);
        assert!(
            lost > 0.05 && back < 0.3,
            "by hand, of {lost:.3} lost, the break gave back {back:.2}"
        );
    }

    /// A clean punch is felt by both players' controllers: the one whose
    /// punch landed, and the one hit.
    #[test]
    fn a_clean_punch_is_felt_by_both_players() {
        let mut game = in_reach();
        game.take_feels();
        game.press(LEFT, Act::Cross);
        steps(&mut game, 45);
        let feels = game.take_feels();
        assert!(
            feels.contains(&Feel::Landed(LEFT)) && feels.contains(&Feel::Hit(RIGHT)),
            "{feels:?}"
        );
        assert_eq!(game.take_feels(), [], "felt twice");
    }

    /// A step held, on its key, its button, or a controller, keeps stepping,
    /// a step at a time: back to the ring's edge, two steps behind, then in
    /// toward the other fighter; once let go, it takes no more.
    #[test]
    fn a_held_step_keeps_stepping() {
        let mut game = Game::new(1, Level::Normal);
        // Holds a step for `count` steps and says how many it took.
        let walk = |game: &mut Game, toward: bool, away: bool, count: usize| {
            let (mut taken, mut stepping) = (0, false);
            for _ in 0..count {
                game.second_player_joins();
                game.walk(LEFT, toward, away);
                game.step();
                let now = game
                    .world
                    .fighter_doing(LEFT)
                    .is_some_and(|doing| doing.step.is_some());
                taken += usize::from(now && !stepping);
                stepping = now;
            }
            taken
        };
        let back = walk(&mut game, false, true, 240);
        assert_eq!(back, 2, "held back for four seconds, it took {back} steps");
        assert!(
            !game.room_behind(LEFT),
            "it stopped short of the ring's edge"
        );
        let toward = walk(&mut game, true, false, 240);
        assert!(
            toward >= 3,
            "held toward the other fighter for four seconds, it took {toward} steps"
        );
        let after = walk(&mut game, false, false, 120);
        assert_eq!(after, 0, "it kept stepping once let go");
    }

    /// A second player takes the right fighter by pressing its keys, and
    /// the computer opponent takes it back once they rest long enough.
    #[test]
    fn a_second_player_takes_over_and_hands_back() {
        let mut game = Game::new(1, Level::Normal);
        assert!(!game.second_player_plays());
        game.hold(RIGHT, Hold::Block, true);
        assert!(game.second_player_plays());
        game.hold(RIGHT, Hold::Block, false);
        steps(&mut game, (SECOND_PLAYER_IDLE * 60.0) as usize + 1);
        assert!(!game.second_player_plays());
    }

    /// The page shows the newest entry of CHANGELOG.md under this version's
    /// label, so a bump needs its entry: `## v0.1.1 (2026-10-19)` for 0.1.1,
    /// `## v0.2 (...)` for 0.2.0, as `tools/build_web.ps1` reads it.
    #[test]
    fn the_version_reads_as_the_page_shows_it() {
        let label = version_label();
        let heading = include_str!("../CHANGELOG.md")
            .lines()
            .find(|line| line.starts_with("## "))
            .unwrap_or_default();
        assert!(
            heading.starts_with(&format!("## {label} (")),
            "CHANGELOG.md should start with an entry for {label}, not `{heading}`"
        );
    }
}
