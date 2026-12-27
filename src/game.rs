//! A fight: two fighters on the engine, seen from the side and facing each
//! other, the left one driven by its player's moves, and the right by a second
//! player's, or by the computer opponent while nobody plays it
//! (`opponent.rs`). The moves are the engine's, made by the AI that moves the
//! fighters (its `ai_fighters.rs`): a jab, a cross, a step in, and a step
//! back. A punch goes past the other fighter's hands and lands on its head or
//! its body. Blows hurt the fighters as they hurt bodies in the sandbox, and a
//! blow that turns the head hard enough knocks a fighter out (the engine's
//! `knockout.rs`): it goes down, lies limp for longer the harder the blow, and
//! gets up on its own, as a fighter that falls does (the engine's `rise.rs`).
//! The fight is a bout of rounds (`bout.rs`): a fighter knocked down gets a
//! referee's count while the other goes back to its corner, and is knocked out
//! if still down at ten; three knockdowns end the bout; otherwise more clean
//! punches wins when the last round ends. Between rounds both fighters go back
//! to their corners. Once it is over the players may keep fighting, or start
//! afresh, by hand.
//!
//! Kept going, a fight is free (`Game::keep_fighting`): no rounds, no count,
//! no winner, and arms that never tire, for the fun of it (the user's idea,
//! 2026-12-22). Against the dummy (`Level::Dummy`) it is so from the start.

use std::collections::VecDeque;

use realistic_physics as rp;
use rp::draw::Kit;
use rp::scenarios::SCENARIO_WIDTH;
use rp::sound::{Foley, Heard};

use crate::arena::Arena;
use crate::bout::{self, Bell, Bout, Outcome, Rules};
use crate::camera::Camera;
use crate::controls::Act;
use crate::impact::{Hit, Impact, Kind, FROM_BEFORE};
use crate::opponent::{Itself, Level, Opponent, Sight, LAST_PUSH_SECONDS};
use crate::pacing::Pacing;
use crate::page::{self, Moment};
use crate::rewind::{Kept, Rewind, Told};
use crate::style::{self, Style};

/// The fighter standing on the left, whom a player alone plays.
pub const LEFT: usize = 0;
/// The fighter standing on the right, a second player's or the computer
/// opponent's.
pub const RIGHT: usize = 1;

/// How long the right fighter's keys may rest before the computer opponent
/// takes it back from a second player, in seconds.
pub const SECOND_PLAYER_IDLE: f64 = 10.0;

/// How far from the ring's middle a fighter may stand, in body heights
/// between the middle and its hips: two steps back from where it starts, and
/// clear of the world's sides, 1.13 from its middle. A step back that would
/// carry it past the ring's edge is not taken.
pub const RING_HALF: f64 = 0.80;
/// How far a step carries a fighter, in body heights (the engine's
/// `one_ai::STEP_PLACE`).
const STEP: f64 = 0.17;

/// How long real boxers rest between rounds, in seconds: a break rests the
/// fighters' arms as long as that, however short it is on the clock.
const BOXERS_BREAK: f64 = 60.0;

/// How long the camera takes to follow a struck head in the slow motion of a
/// hard hit, in seconds of the player's time, to all but a third of the way:
/// followed at once, the head stood still on the screen and the ring moved.
const AIM_SECONDS: f64 = 0.35;

/// How many steps' sounds and feels wait for somebody to take them.
const MOST_WAITING: usize = 240;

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

/// What a step sounded and felt like, kept until the screen shows it: in slow
/// motion that is up to an eighth of a second after the world made it, and a
/// sound that comes 45 ms before its picture is noticed (ITU-R BT.1359).
pub struct Sensed {
    step: u64,
    /// When a punch touched in it, in steps of the fight, if one landed clean.
    touched: Option<f64>,
    pub heard: Heard,
    pub feels: Vec<Feel>,
}

#[cfg(test)]
impl Sensed {
    /// When a punch touched in the step, if one landed clean.
    pub fn touched_at(&self) -> Option<f64> {
        self.touched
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
    /// The skin's silhouette edge, which the fighters are drawn with, and
    /// how they look; and whether the right one wears red for a second player
    /// rather than what the opponent does (`dress`).
    pub rim: rp::draw::SkinRim,
    friends_kit: bool,
    /// How much of the ring the screen shows, following the fighters.
    pub camera: Camera,
    /// The slow motion of a hard hit (`impact.rs`).
    pub impact: Impact,
    /// The ring and the crowd round the fight (`arena.rs`).
    pub arena: Arena,
    /// Where everything was before the last step, and where it really is
    /// while a frame draws it between the two; and where everything was as the
    /// last fist to land touched, for the picture to hold there.
    earlier: rp::MotionSnapshot,
    actual: rp::MotionSnapshot,
    touch: rp::MotionSnapshot,
    /// How many steps each frame runs (`pacing.rs`).
    pacing: Pacing,
    /// How many steps the world has made.
    stepped: u64,
    /// Whether frames are drawn of the fight, rather than its steps run alone,
    /// and whether it is shown in slow motion now.
    live: bool,
    slow: bool,
    /// How long the last frame was, in seconds of the player's time and of the
    /// fight's.
    passed: [f64; 2],
    /// The way back to just before a hard hit (`rewind.rs`), and the hit that
    /// has just turned out one.
    rewind: Rewind,
    hard: Option<Hit>,
    /// What listens to the world, and what the last steps sounded and felt
    /// like, until the screen shows them.
    foley: Foley,
    sensed: VecDeque<Sensed>,
    pub running: bool,
    /// The sound is switched off.
    pub muted: bool,
    /// The moves each fighter's player pressed since the last step, in
    /// [`Act::ALL`]'s order.
    acts: [[bool; 4]; 2],
    /// The step each fighter's player holds, on its key, its button, or a
    /// controller, which it keeps taking, a step at a time, while it is held.
    walking: [Option<Act>; 2],
    opponent: Opponent,
    /// How long since a second player last pressed the right fighter's
    /// keys, in seconds; none while nobody has.
    second_player: Option<f64>,
    /// The names typed on the phones that play the fighters, for their
    /// tags; none for a fighter no phone plays.
    names: [Option<String>; 2],
    /// What the next fight's opponent's decisions follow from.
    seed: u64,
    /// What the order the opponents come in follows from, and how many fights
    /// there were before this one (`style::drawn`); none for a fight against
    /// one chosen by name, who then comes again.
    drawn: Option<(u64, u64)>,
    /// Seconds of the fight so far.
    pub elapsed: f64,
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
    pub fn new(seed: u64, level: Level) -> Game {
        let materials = rp::Materials {
            reuse_soft_work: true,
            ..rp::Materials::default()
        };
        let who = style::drawn(seed, 0);
        let mut game = Game::against(who, seed, level, Rules::default(), materials);
        game.drawn = Some((seed, 0));
        game
    }

    /// A fight of `rules` on the engine's settings `materials` against the
    /// plain opponent: for the tests and the trial's tables, which judge the
    /// levels and the engine alike from one version to the next.
    #[cfg(test)]
    pub fn with(seed: u64, level: Level, rules: Rules, materials: rp::Materials) -> Game {
        Game::against(style::PLAIN, seed, level, rules, materials)
    }

    /// A fight against `who`, of `rules` on the engine's settings `materials`:
    /// for films and tests with short rounds, and tests that lower the
    /// knockout limit as the engine's own tests do.
    pub fn against(
        who: Style,
        seed: u64,
        level: Level,
        rules: Rules,
        materials: rp::Materials,
    ) -> Game {
        let world = new_fighters(materials.clone());
        let mut earlier = rp::MotionSnapshot::default();
        world.capture_motion(&mut earlier);
        let corners = [LEFT, RIGHT].map(|fighter| world.fighter_stands(fighter).unwrap_or(0.0));
        let mut game = Game {
            rim: rp::draw::SkinRim::wearing(&world, &[Kit::LEFT, who.kit]),
            friends_kit: false,
            camera: Camera::default(),
            impact: Impact::default(),
            arena: Arena::default(),
            world,
            earlier,
            actual: rp::MotionSnapshot::default(),
            touch: rp::MotionSnapshot::default(),
            pacing: Pacing::default(),
            stepped: 0,
            live: false,
            slow: false,
            passed: [0.0; 2],
            rewind: Rewind::default(),
            hard: None,
            foley: Foley::new(),
            sensed: VecDeque::new(),
            running: true,
            muted: false,
            acts: [[false; 4]; 2],
            walking: [None; 2],
            opponent: Opponent::new(level, who, seed),
            second_player: None,
            names: [None, None],
            seed,
            drawn: None,
            elapsed: 0.0,
            bout: Bout::new(rules),
            corners,
            materials,
        };
        if level == Level::Dummy {
            game.go_free();
            page::tell(Moment::Dummy);
        }
        game
    }

    /// How the fight ended and how many seconds ago, once it has.
    pub fn outcome(&self) -> Option<(Outcome, f64)> {
        self.bout.outcome()
    }

    /// The fight's end as the screen tells it: once the fall that ended it has
    /// been seen, if one did (`impact.rs`).
    pub fn ended(&self) -> Option<(Outcome, f64)> {
        self.outcome().filter(|_| !self.impact.slowed())
    }

    /// The computer opponent's level.
    pub fn level(&self) -> Level {
        self.opponent.level()
    }

    /// Who the computer opponent is.
    pub fn who(&self) -> Style {
        self.opponent.who()
    }

    /// The next fight: unhurt fighters where they first stood, the first
    /// round to come, against the next opponent, at `level`. A second player
    /// playing keeps playing, and phone players keep their names.
    pub fn restart_at(&mut self, level: Level) {
        let second_player = self.second_player;
        let names = std::mem::take(&mut self.names);
        let muted = self.muted;
        let (rules, materials) = (self.bout.rules, self.materials.clone());
        let drawn = self.drawn.map(|(visit, fight)| (visit, fight + 1));
        let who = drawn.map_or(self.who(), |(visit, fight)| style::drawn(visit, fight));
        *self = Game::against(who, self.seed.wrapping_add(1), level, rules, materials);
        self.drawn = drawn;
        self.second_player = second_player;
        self.names = names;
        self.muted = muted;
        page::tell(Moment::Restart);
    }

    /// The next fight at the same level.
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

    /// What the steps the screen has come to since this was last asked sounded
    /// and felt like: punches landed and taken clean, and knockdowns, for the
    /// controllers to rumble. At the fight's own speed a punch waits a step
    /// after its own, by which it is known whether it is a hard hit, which is
    /// heard and felt only as it is seen, slowly.
    pub fn take_sensed(&mut self) -> Vec<Sensed> {
        let now = self.shown_at() + 1.0e-6;
        let waits = |sensed: &Sensed| match sensed.touched {
            Some(at) => at > now || !self.slow && sensed.step >= self.stepped,
            None => self.slow && sensed.step as f64 - 0.5 > now,
        };
        let ready = self
            .sensed
            .iter()
            .take_while(|&sensed| !(self.live && waits(sensed)))
            .count();
        self.sensed.drain(..ready).collect()
    }

    /// What the steps since this was last asked felt like.
    #[cfg(test)]
    pub fn take_feels(&mut self) -> Vec<Feel> {
        let sensed = self.take_sensed();
        sensed.into_iter().flat_map(|sensed| sensed.feels).collect()
    }

    /// The moment of the fight the screen shows, in steps since it began.
    pub fn shown_at(&self) -> f64 {
        let step = self.world.materials().fixed_dt;
        self.stepped as f64 - 1.0 + self.pacing.between(step)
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
        out + STEP <= RING_HALF
    }

    /// Runs the simulation steps a frame `frame_dt` seconds long brings,
    /// each at the engine's fixed step, and returns how many it ran
    /// (`pacing.rs`).
    pub fn advance(&mut self, frame_dt: f64) -> u32 {
        let steps = self.steps_due(frame_dt);
        for _ in 0..steps {
            self.step();
        }
        steps
    }

    /// How many steps a frame `frame_dt` seconds long brings, fewer in the
    /// slow motion of a hard hit (`impact.rs`), and none while the steps before
    /// it are made again (`rewind.rs`), which this does itself. `advance` runs
    /// them; a capture that films the game as its player sees it runs them
    /// itself.
    pub fn steps_due(&mut self, frame_dt: f64) -> u32 {
        self.live = true;
        self.dress();
        if !self.running {
            self.passed = [0.0; 2];
            return 0;
        }
        let speed = self.impact.pass(frame_dt, self.shown_at());
        self.passed = [frame_dt, frame_dt * speed];
        self.slow = self.impact.slowed();
        self.world.keep_path(self.slow);
        self.arena.pass(frame_dt, self.impact.struck());
        let step = self.world.materials().fixed_dt;
        let mut due = self.pacing.steps(frame_dt, speed, step);
        while due > 0 && self.step_again() {
            due -= 1;
        }
        due
    }

    /// Has the right fighter look like the computer opponent, or like the red
    /// one of old while a second player plays him, whose buttons on a phone
    /// are red.
    fn dress(&mut self) {
        let friend = self.second_player_plays();
        if friend != self.friends_kit {
            self.friends_kit = friend;
            let right = self.right_kit();
            self.rim = rp::draw::SkinRim::wearing(&self.world, &[Kit::LEFT, right]);
        }
    }

    /// How the right fighter looks now.
    pub fn right_kit(&self) -> Kit {
        if self.friends_kit {
            Kit::RIGHT
        } else {
            self.who().kit
        }
    }

    /// The place the camera pushes in on for a hit on `fighter`'s head: the
    /// head, and a little toward the one who struck it, so that both show.
    fn struck_place(&self, fighter: usize) -> Option<rp::Vec2> {
        let head = |fighter: usize| {
            let skull = self.world.bones().iter().find(|bone| {
                bone.part == rp::BonePart::Skull && bone.body as usize == fighter && !bone.splinter
            })?;
            Some(rp::Vec2 {
                x: 0.5 * (skull.a.x + skull.b.x),
                y: 0.5 * (skull.a.y + skull.b.y),
            })
        };
        let (struck, other) = (head(fighter)?, head(1 - fighter)?);
        Some(rp::Vec2 {
            x: struck.x + 0.35 * (other.x - struck.x),
            y: struck.y + 0.2 * (other.y - struck.y),
        })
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
        Sight {
            apart: self.apart(),
            them: self.world.fighter_doing(LEFT).unwrap_or_default(),
            hit: self
                .world
                .landed_punches()
                .iter()
                .any(|punch| punch.on == RIGHT && bout::clean(punch.struck)),
            their_tiredness: self.tiredness(LEFT),
            tireless: self.bout.free(),
            losing_late: self.losing_late(),
        }
    }

    /// Whether the last round is running out with the right fighter behind on
    /// clean punches.
    fn losing_late(&self) -> bool {
        let [player, opponent] = self.bout.clean();
        self.bout.stage() == bout::Stage::Round(self.bout.rules.rounds)
            && self
                .bout
                .seconds_left()
                .is_some_and(|left| left < LAST_PUSH_SECONDS)
            && player > opponent
    }

    /// How much of `fighter`'s arms' strength it has lost to tiring, from 0
    /// fresh: what the bar under its tag shows (the engine's `fatigue.rs`).
    pub fn tiredness(&self, fighter: usize) -> f64 {
        self.world
            .fighter_stamina(fighter)
            .map_or(0.0, |stamina| 1.0 - stamina.both())
    }

    /// Between rounds both fighters go back to their corners, a step at a
    /// time, and stand there; nobody's moves count.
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
        let edge =
            SCENARIO_WIDTH * 0.5 + side * (RING_HALF - 0.5 * STEP) * rp::world_frame().height;
        self.walk_to(fighter, edge);
    }

    /// `fighter` goes to `place` across the world, a step at a time, and
    /// stands there; its player's moves do not count.
    fn walk_to(&mut self, fighter: usize, place: f64) {
        self.acts[fighter] = [false; 4];
        let (Some(stands), Some(doing)) = (
            self.world.fighter_stands(fighter),
            self.world.fighter_doing(fighter),
        ) else {
            return;
        };
        if doing.fallen || doing.step.is_some() {
            return;
        }
        let height = rp::world_frame().height;
        let middle = SCENARIO_WIDTH * 0.5;
        // How far nearer the ring's middle than that place it stands.
        let ahead = ((place - middle).abs() - (stands - middle).abs()) / height;
        if ahead > 0.5 * STEP {
            self.acts[fighter][Act::StepOut.index()] = true;
        } else if ahead < -0.5 * STEP {
            self.acts[fighter][Act::StepIn.index()] = true;
        }
    }

    /// One simulation step: the players' and the computer opponent's moves,
    /// then the world moving on, the bout's clock and count, and the camera
    /// following it. Returns the moves the step gave the engine, each with
    /// its fighter, which a bout recorded and replayed (`step_moves`) plays
    /// step for step.
    pub fn step(&mut self) -> Vec<(usize, rp::Move)> {
        while self.step_again() {}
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
            self.walk_to_neutral_corner(1 - count.down);
        } else if !self.second_player_plays() && self.bout.outcome().is_none() {
            // Once the fight is over the opponent stops.
            if self.bout.free() && self.world.fighter_fallen(LEFT) && self.level() != Level::Dummy {
                // Nobody counts in a free fight, but the opponent gives the
                // player the same room to get up, and starts afresh after. The
                // dummy stays where it stands.
                self.opponent.new_round();
                self.walk_to_neutral_corner(RIGHT);
            } else {
                let me = Itself {
                    doing: self.world.fighter_doing(RIGHT).unwrap_or_default(),
                    room_behind: self.room_behind(RIGHT),
                    tiredness: self.tiredness(RIGHT),
                    hurt: self.world.rocked(RIGHT).0 + self.bout.knockdowns()[RIGHT],
                };
                if let Some(act) = self.opponent.tick(dt, self.sight(), me) {
                    self.acts[RIGHT][act.index()] = true;
                }
            }
        }
        // Every move reaches the engine in the step's input: the step notes
        // which arms already lie across the other fighter before any move
        // changes what they do.
        let mut moves: Vec<(usize, rp::Move)> = Vec::new();
        for fighter in [LEFT, RIGHT] {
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
        // Each fighter is told at most a step and a punch.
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
        while self.step_again() {}
        self.step_world(moves);
    }

    /// The world moving on a step with `moves`, then the bout's clock and
    /// count and the camera following it.
    fn step_world(&mut self, moves: &[(usize, rp::Move)]) {
        let dt = self.world.materials().fixed_dt;
        self.hard = self.move_on(moves).filter(|_| self.live);
        self.elapsed += dt;
        let mut told = Told {
            moves: moves.to_vec(),
            ..Told::default()
        };
        let down = [LEFT, RIGHT].map(|fighter| self.world.fighter_fallen(fighter));
        if matches!(self.bout.stage(), bout::Stage::Break(_)) {
            // The break's seconds each rest the arms as their share of a
            // boxer's minute does. Left to the seconds alone, a break gave
            // back one or two points in a hundred of the arms' strength, the
            // stance working them all the while, and by the third round the
            // punches hurt nobody (2026-12-22).
            let seconds = dt * BOXERS_BREAK / self.bout.rules.break_seconds;
            self.rest_arms(seconds);
            told.rest = Some(seconds);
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
            Some(Bell::Knockdown(fighter)) => told.knocked_down = Some(fighter),
            Some(Bell::RoundOver(_)) | None => {}
        }
        self.sense(told.knocked_down);
        if self.live {
            let worth = self.impact.ready() && self.hard.is_none();
            let (world, foley) = (&self.world, &self.foley);
            self.rewind.watch(world, foley, self.stepped, told, worth);
        }
    }

    /// The world makes a step, told `moves`, and the screen's own things take it
    /// in: the outline, the camera, and the big hits, one of which this returns
    /// if a punch has just turned out one.
    fn move_on(&mut self, moves: &[(usize, rp::Move)]) -> Option<Hit> {
        let dt = self.world.materials().fixed_dt;
        let mut input = rp::InputState::default();
        for (slot, &made) in input.moves.iter_mut().zip(moves) {
            *slot = Some(made);
        }
        self.world.capture_motion(&mut self.earlier);
        self.world.step(dt, &input, SCENARIO_WIDTH);
        self.stepped += 1;
        self.rim.refresh(&self.world);
        if let Some(touch) = self.world.touch() {
            self.touch.clone_from(touch);
        }
        if !self.slow {
            self.camera.follow(&self.world, dt);
        }
        self.impact.watch(&self.world, self.stepped)
    }

    /// Both fighters' arms rest as `seconds` on the stool would rest them.
    fn rest_arms(&mut self, seconds: f64) {
        for fighter in [LEFT, RIGHT] {
            self.world.rest_arms(fighter, seconds);
        }
    }

    /// Takes in what the last step sounded and felt like, `knocked_down` having
    /// been knocked down in it, until the screen shows it (`take_sensed`).
    fn sense(&mut self, knocked_down: Option<usize>) {
        let (mut touched, mut feels) = (None, Vec::new());
        for punch in self.world.landed_punches() {
            if bout::clean(punch.struck) {
                feels.extend([Feel::Landed(punch.by), Feel::Hit(punch.on)]);
                let at = self.stepped as f64 - 1.0 + punch.at;
                touched = Some(touched.map_or(at, |first: f64| first.min(at)));
            }
        }
        feels.extend(knocked_down.map(Feel::Down));
        let heard = if self.live {
            self.foley.hear(&self.world)
        } else {
            Heard::default()
        };
        self.sensed.push_back(Sensed {
            step: self.stepped,
            touched,
            heard,
            feels,
        });
        if self.sensed.len() > MOST_WAITING {
            self.sensed.pop_front();
        }
    }

    /// A step made again on the way to a hard hit, if one is left to make: the
    /// world alone, told what it was told, and nothing of the bout.
    fn step_again(&mut self) -> bool {
        let Some(told) = self.rewind.next() else {
            return false;
        };
        self.move_on(&told.moves);
        if let Some(seconds) = told.rest {
            self.rest_arms(seconds);
        }
        self.sense(told.knocked_down);
        #[cfg(test)]
        self.rewind.check(&self.world);
        true
    }

    /// Goes back to just before `hit`, to show it slowly from there: to
    /// `FROM_BEFORE` steps before its fist touched, or to where the punch set
    /// off if it was quicker than that.
    fn go_back(&mut self, hit: &Hit) {
        #[cfg(test)]
        self.rewind.must_come_to(&self.world);
        let kept = self.rewind.back(hit.by, self.stepped);
        self.impact.show(hit, kept.is_some());
        let Some(Kept { world, foley, step }) = kept else {
            return;
        };
        (self.world, self.foley, self.stepped) = (world, foley, step);
        self.impact.go_back(&self.world);
        self.slow = true;
        self.world.keep_path(true);
        let from = (hit.touched - FROM_BEFORE).max(step as f64);
        while self.stepped == step || (self.stepped as f64) < from {
            self.step_again();
        }
        // What came before the cut was heard the first time.
        self.sensed.clear();
        let through = from - (self.stepped as f64 - 1.0);
        self.pacing.show(through, self.world.materials().fixed_dt);
        self.passed = [0.0; 2];
    }

    /// Moves everything to where this frame shows it, between the last two
    /// steps, so it moves as smoothly as the screen refreshes; `restore`
    /// puts it back before the world steps again. A hard hit is cut to here,
    /// before the frame is drawn.
    pub fn blend(&mut self) {
        if let Some(hit) = self.hard.take() {
            self.go_back(&hit);
        }
        let alpha = self.pacing.between(self.world.materials().fixed_dt);
        let (earlier, actual) = (&self.earlier, &mut self.actual);
        let holds = self.impact.showing() == Some(Kind::Touch);
        if holds && self.world.touch().is_none() {
            self.world.show(&self.touch, actual);
        } else if self.slow {
            self.world.blend_motion_along(earlier, alpha, actual);
        } else {
            self.world.blend_motion(earlier, alpha, actual);
        }
        self.aim();
    }

    /// The camera takes in the frame about to be drawn: in slow motion, whose
    /// steps are too few to follow the fighters smoothly by, it follows them as
    /// they are drawn; and it pushes in on the head a hard hit strikes.
    fn aim(&mut self) {
        let [seconds, of_the_fight] = self.passed;
        if self.slow {
            self.camera.follow(&self.world, of_the_fight);
        }
        let cut = self.camera.push <= 0.0;
        let (push, on) = self.impact.push();
        self.camera.push = push;
        if let Some(place) = self.struck_place(on) {
            let follows = if cut {
                1.0
            } else {
                1.0 - (-seconds / AIM_SECONDS).exp()
            };
            self.camera.on.x += (place.x - self.camera.on.x) * follows;
            self.camera.on.y += (place.y - self.camera.on.y) * follows;
        }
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
    use crate::opponent::{CROWDED, REACH};

    fn steps(game: &mut Game, count: usize) {
        for _ in 0..count {
            game.step();
        }
    }

    /// A fight between two players, so that the right fighter moves only as
    /// the test says.
    fn between_two(rules: Rules, materials: rp::Materials) -> Game {
        let mut game = Game::with(1, Level::Normal, rules, materials);
        game.second_player_joins();
        game
    }

    /// The player walks in on the other fighter, a step pressed every half
    /// second, until it stops short of it, the distance read only between
    /// steps: read during one, with the step counted as taken, a fighter
    /// read 0.55 apart and stood 0.65 once its step was over.
    fn walk_in(game: &mut Game) {
        // The AI takes the fighters after a second standing in their stance.
        steps(game, 70);
        for _ in 0..16 {
            let stepping = game
                .world
                .fighter_doing(LEFT)
                .is_some_and(|doing| doing.step.is_some());
            if game.apart() < REACH - 0.04 {
                if !stepping {
                    break;
                }
                // Near enough already: let the step end rather than press
                // another.
            } else {
                game.press(LEFT, Act::StepIn);
            }
            steps(game, 30);
            game.second_player_joins();
        }
        steps(game, 60);
        game.second_player_joins();
    }

    /// A fight between two players, the left fighter walked in on the right.
    fn in_reach() -> Game {
        let mut game = between_two(Rules::default(), rp::Materials::default());
        walk_in(&mut game);
        game
    }

    /// The player walks in on a fighter standing still, stopping short of
    /// it, and its cross lands and counts, hard enough
    /// (`bout::COUNTING_SPEED`), and it and the three after it bruise that
    /// fighter: one cross alone leaves a bruise about half of the time (27 of
    /// 48 so thrown), any four of them did in twelve tries of twelve.
    #[test]
    fn a_cross_lands_and_counts() {
        let mut game = in_reach();
        assert!(
            (CROWDED..REACH - 0.02).contains(&game.apart()),
            "walked in, the fighters stand {:.2} body heights apart",
            game.apart()
        );
        let bruises = game.world.stats().contusion_events;
        game.press(LEFT, Act::Cross);
        steps(&mut game, 90);
        assert!(
            game.bout.clean()[LEFT] >= 1,
            "the cross did not count: clean punches {:?}",
            game.bout.clean()
        );
        for _ in 0..3 {
            game.press(LEFT, Act::Cross);
            steps(&mut game, 90);
        }
        assert!(
            game.world.stats().contusion_events > bruises,
            "four crosses bruised nothing"
        );
        assert!(!game.world.fighter_fallen(LEFT), "the player fell");
    }

    /// A player who walks in and throws crosses wins a short bout on clean
    /// punches against one who stands. The bell waits for a count, so the bout
    /// may last a count longer than its round: it ended with one under way, and
    /// no winner yet, on some bodies (2026-12-26).
    #[test]
    fn a_fight_can_be_won() {
        let mut game = between_two(
            Rules {
                rounds: 1,
                round_seconds: 15.0,
                break_seconds: 1.0,
            },
            rp::Materials::default(),
        );
        walk_in(&mut game);
        for _ in 0..((15.0 + bout::COUNT_OUT) * 60.0) as usize {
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
            "the player did not win: {:?}, clean punches {:?}, the count {:?}",
            game.outcome(),
            game.bout.clean(),
            game.bout.count()
        );
    }

    /// From where the fighters start, a step apart, a punch falls short:
    /// the player has to step in first.
    #[test]
    fn a_punch_from_where_the_fighters_start_falls_short() {
        let mut game = between_two(Rules::default(), rp::Materials::default());
        steps(&mut game, 70);
        let bruises = game.world.stats().contusion_events;
        game.press(LEFT, Act::Cross);
        for _ in 0..60 {
            game.step();
            assert!(
                game.world.landed_punches().is_empty(),
                "a cross from out of reach landed"
            );
        }
        assert_eq!(
            game.world.stats().contusion_events,
            bruises,
            "a cross from out of reach bruised something"
        );
    }

    /// A fighter steps back no further than the ring's edge, give or take
    /// what its feet land off the place a step aims for (0.82 of 0.80 body
    /// heights), and forward no nearer the other than it has room to punch.
    #[test]
    fn the_ring_and_the_other_fighter_bound_a_fighters_steps() {
        let mut game = between_two(Rules::default(), rp::Materials::default());
        let middle = SCENARIO_WIDTH * 0.5;
        let height = rp::world_frame().height;
        let out = |game: &Game| (middle - game.world.fighter_stands(LEFT).unwrap()) / height;
        steps(&mut game, 70);
        for _ in 0..5 {
            game.press(LEFT, Act::StepOut);
            steps(&mut game, 90);
            game.second_player_joins();
        }
        let edge = out(&game);
        assert!(
            edge < RING_HALF + 0.04 && !game.room_behind(LEFT),
            "stepping back five times, the fighter stands {edge:.2} body heights from the middle"
        );
        // Out there, one more press takes it no farther.
        game.press(LEFT, Act::StepOut);
        steps(&mut game, 90);
        game.second_player_joins();
        assert!(
            (out(&game) - edge).abs() < 0.04,
            "stepping back at the ring's edge, the fighter went from {edge:.2} to {:.2} body heights from the middle",
            out(&game)
        );
        for _ in 0..8 {
            game.press(LEFT, Act::StepIn);
            steps(&mut game, 90);
            game.second_player_joins();
        }
        assert!(
            (CROWDED..REACH - 0.02).contains(&game.apart()),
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
        let (mut nearest, mut landed) = (started, false);
        for _ in 0..12 * 60 {
            game.step();
            nearest = nearest.min(game.apart());
            landed |= game
                .world
                .landed_punches()
                .iter()
                .any(|punch| punch.by == RIGHT);
            if landed {
                break;
            }
        }
        assert!(
            nearest < started - 0.1,
            "the opponent never stepped in from {started:.2} body heights"
        );
        assert!(landed, "the opponent landed nothing in twelve seconds");
    }

    /// The engine's settings with the knockout limit lowered so that a
    /// landed cross knocks a fighter out, as the engine's own knockout tests
    /// lower it: at the real limit knockouts are rare, as in real fights. How
    /// long it lies limp does not go by how hard the cross was, so that it is
    /// up again in time.
    fn easy_knockouts() -> rp::Materials {
        rp::Materials {
            knockout_turn: 10.0,
            knockout_more_seconds: 0.0,
            ..rp::Materials::default()
        }
    }

    /// The player's cross knocks the other fighter down, knocked out: the
    /// referee counts over it while the player goes back to its corner,
    /// moving on its own, whatever its keys say, and throws nothing at it.
    /// The knockdown is counted against it. It gets up, and the fight goes on
    /// once the count has reached eight, in five of six knockdowns at least,
    /// each cross thrown a moment later than the last: over 48 of them it was
    /// up in time in 47, and a try at getting up may go nowhere once.
    #[test]
    fn a_knockdown_is_counted_and_the_fighter_gets_up() {
        let up: Vec<bool> = std::thread::scope(|scope| {
            let knockdowns: Vec<_> = (0..6)
                .map(|wait| scope.spawn(move || up_after_a_knockdown(2 * wait)))
                .collect();
            knockdowns
                .into_iter()
                .map(|knockdown| knockdown.join().expect("a knockdown went wrong"))
                .collect()
        });
        let in_time = up.iter().filter(|&&up| up).count();
        assert!(
            in_time >= 5,
            "the fighter was up before the count of ten in {in_time} of 6 knockdowns: {up:?}"
        );
    }

    /// Knocks the right fighter down with a cross thrown `wait` steps after
    /// the player has walked in, sees to it that the count goes as it should,
    /// and says whether the fighter was up in time for the fight to go on.
    fn up_after_a_knockdown(wait: usize) -> bool {
        let mut game = between_two(Rules::default(), easy_knockouts());
        walk_in(&mut game);
        steps(&mut game, wait);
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
        let down = game.world.fighter_fallen(RIGHT);
        assert!(
            resumed.is_some_and(|step| step > 60),
            "the count ended on step {resumed:?}, the fighter down: {down}"
        );
        assert!(
            game.world.fighter_stands(LEFT) != stood,
            "the player stayed where it stood during the count"
        );
        assert_eq!(game.bout.knockdowns(), [0, 1]);
        // Up, the fight goes on; still down at ten, it is over.
        assert_eq!(
            game.outcome().is_some(),
            down,
            "the fight ended at the knockdown, or went on over a fighter down"
        );
        !down
    }

    /// A fighter still down at the count of ten is knocked out and the
    /// fight is over; the opponent that knocked it out stops and throws
    /// nothing more.
    #[test]
    fn still_down_at_ten_ends_the_fight_and_the_opponent_stops() {
        let materials = rp::Materials {
            // Out for long enough that the count reaches ten.
            knockout_seconds: 30.0,
            ..easy_knockouts()
        };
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
        for step in 0..180 {
            let moves = game.step();
            assert!(moves.is_empty(), "it did {moves:?} {step} steps on");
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
    /// opponent leaves room to get up: it goes back out of reach and throws
    /// nothing until the player stands, and then fights on. A player who rolls
    /// over toward it on the way up may still come near an opponent with no more
    /// ring behind it.
    #[test]
    fn in_a_free_fight_the_opponent_lets_the_player_get_up() {
        let mut game = short_bout(5, 0.5, easy_knockouts());
        steps(&mut game, 40);
        game.keep_fighting();
        let mut down_for = 0;
        let mut went_off = 0.0_f64;
        let mut knockdowns = 0;
        let mut punches_after = 0;
        for _ in 0..90 * 60 {
            game.step();
            assert!(game.bout.count().is_none() && game.outcome().is_none());
            if game.world.fighter_fallen(LEFT) {
                down_for += 1;
                went_off = went_off.max(game.apart());
                // The punch that knocked it down comes back first.
                assert!(
                    down_for < 40 || game.world.striking_body() != Some(RIGHT),
                    "it punched a player {down_for} steps after they went down"
                );
                if down_for == 180 {
                    knockdowns += 1;
                    assert!(
                        went_off > REACH && (game.apart() > REACH || !game.room_behind(RIGHT)),
                        "it went off {went_off:.2} body heights from the player down, and stood {:.2}",
                        game.apart()
                    );
                }
            } else {
                (down_for, went_off) = (0, 0.0);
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
            (game.stands(RIGHT) - stood).abs() < 0.03,
            "left alone it moved from {stood:.3} to {:.3}",
            game.stands(RIGHT)
        );
        let mut falls = 0;
        let mut was_down = false;
        for step in 0..60 * 60 {
            if step % 40 == 0 {
                game.press(
                    LEFT,
                    if game.apart() > REACH {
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

    /// Between rounds the fighters' arms get back what a boxer's do in a
    /// minute, most of what they lost, however short the break is on the
    /// clock.
    #[test]
    fn a_break_rests_the_arms_as_a_boxers_minute_does() {
        let rules = Rules {
            rounds: 2,
            round_seconds: 10.0,
            break_seconds: 3.0,
        };
        let mut game = between_two(rules, rp::Materials::default());
        game.world.set_setting("muscle_fatigue", "120").unwrap();
        let mut lost = 0.0;
        while !matches!(game.bout.stage(), bout::Stage::Round(2)) {
            game.second_player_joins();
            if game.bout.stage() == bout::Stage::Round(1) {
                game.press(LEFT, Act::Cross);
                lost = game.tiredness(LEFT);
            }
            game.step();
        }
        let back = 1.0 - game.tiredness(LEFT) / lost;
        assert!(
            lost > 0.05 && (0.5..0.95).contains(&back),
            "of {lost:.3} lost, the break gave back {back:.2}"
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
    /// a step at a time: in until it stands before the other fighter, two steps
    /// from where a fight begins, then back to the ring's edge; once let go, it
    /// takes no more. (What it does once it stands there is no step of its own
    /// to count: it shuffles against the other, 0 to 2 times in four seconds.)
    #[test]
    fn a_held_step_keeps_stepping() {
        let mut game = between_two(Rules::default(), rp::Materials::default());
        steps(&mut game, 70);
        // Holds a step for `count` steps and says how many it took.
        let walk = |game: &mut Game, toward: bool, away: bool, count: usize| {
            let (mut taken, mut last) = (0, None);
            for _ in 0..count {
                game.second_player_joins();
                game.walk(LEFT, toward, away);
                game.step();
                let now = game
                    .world
                    .fighter_doing(LEFT)
                    .and_then(|doing| doing.step)
                    .map(|step| step.progress);
                let begins = now.is_some_and(|now| last.is_none_or(|last| now < last));
                taken += usize::from(begins);
                last = now;
            }
            taken
        };
        let toward = walk(&mut game, true, false, 240);
        let apart = game.apart();
        assert!(
            toward >= 2 && apart < 0.5,
            "held toward the other fighter for four seconds, it took {toward} steps and stands {apart:.2} body heights from it"
        );
        let back = walk(&mut game, false, true, 360);
        assert!(back >= 2, "held back for six seconds, it took {back} steps");
        assert!(
            !game.room_behind(LEFT),
            "it stopped short of the ring's edge"
        );
        walk(&mut game, true, false, 30);
        // The step it was in the middle of ends.
        walk(&mut game, false, false, 90);
        let after = walk(&mut game, false, false, 120);
        assert_eq!(after, 0, "it kept stepping once let go");
    }

    /// A second player takes the right fighter by pressing its keys, and
    /// the computer opponent takes it back once they rest long enough.
    #[test]
    fn a_second_player_takes_over_and_hands_back() {
        let mut game = Game::new(1, Level::Normal);
        assert!(!game.second_player_plays());
        game.press(RIGHT, Act::Jab);
        assert!(game.second_player_plays());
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
