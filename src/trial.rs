//! Whole bouts played without a window against scripted players, for the
//! tests and for tuning the computer opponent: what each side threw and
//! landed, how the opponent answered, and how the bout ended.
//!
//! `cargo test --release print_bouts -- --ignored --nocapture` plays every
//! level that fights back against every scripted player and prints a table;
//! `RP_BOUTS=N` plays N seeds of each (default 2), `RP_ROUND=S` makes the
//! bouts' rounds S seconds long (default 30), `RP_ROUNDS=N` plays N of them
//! with the game's five seconds' rest between (default 1), and `RP_LEVEL` /
//! `RP_PLAYER` / `RP_SEED` keep one level (`dummy` too, a free fight as long
//! as the bout would be), player, or seed. Each bout is against one of the
//! game's opponents in their turn (`style.rs`); `RP_STYLE` keeps one, or the
//! plain one (`opponent`) the tests play, which had every fight until v0.21. `RP_KEEP=S` has the players keep
//! fighting S seconds once each bout is over, as the card's button does
//! (`Game::keep_fighting`), and prints what those seconds held; what is
//! counted below goes on through them. `RP_FALLS=1` prints each time a fighter went
//! down, for how long, and how it lay or stood every two seconds of a long
//! one: a fighter stuck is one that stands or lies the same line after line.
//! `RP_KEYS=1` prints the player's keys as a script the capture mode plays,
//! to film a bout as the player would see it, card and playing on included.
//! `RP_BARE=1` also
//! counts, for each fighter, the steps on which bone showed through its
//! unbroken skin, as the engine's checks find it (`rp::inspect::shown`), a
//! bone that came out beside torn skin counted as a wound for as long as it
//! keeps showing, and one at the world's sides counted as any other, since
//! the fighters step back as far as them (`RP_BARE=2` prints each,
//! `RP_BARE_NEAR=PX` with it those at least that far out but not enough to
//! count, with what each fighter's fist was doing: many near misses show
//! what a rare failure comes from where a set of bouts holds one or none),
//! and the steps on which, while
//! it was down, a joint of it stood folded 20 degrees or more past its range
//! with its own muscles not pushing it there (`rp::inspect::bent_joints`:
//! a stop that cannot bear a fallen body's weight lets a joint fold so); the
//! summary also counts the joints each bout left slipped out of place or
//! torn, and how much of the time the two stood pressed together
//! (`PRESSED`), and a line of each bout says how far each fighter's living
//! flesh strayed off its place on the bones and how far a piece of it was
//! stretched (`rp::inspect::strays`), when: a flap or a scrap flung about is
//! hundreds of pixels off; and `RP_SET=name=value,...`
//! changes the engine's settings for every bout, as `--set` does
//! (`muscle_fatigue=0` to leave the fighters untiring), from the start or,
//! with `RP_SET_AT=S`, from S seconds into the bout, so a change and the way
//! before play out from the same moment (`name=value@S` for one of them
//! alone: `muscle_fatigue=0,floor_grip=0.6@40`). `RP_AIS=FOLDER` has a
//! training run's AIs move the fighters in place of those built into the
//! engine.
//!
//! To find what moved a bone: `RP_BARE_BONE=N` with `RP_BARE_TRACE=FROM-TO`
//! (seconds) prints, for each step between, what each phase of the engine's
//! step did to bone N and the flesh tied to it, and how far it slid the
//! flesh along and across the bone (`rp::inspect::followed_phases`;
//! `RP_BARE_MIN` the least movement printed, in pixels, `RP_BARE_RUNS=1`
//! each run of a phase on its own line), with the joints on it against
//! their ranges, how far each has lately been pulled past its rest length
//! and the loads on its two bones (a joint slips when both are high), the
//! force its hold on them gave over the last substep and the torque its
//! muscles and the stop at the end of its range gave
//! (`rp::inspect::joint_lines`: a joint bent far past its range whose stop
//! gives little is being folded by more than the stop can bear), and the
//! limbs pressing on it. `RP_BARE_SKIN=1` with them follows the skin over the
//! bone instead (`rp::inspect::followed_skin`): how deep the bone's most bare
//! place, or the one `RP_BARE_PLACE=ALONG,ACROSS` names as shares of its
//! length, lies under the skin nearest it, how much each phase moved the
//! skin there and how much the bone, and each fighter's punch: what pressed
//! the skin in over a skull whose own flesh stayed put. And `RP_STORY=1`
//! prints every injury the engine's rules decided in each bout, frame by
//! frame (`rp::inspect::story`).
//!
//! To see whether a long fight gets slower: `RP_COST=S` prints, every S
//! seconds of the bout's clock, how long the game's steps took natively (on
//! average and the slowest), the engine's phases that took longest, and
//! what the world holds then (points, springs and those torn, blood drops,
//! stains, trails, wounds). Time one bout alone (`RP_LEVEL`, `RP_PLAYER`,
//! `RP_SEED` with `RP_BOUTS` at least that seed), on a quiet PC, since the
//! bouts otherwise all play at once and share the memory.

use realistic_physics as rp;

use crate::bout::{self, Outcome, Rules};
use crate::controls::Act;
use crate::game::{Feel, Game, LEFT, RIGHT};
use crate::opponent::{self, Level, CLOSE, KICKS, REACH};
use crate::style::{self, Style};

/// A scripted player for the left fighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    /// Stands in its stance and does nothing.
    Idle,
    /// Steps into reach and punches about once a second.
    Jabber,
    /// Steps into reach, punches, and steps back out now and then: a busy
    /// fighter, punching about once a second, three times as often as boxers do in
    /// a bout.
    Boxer,
    /// Fights as the boxer does at a boxer's pace, a punch every 1.2 to 2.5
    /// seconds: about 30 a minute, as busy professionals throw (CompuBox).
    Paced,
    /// Steps into reach and stands there to be hit, never punching.
    Target,
    /// Stands where it is and hammers the punch button: a punch the moment its
    /// last one is back.
    Spammer,
    /// Hammers the punch button as the spammer does, and steps in after an
    /// opponent who steps out of its reach.
    Presser,
    /// The same with the punch to the body, down held.
    BodyPuncher,
    /// Steps to where a kick lands and hammers the kick button: a kick the
    /// moment the last is over.
    Kicker,
    /// Fights as the boxer does, and kicks too: half of the time in place of a
    /// step into a punch's reach, and one strike in six from there.
    Kickboxer,
    /// Steps into reach and holds the block there, never letting it go.
    Blocker,
    /// Fights as the kickboxer does, and holds the block between its blows, for as
    /// long as it waits.
    Guarded,
}

impl Player {
    pub const ALL: [Player; 12] = [
        Player::Idle,
        Player::Jabber,
        Player::Boxer,
        Player::Paced,
        Player::Target,
        Player::Spammer,
        Player::Presser,
        Player::BodyPuncher,
        Player::Kicker,
        Player::Kickboxer,
        Player::Blocker,
        Player::Guarded,
    ];
}

/// A scripted player's mind: its own seeded draws, and the seconds until it
/// next decides.
struct Script {
    player: Player,
    state: u64,
    wait: f64,
    /// The keys it pressed on its last step, as a capture's script writes
    /// them (`RP_KEYS`), and whether it holds the block.
    keys: Vec<&'static str>,
    blocks: bool,
}

impl Script {
    fn new(player: Player, seed: u64) -> Script {
        Script {
            player,
            state: seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1,
            wait: 0.5,
            keys: Vec::new(),
            blocks: false,
        }
    }

    fn press(&mut self, game: &mut Game, act: Act) {
        game.press(LEFT, act);
        self.keys.push(match act {
            Act::Punch => "punch1",
            Act::Kick => "kick1",
            Act::Block => "block1=on",
            Act::Left => "left1",
            Act::Right => "right1",
            Act::Body => "body1",
        });
    }

    /// Takes a step toward the other fighter, or away from him.
    fn step(&mut self, game: &mut Game, toward: bool) {
        let right = (game.faces(LEFT) > 0.0) == toward;
        self.press(game, if right { Act::Right } else { Act::Left });
    }

    /// Holds the block, or lets it go.
    fn block(&mut self, game: &mut Game, held: bool) {
        if held != self.blocks {
            self.keys
                .push(if held { "block1=on" } else { "block1=off" });
        }
        self.blocks = held;
        game.block(LEFT, held);
    }

    fn unit(&mut self) -> f64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        (self.state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// What it presses on a step `dt` long.
    fn play(&mut self, game: &mut Game, dt: f64) {
        let apart = game.apart();
        let doing = game.world.fighter_doing(LEFT).unwrap_or_default();
        self.keys.clear();
        self.wait -= dt;
        let busy = doing.step.is_some() || doing.punch.is_some() || doing.kick.is_some();
        if self.player == Player::Blocker {
            // (A step is not taken behind the block: it comes in first.)
            self.block(game, apart <= REACH);
            if apart > REACH && !busy {
                self.step(game, true);
            }
            return;
        }
        if self.player == Player::Guarded {
            self.block(game, apart <= KICKS.1 && !busy && self.wait > 0.0);
        }
        if self.player == Player::Kicker {
            if apart > KICKS.1 && !busy {
                self.step(game, true);
            } else if apart <= KICKS.1 && !busy {
                self.press(game, Act::Kick);
            }
            return;
        }
        if matches!(
            self.player,
            Player::Spammer | Player::Presser | Player::BodyPuncher
        ) {
            if self.player != Player::Spammer && apart > REACH {
                if !busy {
                    self.step(game, true);
                }
                return;
            }
            if doing.punch.is_none() {
                let body = self.player == Player::BodyPuncher;
                self.press(game, if body { Act::Body } else { Act::Punch });
            }
            return;
        }
        if self.player == Player::Idle || busy || self.wait > 0.0 {
            return;
        }
        let kickboxes = matches!(self.player, Player::Kickboxer | Player::Guarded);
        if apart > REACH {
            if kickboxes && apart <= KICKS.1 && self.unit() < 0.5 {
                self.press(game, Act::Kick);
                self.wait = 0.5 + 0.7 * self.unit();
                return;
            }
            self.block(game, false);
            self.step(game, true);
            self.wait = 0.2;
            return;
        }
        if kickboxes && apart >= KICKS.0 && self.unit() < 1.0 / 6.0 {
            self.press(game, Act::Kick);
            self.wait = 0.5 + 0.7 * self.unit();
            return;
        }
        match self.player {
            Player::Idle
            | Player::Target
            | Player::Spammer
            | Player::Presser
            | Player::BodyPuncher
            | Player::Kicker
            | Player::Blocker => {}
            Player::Jabber => {
                self.press(game, Act::Punch);
                self.wait = 0.8 + 0.4 * self.unit();
            }
            Player::Boxer | Player::Paced | Player::Kickboxer | Player::Guarded => {
                let draw = self.unit();
                if apart < CLOSE && draw < 0.15 {
                    self.step(game, false);
                } else {
                    // (One punch in four at the body, as the computer's.)
                    let body = self.unit() < 0.25;
                    self.press(game, if body { Act::Body } else { Act::Punch });
                }
                self.wait = if self.player == Player::Paced {
                    1.2 + 1.3 * self.unit()
                } else {
                    0.5 + 0.7 * self.unit()
                };
            }
        }
    }
}

/// Plays `game` for `seconds`, or until it ends, with `player` playing the
/// left fighter, its own draws following from `seed`, and `watch` shown the
/// game after each step: for read-outs of what a whole bout is like for its
/// player (`readouts.rs`).
pub fn watch_bout(
    mut game: Game,
    player: Player,
    seed: u64,
    seconds: f64,
    mut watch: impl FnMut(&Game),
) {
    let mut script = Script::new(player, seed ^ 0x5EED);
    let dt = game.world.materials().fixed_dt;
    for _ in 0..(seconds / dt).round() as usize {
        if game.outcome().is_some() {
            break;
        }
        script.play(&mut game, dt);
        game.step();
        watch(&game);
    }
}

/// Plays `game` as the game's own loop does, a frame of `frame` seconds at a
/// time for `seconds` of the player's time, slow motion included, with
/// `player` playing the left fighter and `watch` shown the game each frame, as
/// it is drawn.
pub fn watch_live(
    mut game: Game,
    player: Player,
    seed: u64,
    seconds: f64,
    frame: f64,
    mut watch: impl FnMut(&mut Game),
) {
    let mut script = Script::new(player, seed ^ 0x5EED);
    let dt = game.world.materials().fixed_dt;
    for _ in 0..(seconds / frame).round() as usize {
        if game.outcome().is_some() {
            break;
        }
        for _ in 0..game.steps_due(frame) {
            script.play(&mut game, dt);
            game.step();
        }
        game.blend();
        watch(&mut game);
        game.restore();
    }
}

/// What a bout came to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Punches each fighter threw, and landed clean; and of the clean ones,
    /// those that landed on the body.
    pub thrown: [u32; 2],
    pub clean: [u32; 2],
    /// Of the clean punches and kicks, those hard enough to count
    /// (`bout::counts`).
    pub counted: [u32; 2],
    /// Kicks each fighter made, those that landed, and of them those that landed
    /// clean; the energy the ones that landed drove into a belly or a chest, in
    /// joules, added up; and how often one was followed by its fall within
    /// `KICKED_DOWN_SECONDS`.
    pub kicks: [u32; 2],
    pub kicks_landed: [u32; 2],
    pub kicks_clean: [u32; 2],
    pub kicks_joules: [f64; 2],
    pub kicked_down: [u32; 2],
    /// Seconds each fighter stood folded over his belly by them.
    pub folded: [f64; 2],
    pub to_body: [u32; 2],
    /// The fist speeds of each fighter's clean punches, in metres a second,
    /// added up, and how many landed under each of `SLOW_SPEEDS`.
    pub clean_speed: [f64; 2],
    pub slow: [[u32; 3]; 2],
    /// How much of each fighter's arms' strength it had lost to tiring as
    /// the bout ended, and at most.
    pub tiredness: [f64; 2],
    pub most_tired: [f64; 2],
    /// Punches the opponent threw within half a second of one of the
    /// player's coming back: its counters.
    pub counters: u32,
    /// Seconds the two stood in reach of each other.
    pub in_reach: f64,
    /// Seconds both fighters stood pressed together, on their feet nearer
    /// than `PRESSED`, in all and at the longest without a break.
    pub pressed: f64,
    pub pressed_longest: f64,
    /// Steps the opponent took back, and in.
    pub opponent_steps: [u32; 2],
    /// With `RP_BARE`, the steps on which bone of each fighter showed
    /// through unbroken skin; the steps on which, while it was down, a joint
    /// of it stood folded 20 degrees or more past its range with its own
    /// muscles not pushing it there (`rp::inspect::bent_joints`), as a stop
    /// that cannot bear a fallen body's weight lets a joint fold; and how
    /// many of its joints the bout left slipped out of place or torn.
    pub bone_through_skin: [u32; 2],
    pub joints_folded: [u32; 2],
    pub joints_out: [u32; 2],
    /// With `RP_BARE`, the farthest each fighter's living flesh strayed off
    /// its place on the bones, and the most a side of a living triangle of it
    /// was longer than built, in pixels, each with the second it did so
    /// (`rp::inspect::strays`).
    pub strayed: [[(f64, f64); 2]; 2],
    pub outcome: Option<Outcome>,
    /// A fighter went down, knocked down or slipping.
    pub fell: bool,
    /// How often each fighter was knocked down (`Bout::knockdowns`); how long
    /// it was down, slips too, in all and at the longest, in seconds; and the
    /// punches the other threw meanwhile, those that landed clean on it, and
    /// how often one dazed it there or put it out again.
    pub knocked_down: [u32; 2],
    pub down: [f64; 2],
    pub longest_down: [f64; 2],
    pub thrown_down: [u32; 2],
    pub hit_down: [u32; 2],
    /// Those of them that count (`bout::counts`).
    pub counted_down: [u32; 2],
    pub hurt_down: [u32; 2],
    /// How many blows to its head dazed each fighter on its feet
    /// (`rp::World::rocked`), and after how many of them it was down within `DAZED_FALL_SECONDS`.
    /// Real fighters go down with about 4 in 10: doctors who watched 60
    /// professional fights saw 120 concussions, 46 of them by a knockdown
    /// among other signs (Bernick et al. 2020, doi:10.1101/
    /// 2020.04.28.20073221, read off their Figures 1 and 3).
    pub dazed: [u32; 2],
    pub dazed_down: [u32; 2],
}

/// How soon after a blow dazed it a fighter's fall counts as that blow's, in
/// seconds: the daze is deepest for the first and gone after some eight.
const DAZED_FALL_SECONDS: f64 = 3.0;

/// How soon after a kick landed on it a fighter's fall counts as that kick's, in
/// seconds: one whose legs it takes is down 0.6 to 0.9 after it.
const KICKED_DOWN_SECONDS: f64 = 1.5;

/// How far apart, in body heights between where they stand, two fighters are
/// pressed together: their chests all but touch (about 53 cm, where a punch has
/// no room to get up speed).
pub const PRESSED: f64 = 0.30;

/// How long the card that ends a fight shows before the players keep
/// fighting (`RP_KEEP`), in seconds, as a person takes a moment to read it.
const CARD_SECONDS: f64 = 2.5;

/// Landing speeds, in metres a second, under which the trial counts a
/// clean punch slow.
pub const SLOW_SPEEDS: [f64; 3] = [6.5, 7.0, 7.5];

/// Plays a bout of `rules` against `who` at `level`, his decisions following
/// from `seed`, with `player` playing the left fighter.
pub fn play_bout(who: Style, level: Level, player: Player, seed: u64, rules: Rules) -> Tally {
    // `RP_AIS=FOLDER` has the fighters moved by a training run's AIs (its
    // `ais` folder) in place of those built into the engine
    // (`rp::use_ais_from`); chosen once for every bout.
    if let Ok(folder) = std::env::var("RP_AIS") {
        static CHOSEN: std::sync::Once = std::sync::Once::new();
        CHOSEN.call_once(|| {
            rp::use_ais_from(std::path::Path::new(&folder))
                .expect("RP_AIS names a run's ais folder");
        });
    }
    let mut materials = rp::Materials::default();
    let mut settings: Vec<(String, String)> = std::env::var("RP_SET")
        .ok()
        .map(|settings| {
            settings
                .split(',')
                .filter(|setting| !setting.is_empty())
                .map(|setting| {
                    let (name, value) = setting.split_once('=').expect("RP_SET takes name=value");
                    (name.to_string(), value.to_string())
                })
                .collect()
        })
        .unwrap_or_default();
    // `RP_SET_AT=S` applies `RP_SET`'s settings only from S seconds into the
    // bout, to set a change beside the way before from the same moment; and
    // `name=value@S` that one alone, the others holding from the start.
    let set_at = std::env::var("RP_SET_AT")
        .ok()
        .and_then(|seconds| seconds.parse::<f64>().ok());
    let mut later: Vec<(f64, String, String)> = Vec::new();
    settings.retain(|(name, value)| match value.split_once('@') {
        Some((value, at)) => {
            let at = at.parse().expect("RP_SET takes name=value@seconds");
            later.push((at, name.clone(), value.to_string()));
            false
        }
        None => true,
    });
    if let Some(at) = set_at {
        later.extend(
            settings
                .iter()
                .map(|(name, value)| (at, name.clone(), value.clone())),
        );
    } else {
        for (name, value) in &settings {
            materials.set(name, value).expect("RP_SET names a setting");
        }
        // The engine lays them over the body the AI learned on, whose own
        // settings would win over the materials' otherwise.
        if !settings.is_empty() {
            rp::scenarios::use_settings(settings.clone());
        }
    }
    let watch_bones = std::env::var("RP_BARE").is_ok();
    // `RP_BARE_NEAR=PX`: also prints each bone out through whole skin by at
    // least that much but less than counts: what comes near to failing the
    // count.
    let near_bones = std::env::var("RP_BARE_NEAR")
        .ok()
        .and_then(|value| value.parse::<f64>().ok());
    // Each bone showing now, and whether it came out beside torn skin.
    let mut wounded: Vec<bool> = Vec::new();
    let mut game = Game::against(who, seed, level, rules, materials);
    let mut script = Script::new(player, seed ^ 0x5EED);
    let dt = game.world.materials().fixed_dt;
    let mut tally = Tally::default();
    let mut punching = [false; 2];
    // The kick each fighter is making: how old it is, and what it has driven in.
    let mut kicking: [Option<(f64, f64)>; 2] = [None; 2];
    let mut kicked: [Option<f64>; 2] = [None; 2];
    let mut stepping = false;
    let mut pressed_now = 0.0;
    let mut came_back: Option<f64> = None;
    let mut clock = 0.0;
    // `RP_KEEP=S`: the seconds the players keep fighting once the bout is
    // over, after its card has stood for a moment.
    let mut keep = std::env::var("RP_KEEP")
        .ok()
        .and_then(|seconds| seconds.parse::<f64>().ok());
    let mut length =
        rules.rounds as f64 * (rules.round_seconds + rules.break_seconds) + CARD_SECONDS + 1.0;
    let mut down_for = [0.0_f64; 2];
    let (mut rocked, mut was_out) = ([0; 2], [false; 2]);
    let mut kept: Option<Kept> = None;
    // `RP_FALLS=1`: each time a fighter went down, how long until it was up,
    // and how it stood every two seconds of a long one.
    let falls = std::env::var("RP_FALLS").is_ok();
    let mut down_since: [Option<f64>; 2] = [None; 2];
    // When each fighter was dazed, for the dazes it has not gone down after.
    let mut dazes: [Vec<f64>; 2] = Default::default();
    let mut how: [Vec<String>; 2] = Default::default();
    // `RP_BARE_BONE=N` with `RP_BARE_TRACE=FROM-TO` (seconds on the bout's
    // clock) follows bone N and the flesh tied to it through each phase of
    // those steps (`rp::inspect::followed_phases`; `RP_BARE_MIN`, the least
    // movement printed, in pixels, and `RP_BARE_RUNS=1`, each run of a phase
    // on its own line), with the limbs pressing on it.
    let follow = std::env::var("RP_BARE_BONE")
        .ok()
        .and_then(|bone| bone.parse::<usize>().ok());
    let follow_skin = std::env::var("RP_BARE_SKIN").is_ok();
    let window = std::env::var("RP_BARE_TRACE")
        .ok()
        .and_then(|value| {
            let (from, to) = value.split_once('-')?;
            Some(from.parse::<f64>().ok()?..=to.parse::<f64>().ok()?)
        })
        .unwrap_or(1.0..=0.0);
    // `RP_STORY=1` keeps the engine's journal and prints, once the bout is
    // over, every injury its rules decided (`rp::inspect::story`).
    let story = std::env::var("RP_STORY").is_ok();
    if story {
        game.world.keep_journal();
    }
    // `RP_GESTURE=1` prints, once the bout is over, every move each fighter
    // gave the engine on each step, as a gesture the game's capture mode
    // plays again step for step (`--gesture ... --replay`).
    let record = std::env::var("RP_GESTURE").is_ok();
    // `RP_KEYS=1` prints, once the bout is over, the player's keys as a
    // script the game's capture mode plays (`--script`), so that the fight is
    // filmed as the player would see it: its card at the end and playing on
    // after it (`RP_KEEP`) too, which the moves alone leave out.
    let tell_keys = std::env::var("RP_KEYS").is_ok();
    let mut keys: Vec<String> = Vec::new();
    let mut unpressed = 0;
    let mut gesture: Vec<String> = Vec::new();
    let mut waited = 0;
    // `RP_TRACE_BOUT`'s landings: when each fighter's last punch or kick key came,
    // and how far apart they then stood; and its kicks, each with what the other was
    // doing before it touched him.
    let mut keyed = [(0.0, 0.0); 2];
    let mut kick_before: [Option<(rp::Kicking, &'static str)>; 2] = [None; 2];
    let mut measured = [0; 2];
    let mut cost = Cost::from_env();
    if cost.is_some() {
        game.world.time_phases(Some(clock_ms));
    }
    while clock < length {
        let mut pressed: Vec<String> = Vec::new();
        if let Some((outcome, since)) = game.outcome() {
            tally.outcome = Some(outcome);
            let Some(seconds) = keep else {
                break;
            };
            if since >= CARD_SECONDS {
                keep = None;
                game.keep_fighting();
                pressed.push("keep".to_string());
                game.take_feels();
                length = clock + seconds;
                kept = Some(Kept {
                    from: clock,
                    bones: tally.bone_through_skin,
                    ..Kept::default()
                });
            }
        }
        for (at, name, value) in &later {
            if clock < *at && clock + dt >= *at {
                game.world
                    .set_setting(name, value)
                    .expect("RP_SET names a setting");
            }
        }
        if game.outcome().is_none() {
            script.play(&mut game, dt);
            pressed.extend(script.keys.iter().map(|key| key.to_string()));
        }
        if tell_keys {
            if !pressed.is_empty() && unpressed > 0 {
                keys.push(format!("wait={unpressed}"));
                unpressed = 0;
            }
            keys.append(&mut pressed);
            unpressed += 1;
        }
        let followed = follow.filter(|_| window.contains(&(clock + dt)));
        let mut skin = Vec::new();
        let flesh = followed.map_or(Vec::new(), |bone| {
            if follow_skin {
                skin = rp::inspect::follow_skin(&mut game.world, bone);
                return Vec::new();
            }
            rp::inspect::follow_bone(&mut game.world, bone)
        });
        let started = cost.as_ref().map(|_| clock_ms());
        let apart = game.apart();
        let moves = game.step();
        clock += dt;
        if let Some(kept) = &mut kept {
            for feel in game.take_feels() {
                if let Feel::Down(fighter) = feel {
                    kept.knockdowns[fighter] += 1;
                }
            }
            for fighter in [LEFT, RIGHT] {
                let tired = game.tiredness(fighter);
                kept.most_tired[fighter] = kept.most_tired[fighter].max(tired);
                kept.down_for[fighter] = if game.world.fighter_fallen(fighter) {
                    kept.down_for[fighter] + dt
                } else {
                    0.0
                };
                kept.longest_down[fighter] = kept.longest_down[fighter].max(kept.down_for[fighter]);
            }
        }
        for fighter in [LEFT, RIGHT].into_iter().filter(|_| falls) {
            let name = if fighter == LEFT { "P" } else { "O" };
            let fallen = game.world.fighter_fallen(fighter);
            match (down_since[fighter], fallen) {
                (None, true) => down_since[fighter] = Some(clock),
                (Some(since), true) if how[fighter].len() < ((clock - since) / 2.0) as usize => {
                    how[fighter].push(posture(&game, fighter));
                }
                (Some(since), false) => {
                    println!(
                        "fall {} {} seed {seed}: {name} down {:.1} s from {since:.1} s, {} {}",
                        level.name(),
                        format!("{player:?}").to_lowercase(),
                        clock - since,
                        stage_name(&game.bout),
                        std::mem::take(&mut how[fighter]).join(" | "),
                    );
                    down_since[fighter] = None;
                }
                _ => {}
            }
        }
        for &(fighter, made) in &moves {
            if matches!(made, rp::Move::Punch | rp::Move::Kick) {
                keyed[fighter] = (clock, apart);
            }
        }
        if let (Some(cost), Some(started)) = (cost.as_mut(), started) {
            cost.stepped(&mut game, level, player, seed, clock, clock_ms() - started);
        }
        if record {
            if !moves.is_empty() && waited > 0 {
                gesture.push(format!("wait={waited}"));
                waited = 0;
            }
            gesture.extend(
                moves
                    .iter()
                    .map(|&(fighter, made)| move_word(fighter, made)),
            );
            waited += 1;
        }
        if let Some(bone) = followed {
            if follow_skin {
                print_followed_skin(&game, seed, clock, bone, &skin);
            } else {
                print_followed(&game, level, player, seed, clock, bone, &flesh);
            }
            game.world.trace(&[]);
        }
        for fighter in [LEFT, RIGHT] {
            let doing = game.world.fighter_doing(fighter).unwrap_or_default();
            let now = doing.punch.is_some_and(|punch| punch.going_out);
            if now && !punching[fighter] {
                tally.thrown[fighter] += 1;
                let other = 1 - fighter;
                tally.thrown_down[other] += u32::from(game.world.fighter_fallen(other));
                if fighter == RIGHT && came_back.is_some_and(|at| clock - at < 0.5) {
                    tally.counters += 1;
                }
            }
            if fighter == LEFT && punching[LEFT] && !now {
                came_back = Some(clock);
            }
            punching[fighter] = now;
            let kick = doing.kick.map(|kick| (kick.age, kick.hit));
            let begins = match (kicking[fighter], kick) {
                (None, Some(_)) => true,
                (Some((was, _)), Some((is, _))) => is < was,
                _ => false,
            };
            tally.kicks[fighter] += u32::from(begins);
            if let (Some((_, drove)), true) = (kicking[fighter], begins || kick.is_none()) {
                tally.kicks_joules[fighter] += drove;
            }
            kicking[fighter] = kick;
            if fighter == RIGHT {
                if let (Some(step), false) = (doing.step, stepping) {
                    tally.opponent_steps[usize::from(step.forward)] += 1;
                }
                stepping = doing.step.is_some();
            }
            tally.tiredness[fighter] = game.tiredness(fighter);
            tally.most_tired[fighter] = tally.most_tired[fighter].max(tally.tiredness[fighter]);
        }
        if game.apart() <= REACH {
            tally.in_reach += dt;
        }
        let on_their_feet = [LEFT, RIGHT]
            .into_iter()
            .all(|fighter| !game.world.fighter_fallen(fighter));
        if on_their_feet && game.apart() < PRESSED {
            tally.pressed += dt;
            pressed_now += dt;
            tally.pressed_longest = tally.pressed_longest.max(pressed_now);
        } else {
            pressed_now = 0.0;
        }
        if watch_bones {
            for (fighter, stray) in rp::inspect::strays(&game.world).iter().take(2).enumerate() {
                for (most, now) in tally.strayed[fighter]
                    .iter_mut()
                    .zip([stray.off, stray.stretched])
                {
                    if now > most.0 {
                        *most = (now, clock);
                    }
                }
            }
            let bones = game.world.bones();
            wounded.resize(bones.len(), false);
            let mut showing = vec![false; bones.len()];
            let mut through_skin = [false; 2];
            for bare in rp::inspect::bare_bones(&game.world) {
                let Some(shown) = rp::inspect::shown(&game.world, &bare) else {
                    if near_bones.is_some_and(|least| bare.out >= least)
                        && !wounded[bare.bone]
                        && !rp::bone_in_a_wound(&game.world, &bones[bare.bone], bare.farthest)
                    {
                        print_near(&game, level, player, seed, clock, &bare);
                    }
                    continue;
                };
                showing[bare.bone] = true;
                // By the world's sides it is told from a wound as elsewhere.
                let shown = match shown {
                    rp::inspect::Shown::AtSides
                        if rp::bone_in_a_wound(&game.world, &bones[bare.bone], bare.farthest) =>
                    {
                        rp::inspect::Shown::InWound
                    }
                    shown => shown,
                };
                match shown {
                    rp::inspect::Shown::InWound => wounded[bare.bone] = true,
                    rp::inspect::Shown::Whole | rp::inspect::Shown::AtSides
                        if !wounded[bare.bone] =>
                    {
                        let body = bones[bare.bone].body as usize;
                        if let Some(fighter) = through_skin.get_mut(body) {
                            *fighter = true;
                        }
                        // `RP_BARE=2` prints each one: when, which bone,
                        // how far out, and what its fighter was doing.
                        if std::env::var("RP_BARE").is_ok_and(|value| value == "2") {
                            println!(
                                "{} {} seed {seed}: {clock:6.2}s fighter {body} bone {} out {:.1} px at ({:.0}, {:.0}), tired {:.2}; {:?}",
                                level.name(),
                                format!("{player:?}").to_lowercase(),
                                bare.bone,
                                bare.out,
                                bare.farthest.x,
                                bare.farthest.y,
                                game.tiredness(body.min(1)),
                                game.world.fighter_doing(body).unwrap_or_default(),
                            );
                        }
                    }
                    _ => {}
                }
            }
            for (wound, shows) in wounded.iter_mut().zip(showing) {
                *wound &= shows;
            }
            let mut folded = [false; 2];
            for bent in rp::inspect::bent_joints(&game.world) {
                let joint = game.world.bone_joints()[bent.joint];
                let body = bones[joint.a].body as usize;
                if body < 2
                    && !bent.driven
                    && bent.past.abs().to_degrees() >= rp::JOINT_FOLDS_DEG
                    && game.world.fighter_fallen(body)
                {
                    folded[body] = true;
                }
            }
            for fighter in [LEFT, RIGHT] {
                tally.bone_through_skin[fighter] += u32::from(through_skin[fighter]);
                tally.joints_folded[fighter] += u32::from(folded[fighter]);
            }
        }
        // `RP_TRACE_BOUT=1`: twice a second, where the bout stands, how far
        // apart the fighters stand, where each stands across the ring, how
        // tired each is, and what the opponent is doing; and each punch that
        // landed (below). `tools/rounds.py` sums it up round by round.
        if std::env::var("RP_TRACE_BOUT").is_ok()
            && ((clock / dt).round() as u64).is_multiple_of(30)
        {
            let doing = game.world.fighter_doing(RIGHT).unwrap_or_default();
            let stands = |fighter| {
                (game.world.fighter_stands(fighter).unwrap_or(0.0)
                    - rp::scenarios::SCENARIO_WIDTH * 0.5)
                    / rp::world_frame().height
            };
            println!(
                "{clock:5.1}s {}: apart {:.2} (P {:+.2}{}, O {:+.2}{}) tired P {:.3} O {:.3}; opponent {}{}{}{}",
                stage_name(&game.bout),
                game.apart(),
                stands(LEFT),
                hurt_word(&game, LEFT),
                stands(RIGHT),
                hurt_word(&game, RIGHT),
                game.tiredness(LEFT),
                game.tiredness(RIGHT),
                if doing.punch.is_some() { "punch " } else { "" },
                if doing.kick.is_some() { "kick " } else { "" },
                match doing.step {
                    Some(step) if step.forward => "step in ",
                    Some(_) => "step back ",
                    None => "",
                },
                if game.room_behind(RIGHT) { "" } else { "(at the ropes)" },
            );
        }
        if game.outcome().is_none() {
            tally.knocked_down = game.bout.knockdowns();
        }
        for fighter in [LEFT, RIGHT] {
            let folds = (game.world.winded(fighter)).is_some_and(opponent::folds_over);
            if folds && !game.world.fighter_fallen(fighter) {
                tally.folded[fighter] += dt;
            }
            if game.world.fighter_fallen(fighter) {
                let by_it = kicked[fighter].is_some_and(|at| clock - at <= KICKED_DOWN_SECONDS);
                tally.kicked_down[fighter] += u32::from(by_it && down_for[fighter] == 0.0);
                kicked[fighter] = None;
                tally.fell = true;
                tally.down[fighter] += dt;
                down_for[fighter] += dt;
                tally.longest_down[fighter] = tally.longest_down[fighter].max(down_for[fighter]);
            } else {
                down_for[fighter] = 0.0;
            }
        }
        // And how hard each punch on a head turned it, once its blow has
        // passed, and how often its fighter has been rocked.
        for fighter in [LEFT, RIGHT] {
            // Each kick once it is over, and what the other was doing before it touched him.
            let now = game.world.fighter_doing(fighter).and_then(|his| his.kick);
            let last = kick_before[fighter].take();
            if let Some((did, at)) = last.filter(|(did, _)| now.is_none_or(|now| now.age < did.age))
            {
                if std::env::var("RP_TRACE_BOUT").is_ok() {
                    println!(
                        "kick over {clock:.2} {} at one {at}: {:.0} J into his body, {:.0} low, {:.0} into his arms, {:.0} felt",
                        if fighter == LEFT { "P" } else { "O" },
                        did.hit,
                        did.low,
                        did.into_arms,
                        did.felt,
                    );
                }
            }
            kick_before[fighter] = now.map(|now| {
                let touched = now.landed || now.into_arms > 0.0;
                let same = last.filter(|(did, _)| touched && now.age >= did.age);
                let at = same.map_or_else(|| doing_word(&game, 1 - fighter), |(_, at)| at);
                (now, at)
            });
            let (count, turn) = game.world.head_blows(fighter);
            if count != measured[fighter] && std::env::var("RP_TRACE_BOUT").is_ok() {
                println!(
                    "turned {clock:.2} {} {turn:.1} rad/s, rocked {} times",
                    if fighter == LEFT { "P" } else { "O" },
                    game.world.rocked(fighter).0,
                );
            }
            measured[fighter] = count;
            // A blow is measured within three steps of its landing.
            let on_the_floor = down_for[fighter] > 3.5 * dt;
            let (times, out) = (
                game.world.rocked(fighter).0,
                game.world.knocked_out(fighter),
            );
            let dazed = times > rocked[fighter];
            if dazed && !on_the_floor {
                dazes[fighter].push(clock);
                tally.dazed[fighter] += 1;
            }
            let put_out = out && !was_out[fighter];
            tally.hurt_down[fighter] += u32::from((dazed || put_out) && on_the_floor);
            (rocked[fighter], was_out[fighter]) = (times, out);
            if game.world.fighter_fallen(fighter) {
                tally.dazed_down[fighter] += dazes[fighter]
                    .drain(..)
                    .filter(|at| clock - at <= DAZED_FALL_SECONDS)
                    .count() as u32;
            }
        }
        for kick in game.judge.landed() {
            if kick.kind == rp::PunchKind::Kick && bout::clean(kick.struck) {
                tally.kicks_clean[kick.by] += 1;
                tally.counted[kick.by] += u32::from(bout::counts(kick));
            }
        }
        for punch in game.world.landed_punches() {
            // Each landing's speed beside what may have slowed it: how long
            // after its key it came, from how far apart, and how much
            // strength its fighter's arms had left.
            if std::env::var("RP_TRACE_BOUT").is_ok() {
                let (at, from) = keyed[punch.by];
                let arms = game
                    .world
                    .fighter_stamina(punch.by)
                    .map_or([1.0; 2], |left| left.arms);
                let doing = doing_word(&game, punch.on);
                println!(
                    "landing {clock:.2} {} {} on {:?} {:.2} m/s {:.2} kg key {:.3} s ago from {from:.3} now {:.3} arms {:.2} {:.2}, {doing}{}",
                    if punch.by == LEFT { "P" } else { "O" },
                    format!("{:?}", punch.kind).to_lowercase(),
                    punch.struck,
                    punch.speed,
                    punch.weight,
                    clock - at,
                    game.apart(),
                    arms[0],
                    arms[1],
                    if bout::counts(punch) { ", counted" } else { "" },
                );
            }
            if punch.kind == rp::PunchKind::Kick {
                tally.kicks_landed[punch.by] += 1;
                kicked[punch.on] = Some(clock);
                continue;
            }
            if bout::clean(punch.struck) {
                tally.clean[punch.by] += 1;
                tally.counted[punch.by] += u32::from(bout::counts(punch));
                if game.world.fighter_fallen(punch.on) {
                    tally.hit_down[punch.on] += 1;
                    tally.counted_down[punch.on] += u32::from(bout::counts(punch));
                }
                tally.clean_speed[punch.by] += punch.speed;
                for (slow, &speed) in tally.slow[punch.by].iter_mut().zip(&SLOW_SPEEDS) {
                    *slow += u32::from(punch.speed < speed);
                }
                if punch.struck == rp::Struck::Body {
                    tally.to_body[punch.by] += 1;
                }
            }
        }
    }
    for fighter in [LEFT, RIGHT] {
        if let Some(since) = down_since[fighter] {
            println!(
                "fall {} {} seed {seed}: {} still down after {:.1} s from {since:.1} s, {} {}",
                level.name(),
                format!("{player:?}").to_lowercase(),
                if fighter == LEFT { "P" } else { "O" },
                clock - since,
                stage_name(&game.bout),
                how[fighter].join(" | "),
            );
        }
    }
    tally.outcome = tally
        .outcome
        .or_else(|| game.outcome().map(|(outcome, _)| outcome));
    if let Some(kept) = kept {
        println!(
            "kept fighting, {} {} seed {seed}: {:.0} s from {:.1} s on, clean punches {:?}, knocked down {:?}, longest down {:.1?} s, most tired {:?}, steps bone showed through whole skin {:?}",
            level.name(),
            format!("{player:?}").to_lowercase(),
            clock - kept.from,
            kept.from,
            game.bout.clean(),
            kept.knockdowns,
            kept.longest_down,
            kept.most_tired,
            [LEFT, RIGHT].map(|fighter| tally.bone_through_skin[fighter] - kept.bones[fighter]),
        );
    }
    for joint in game.world.bone_joints() {
        let body = game.world.bones()[joint.a].body as usize;
        if body < 2 && !joint.fracture_link && (joint.broken || joint.subluxated) {
            tally.joints_out[body] += 1;
        }
    }
    if watch_bones {
        let told = |fighter: usize| {
            let [off, stretched] = tally.strayed[fighter];
            format!(
                "flesh {:.0} px off its place at {:.2} s, stretched {:.0} px at {:.2} s",
                off.0, off.1, stretched.0, stretched.1
            )
        };
        println!(
            "strayed {} {} seed {seed}: P {}; O {}",
            level.name(),
            format!("{player:?}").to_lowercase(),
            told(LEFT),
            told(RIGHT),
        );
    }
    if tell_keys {
        keys.push(format!("wait={unpressed}"));
        println!(
            "keys of {} {} seed {seed}: {}",
            level.name(),
            format!("{player:?}").to_lowercase(),
            keys.join(":")
        );
    }
    if record {
        gesture.push(format!("wait={waited}"));
        println!(
            "gesture of {} {} seed {seed}: {}",
            level.name(),
            format!("{player:?}").to_lowercase(),
            gesture.join(":")
        );
    }
    if let Some(journal) = game.world.journal().filter(|_| story) {
        println!(
            "story of {} {} seed {seed} (a frame is a step, {:.4} s):",
            level.name(),
            format!("{player:?}").to_lowercase(),
            dt
        );
        for line in rp::inspect::story(&game.world, journal) {
            println!("  {line}");
        }
    }
    tally
}

/// The seconds the players kept fighting once a bout was over (`RP_KEEP`):
/// when they began on the bout's clock, the steps bone had shown through
/// whole skin until then, how often each fighter was knocked down, the
/// longest it was down at a time, and the most of its arms' strength it lost.
#[derive(Clone, Copy, Debug, Default)]
struct Kept {
    from: f64,
    bones: [u32; 2],
    knockdowns: [u32; 2],
    down_for: [f64; 2],
    longest_down: [f64; 2],
    most_tired: [f64; 2],
}

/// Milliseconds since the trial first read the clock, for timing steps and
/// the engine's phases (`rp::World::time_phases`).
fn clock_ms() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.0
}

/// `RP_COST=S`: how long a bout's steps take, every S seconds of its clock,
/// and what the world holds then (the module's doc).
struct Cost {
    every: f64,
    next: f64,
    steps: u32,
    total_ms: f64,
    slowest_ms: f64,
}

impl Cost {
    fn from_env() -> Option<Cost> {
        let every = std::env::var("RP_COST").ok()?.parse::<f64>().ok()?;
        Some(Cost {
            every,
            next: every,
            steps: 0,
            total_ms: 0.0,
            slowest_ms: 0.0,
        })
    }

    /// A step that took `ms` ended at `clock`; once S seconds are up, prints
    /// them and starts the next.
    fn stepped(
        &mut self,
        game: &mut Game,
        level: Level,
        player: Player,
        seed: u64,
        clock: f64,
        ms: f64,
    ) {
        self.steps += 1;
        self.total_ms += ms;
        self.slowest_ms = self.slowest_ms.max(ms);
        if clock + 1e-9 < self.next {
            return;
        }
        let world = &game.world;
        let stage = stage_name(&game.bout);
        let torn = world
            .springs()
            .iter()
            .filter(|spring| spring.broken)
            .count();
        let drops = world
            .fluids()
            .iter()
            .filter(|drop| drop.life > 0.0 && drop.volume > 0.0)
            .count();
        let stains = world
            .blood_stains()
            .iter()
            .filter(|stain| stain.volume > 0.0)
            .count();
        let bleeding = world.wounds().iter().filter(|wound| wound.active).count();
        let times = world.phase_times();
        let steps = times.steps.max(1) as f64;
        let mut phases: Vec<(&str, f64)> = times
            .phases
            .iter()
            .map(|phase| (phase.name, phase.total_ms / steps))
            .collect();
        phases.sort_by(|a, b| b.1.total_cmp(&a.1));
        // `RP_COST_PHASES=N` lists the N slowest phases rather than 6.
        let listed = std::env::var("RP_COST_PHASES")
            .ok()
            .and_then(|count| count.parse().ok())
            .unwrap_or(6);
        let phases: Vec<String> = phases
            .iter()
            .take(listed)
            .map(|(name, ms)| format!("{name} {ms:.2}"))
            .collect();
        println!(
            "{} {} seed {seed} {clock:5.0}s {stage:<8} step {:.2} ms (slowest {:.1}); points {} springs {} torn {torn} drops {drops} stains {stains} trails {} wounds {} ({bleeding} bleeding); fallen {}{}; tired P {:.2} O {:.2}; slowest phases {}",
            level.name(),
            format!("{player:?}").to_lowercase(),
            self.total_ms / f64::from(self.steps),
            self.slowest_ms,
            world.points().len(),
            world.springs().len(),
            world.blood_trails().len(),
            world.wounds().len(),
            u8::from(world.fighter_fallen(LEFT)),
            u8::from(world.fighter_fallen(RIGHT)),
            game.tiredness(LEFT),
            game.tiredness(RIGHT),
            phases.join(", "),
        );
        self.next += self.every;
        self.steps = 0;
        self.total_ms = 0.0;
        self.slowest_ms = 0.0;
        game.world.time_phases(Some(clock_ms));
    }
}

/// How `fighter` stands or lies: how high its hips are over the floor and
/// how far its trunk leans from upright, how far apart its feet stand, how
/// high its lowest part but its shins and feet is, all in body heights, and
/// how far off the other fighter stands.
fn posture(game: &Game, fighter: usize) -> String {
    let world = &game.world;
    let height = rp::world_frame().height;
    let part = |part: rp::BonePart| {
        world
            .bones()
            .iter()
            .filter(|bone| bone.body as usize == fighter && bone.part == part)
            .collect::<Vec<_>>()
    };
    let up = |y: f64| (world.floor_y() - y) / height;
    let (Some(pelvis), Some(skull)) = (
        part(rp::BonePart::Pelvis).first().copied(),
        part(rp::BonePart::Skull).first().copied(),
    ) else {
        return "in pieces".to_string();
    };
    let hips = pelvis.b;
    let feet: Vec<f64> = part(rp::BonePart::Foot)
        .iter()
        .map(|foot| foot.a.x)
        .collect();
    let apart = feet.iter().copied().fold(f64::MIN, f64::max)
        - feet.iter().copied().fold(f64::MAX, f64::min);
    let lean = (skull.a.x - hips.x).atan2(hips.y - skull.a.y);
    format!(
        "hips {:.2} up, trunk leaning {:+.2} rad, feet {:.2} apart, lowest part {:.2} up, {:.2} from the other",
        up(hips.y),
        lean,
        apart / height,
        world.fighter_low_point(fighter).map_or(f64::NAN, up),
        game.apart(),
    )
}

/// What `fighter` is doing, in a word, as `RP_TRACE_BOUT` prints it.
fn doing_word(game: &Game, fighter: usize) -> &'static str {
    let his = game.world.fighter_doing(fighter).unwrap_or_default();
    match his {
        _ if game.world.knocked_out(fighter) => "out",
        _ if his.fallen => "down",
        _ if his.kick.is_some() => "kicking",
        _ if his.punch.is_some() => "punching",
        _ if his.blocking => "blocking",
        _ if his.step.is_some_and(|step| step.forward) => "stepping in",
        _ if his.step.is_some() => "stepping back",
        _ if game.world.winded(fighter).is_some() => "winded",
        _ => "standing",
    }
}

/// What keeps `fighter` from fighting now, in a word, as `RP_TRACE_BOUT` prints it:
/// down, or folded over his belly by a kick.
fn hurt_word(game: &Game, fighter: usize) -> &'static str {
    let folded = (game.world.winded(fighter)).is_some_and(|hurt| opponent::folds_over(hurt));
    if game.world.fighter_fallen(fighter) {
        " down"
    } else if folded {
        " folded"
    } else {
        ""
    }
}

/// Where `bout` stands, in a word or two, as the trial prints it.
fn stage_name(bout: &bout::Bout) -> String {
    match bout.stage() {
        bout::Stage::Round(round) => format!("round {round}"),
        bout::Stage::Break(round) => format!("rest {round}"),
        bout::Stage::Over(_) => "over".to_string(),
        bout::Stage::Free => "free".to_string(),
    }
}

/// A move as a gesture writes it, the second fighter's with a 2 after its
/// word: `jab`, `cross2`, `step=in` (`capture.rs`).
fn move_word(fighter: usize, made: rp::Move) -> String {
    let who = if fighter == LEFT { "" } else { "2" };
    match made {
        rp::Move::Punch => format!("punch{who}"),
        rp::Move::BodyPunch => format!("body{who}"),
        rp::Move::Block(true) => format!("block{who}=on"),
        rp::Move::Block(false) => format!("block{who}=off"),
        rp::Move::Jab => format!("jab{who}"),
        rp::Move::Cross => format!("cross{who}"),
        rp::Move::Kick => format!("kick{who}"),
        rp::Move::StepIn => format!("step{who}=in"),
        rp::Move::StepOut => format!("step{who}=out"),
        rp::Move::Walk(way) => {
            let way = ["left", "off", "right"][(way.signum() + 1) as usize];
            format!("walk{who}={way}")
        }
        rp::Move::Shoved(newton_seconds) => format!("shove{who}={newton_seconds}"),
    }
}

/// Prints what each phase of the last step did to the skin over bone `bone`
/// where it shows farthest out, or lies nearest out (`RP_BARE_SKIN`), or at
/// the place `RP_BARE_PLACE=ALONG,ACROSS` names, as shares of the bone's
/// length (`rp::inspect::followed_skin`).
fn print_followed_skin(game: &Game, seed: u64, clock: f64, bone: usize, skin: &[[usize; 2]]) {
    let least = std::env::var("RP_BARE_MIN")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0.2);
    let each_run = std::env::var("RP_BARE_RUNS").is_ok();
    let place = std::env::var("RP_BARE_PLACE").ok().and_then(|value| {
        let (along, across) = value.split_once(',')?;
        Some((along.trim().parse().ok()?, across.trim().parse().ok()?))
    });
    let lines = rp::inspect::followed_skin(&game.world, bone, skin, place, least, each_run);
    for (index, line) in lines.iter().enumerate() {
        if index == 0 {
            println!("seed {seed}: {clock:6.2}s {line}");
            for fighter in [LEFT, RIGHT] {
                println!(
                    "    {}: {:?}",
                    if fighter == LEFT {
                        "player"
                    } else {
                        "opponent"
                    },
                    game.world.fighter_doing(fighter).unwrap_or_default().punch
                );
            }
        } else {
            println!("    {line}");
        }
    }
}

/// Prints a bone nearly showing through whole skin (`RP_BARE_NEAR`): which,
/// how far out and where, whose, and what punch each fighter was throwing, on
/// one line for a script to count.
fn print_near(
    game: &Game,
    level: Level,
    player: Player,
    seed: u64,
    clock: f64,
    bare: &rp::inspect::BareBone,
) {
    let bone = game.world.bones()[bare.bone];
    let punch = |fighter: usize| {
        let doing = game.world.fighter_doing(fighter).unwrap_or_default();
        doing.punch.map_or(String::from("none"), |punch| {
            let state = match (punch.landed, punch.going_out) {
                (true, _) => "landed",
                (false, true) => "out",
                (false, false) => "back",
            };
            format!("{:?}/{state}/{:.3}", punch.kind, punch.age).to_lowercase()
        })
    };
    println!(
        "nearly {} {} {seed} {clock:.2} fighter {} bone {} {} {:.2} px, player {}, opponent {}, down {} {}, at ({:.0}, {:.0})",
        level.name(),
        format!("{player:?}").to_lowercase(),
        bone.body,
        bare.bone,
        format!("{:?}", bone.part).to_lowercase(),
        bare.out,
        punch(LEFT),
        punch(RIGHT),
        game.world.fighter_fallen(LEFT),
        game.world.fighter_fallen(RIGHT),
        bare.farthest.x,
        bare.farthest.y,
    );
}

/// Prints what each phase of the last step did to bone `bone` and the
/// flesh tied to it (`RP_BARE_BONE`, `RP_BARE_TRACE`), how far it showed out
/// of the flesh, what its fighter was doing, and the limbs pressing on it.
fn print_followed(
    game: &Game,
    level: Level,
    player: Player,
    seed: u64,
    clock: f64,
    bone: usize,
    flesh: &[usize],
) {
    let least = std::env::var("RP_BARE_MIN")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0.5);
    let each_run = std::env::var("RP_BARE_RUNS").is_ok();
    let lines = rp::inspect::followed_phases(&game.world, bone, flesh, least, each_run);
    let Some((first, phases)) = lines.split_first() else {
        return;
    };
    let out = rp::inspect::bare_bones(&game.world)
        .into_iter()
        .find(|bare| bare.bone == bone)
        .map_or(0.0, |bare| bare.out);
    let body = game.world.bones()[bone].body as usize;
    println!(
        "{} {} seed {seed}: {clock:6.2}s {first}, out {out:.1} px; {:?}",
        level.name(),
        format!("{player:?}").to_lowercase(),
        game.world.fighter_doing(body).unwrap_or_default(),
    );
    for line in phases {
        println!("    {line}");
    }
    // The joints on it: how far each is turned against its range, how far
    // it has lately been stretched past its rest length and the loads its
    // two bones carry (what slips or tears it, `judge_bone_joints` in the
    // engine), what its hold and its range's stop gave over the last
    // substep, and whether it has slipped out of place or torn.
    for line in rp::inspect::joint_lines(&game.world, bone) {
        println!("    {line}");
    }
    let named = format!("bone {bone} ");
    for line in game
        .world
        .traced_clashes()
        .iter()
        .filter(|line| line.contains(&named))
    {
        println!("    {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bout::Stage;

    /// Plays `bouts`, each one round `seconds` long, and gives what each came
    /// to, in their order. Six at a time: bouts played at once share the
    /// memory's speed, and on sixteen cores 24 of them took 44 s four at a
    /// time, 37 s six at a time, 39 s eight at a time, and 50 s all at once.
    fn play_all(bouts: &[(Level, Player, u64)], seconds: f64) -> Vec<Tally> {
        const AT_ONCE: usize = 6;
        let rules = Rules {
            rounds: 1,
            round_seconds: seconds,
            break_seconds: 1.0,
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut played: Vec<(usize, Tally)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..AT_ONCE.min(bouts.len()))
                .map(|_| {
                    scope.spawn(|| {
                        let mut done = Vec::new();
                        loop {
                            let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(&(level, player, seed)) = bouts.get(index) else {
                                break done;
                            };
                            let tally = play_bout(style::PLAIN, level, player, seed, rules);
                            done.push((index, tally));
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().unwrap())
                .collect()
        });
        played.sort_by_key(|&(index, _)| index);
        played.into_iter().map(|(_, tally)| tally).collect()
    }

    /// Against a player who does nothing, the opponent comes into reach,
    /// lands most of what it throws, and loses no bout: over four bouts of
    /// fifteen seconds it lands 18 clean punches, from 3 to 6 a bout (from 2
    /// to 8 over ten).
    #[test]
    fn the_opponent_beats_a_player_who_does_nothing() {
        let tallies = play_all(
            &[1, 2, 3, 4].map(|seed| (Level::Normal, Player::Idle, seed)),
            15.0,
        );
        let landed: u32 = tallies.iter().map(|tally| tally.clean[RIGHT]).sum();
        assert!(landed >= 12, "{landed} clean punches: {tallies:?}");
        for tally in &tallies {
            assert!(
                2 * tally.clean[RIGHT] > tally.thrown[RIGHT] && tally.clean[LEFT] == 0,
                "{tally:?}"
            );
            let winner = tally.outcome.and_then(|outcome| outcome.winner);
            assert_eq!(winner, Some(RIGHT), "{tally:?}");
        }
    }

    /// Against a player who jabs about once a second, the opponent punches
    /// back as each jab comes home: over twelve bouts of fifteen seconds it
    /// counters at least four times in each fifteen seconds that both stand, more
    /// than half of what it throws, and lands as many clean punches. Over 48 such
    /// bouts it countered 5.7 times a bout, seven in ten of its punches, and landed
    /// 5.9; in four bouts, as few as this judged before, it countered from 12 to 31
    /// times. The strongest fighters put each other on the floor for 69 to 94 seconds
    /// of twelve bouts' 180, where nobody jabs: by the bout, the same opponent
    /// countered 31 to 55 times in twelve, by the time both stood 5 to 8 times in
    /// fifteen seconds (2027-01-01).
    #[test]
    fn the_opponent_counters() {
        const BOUTS: u32 = 12;
        let bouts: Vec<(Level, Player, u64)> = (1..=BOUTS)
            .map(|seed| (Level::Normal, Player::Jabber, seed.into()))
            .collect();
        let tallies = play_all(&bouts, 15.0);
        let sum = |of: fn(&Tally) -> u32| -> u32 { tallies.iter().map(of).sum() };
        let (counters, thrown) = (
            sum(|tally| tally.counters),
            sum(|tally| tally.thrown[RIGHT]),
        );
        let down: f64 = tallies.iter().flat_map(|tally| tally.down).sum();
        let stood = f64::from(BOUTS) - down / 15.0;
        assert!(
            f64::from(counters) >= 4.0 * stood && 2 * counters > thrown,
            "{counters} counters of {thrown} punches, {down:.0} s on the floor: {tallies:?}"
        );
        let clean = sum(|tally| tally.clean[RIGHT]);
        assert!(
            f64::from(clean) >= 4.0 * stood,
            "{clean} landed: {tallies:?}"
        );
    }

    /// A careful player, who punches about once a second and makes room when
    /// crowded, beats the easy opponent: over twelve bouts of fifteen seconds
    /// it lands more clean punches (one bout says little of a level: the user's
    /// word, 2026-12-01). And the hard opponent hits harder than the easy one:
    /// over twelve bouts against each, six with a player who does nothing and
    /// six with one who only jabs, it lands at least a quarter more clean
    /// punches for each second the two are in reach. Over 96 such bouts it
    /// lands 0.9 a second and the easy one 0.6 (2026-12-27). Counted by the
    /// bout, as this judged before, a knockdown looked like weakness: a player
    /// down on the floor is hit far less. Over any six seeds a hard opponent as good as today's
    /// passes 99.5 times in 100 and one no better than the easy one 2 times.
    /// Over three, as this judged until 2026-12-27, they passed 95 and 8 times,
    /// and an unlucky three stayed unlucky: after a small change of the engine
    /// a bout goes nearly the same way again. On the careful player hard need
    /// not do better than easy for now (the user's word, 2026-12-23).
    #[test]
    fn a_careful_player_beats_easy_and_hard_hits_harder() {
        const CAREFUL: u32 = 12;
        const EACH: u32 = 6;
        let against = |level: Level, player: Player, bouts: u32| {
            (1..=bouts).map(move |seed| (level, player, u64::from(seed)))
        };
        let both = |level: Level| {
            against(level, Player::Idle, EACH).chain(against(level, Player::Jabber, EACH))
        };
        let bouts: Vec<(Level, Player, u64)> = against(Level::Easy, Player::Boxer, CAREFUL)
            .chain(both(Level::Easy))
            .chain(both(Level::Hard))
            .collect();
        let played = play_all(&bouts, 15.0);
        let (careful, rest) = played.split_at(CAREFUL as usize);
        let (easy, hard) = rest.split_at(2 * EACH as usize);
        let each = |bouts: &[Tally], side: usize| -> Vec<u32> {
            bouts.iter().map(|bout| bout.clean[side]).collect()
        };
        let clean = |bouts: &[Tally], side: usize| -> u32 { each(bouts, side).iter().sum() };
        let (player, lands_on_it) = (clean(careful, LEFT), clean(careful, RIGHT));
        assert!(
            player > lands_on_it,
            "the careful player lands {player} clean punches on the easy opponent, which lands {lands_on_it}"
        );
        let a_second = |bouts: &[Tally]| -> f64 {
            let in_reach: f64 = bouts.iter().map(|bout| bout.in_reach).sum();
            f64::from(clean(bouts, RIGHT)) / in_reach
        };
        let (easy_lands, hard_lands) = (a_second(easy), a_second(hard));
        println!(
            "over {CAREFUL} bouts the careful player lands {player} clean punches on the easy opponent, which lands {lands_on_it}; on a player who stands and one who jabs the easy opponent lands {easy_lands:.2} a second in reach ({:?}) and the hard one {hard_lands:.2} ({:?})",
            each(easy, RIGHT),
            each(hard, RIGHT),
        );
        assert!(
            hard_lands >= 1.25 * easy_lands,
            "the hard opponent lands {hard_lands:.2} clean punches a second in reach ({:?}), the easy one {easy_lands:.2} ({:?})",
            each(hard, RIGHT),
            each(easy, RIGHT),
        );
    }

    /// A player who stands and hammers the punch buttons tires within the
    /// round and wastes more of its punches than a careful one, who stays
    /// fresher; the opponent, who picks its moments, stays fresher than either,
    /// though than the careful player only just (its arms lost 0.14 of their
    /// strength over these eight bouts, the player's 0.16).
    /// Over 36 bouts of a minute, twelve against each level, 53 of 100 of its
    /// punches land hard enough to count and 71 of a careful player's; before
    /// the fighters had faces, 53 and 72.
    ///
    /// Judged by the punches that count, as the bout is. Every touch was
    /// counted here before, and the light ones, which score nothing, move with
    /// the shape of the head: a face took the two from 24 in a hundred apart to
    /// 15 without a change in what either scores. The limit lies about halfway
    /// between the two as they are and hammering as good as careful play, over
    /// eight bouts each. And of those thrown at a fighter on his feet: one on the
    /// floor they pass over, whoever throws them, and he lies there the longer the
    /// harder he was hit, a third of the time by the strongest bodies (2027-01-01).
    #[test]
    fn a_masher_tires_and_wastes_its_punches() {
        const BOUTS: usize = 8;
        let bouts: Vec<(Level, Player, u64)> = [Player::Spammer, Player::Boxer]
            .into_iter()
            .flat_map(|player| (1..=BOUTS as u64).map(move |seed| (Level::Hard, player, seed)))
            .collect();
        let played = play_all(&bouts, 45.0);
        let (masher, careful) = played.split_at(BOUTS);
        let tired = |bouts: &[Tally], side: usize| -> f64 {
            bouts.iter().map(|bout| bout.tiredness[side]).sum::<f64>() / bouts.len() as f64
        };
        assert!(tired(masher, LEFT) > 0.18, "{masher:?}");
        for bouts in [masher, careful] {
            assert!(tired(bouts, RIGHT) < tired(bouts, LEFT), "{bouts:?}");
        }
        assert!(
            tired(careful, LEFT) < tired(masher, LEFT),
            "careful: {careful:?}\nmasher: {masher:?}"
        );
        let scored = |bouts: &[Tally]| {
            let sum = |of: fn(&Tally) -> u32| -> f64 { bouts.iter().map(of).sum::<u32>().into() };
            sum(|bout| bout.counted[LEFT] - bout.counted_down[RIGHT])
                / sum(|bout| bout.thrown[LEFT] - bout.thrown_down[RIGHT]).max(1.0)
        };
        assert!(
            scored(masher) < scored(careful) - 0.08,
            "{:.2} of the masher's punches counted, {:.2} of the careful player's",
            scored(masher),
            scored(careful)
        );
    }

    /// What the levels should do and do not yet: the normal opponent lands
    /// more clean punches than a player who only jabs, and the hard one more
    /// than a player who stands and hammers the punch buttons. The opponents
    /// of the hand-written fighters did (until v0.16); the AI's land 25 to
    /// the jabber's 39 and 10 to the masher's 32, and lose. It fails until
    /// they are stronger (`cargo test --release beats_a_jabber -- --ignored`).
    #[test]
    #[ignore]
    fn the_opponent_beats_a_jabber_and_a_masher() {
        let landed = |level: Level, player: Player, seeds: &[u64], seconds: f64| -> [u32; 2] {
            let bouts: Vec<_> = seeds.iter().map(|&seed| (level, player, seed)).collect();
            let tallies = play_all(&bouts, seconds);
            [LEFT, RIGHT].map(|side| tallies.iter().map(|tally| tally.clean[side]).sum())
        };
        let jabber = landed(Level::Normal, Player::Jabber, &[1, 2, 3, 4], 15.0);
        let masher = landed(Level::Hard, Player::Spammer, &[1], 45.0);
        assert!(
            jabber[RIGHT] > jabber[LEFT] && masher[RIGHT] > masher[LEFT],
            "clean punches, the player's and the opponent's: {jabber:?} against the jabber, {masher:?} against the masher"
        );
    }

    /// A bout of two short rounds: the bell ends the first; in the rest no
    /// punch is asked for, and none begins but one asked for just before the
    /// bell, and the fighters walk back to their corners, out of each other's
    /// reach; the second round begins; and the last bell gives a decision on
    /// clean punches, when the clock says so, whoever is down.
    #[test]
    fn rounds_end_and_the_fighters_go_back_to_their_corners() {
        let rules = Rules {
            rounds: 2,
            round_seconds: 6.0,
            break_seconds: 4.0,
        };
        let mut game = Game::with(5, Level::Normal, rules, rp::Materials::default());
        let mut script = Script::new(Player::Jabber, 5);
        let dt = game.world.materials().fixed_dt;
        let (mut nearest_in_round, mut apart_at_bell) = (f64::INFINITY, None);
        // How many steps the rest has gone on.
        let mut rested = 0;
        let mut was_punching = [false; 2];
        let on_the_clock = 2.0 * rules.round_seconds + rules.break_seconds;
        let mut lasted = 0.0;
        while game.outcome().is_none() && lasted < on_the_clock + 2.0 {
            lasted += dt;
            script.play(&mut game, dt);
            let moves = game.step();
            let stage = game.bout.stage();
            rested = if matches!(stage, Stage::Break(_)) {
                rested + 1
            } else {
                0
            };
            assert!(
                rested < 2
                    || moves.iter().all(|(_, made)| matches!(
                        made,
                        rp::Move::StepIn
                            | rp::Move::StepOut
                            | rp::Move::Walk(_)
                            | rp::Move::Block(false)
                    )),
                "a punch was asked for {rested} steps into the rest: {moves:?}"
            );
            for fighter in [LEFT, RIGHT] {
                let punching = game
                    .world
                    .fighter_doing(fighter)
                    .is_some_and(|doing| doing.punch.is_some());
                assert!(
                    rested <= 6 || !punching || was_punching[fighter],
                    "fighter {fighter} began a punch {rested} steps into the rest"
                );
                was_punching[fighter] = punching;
            }
            match stage {
                Stage::Round(1) => nearest_in_round = nearest_in_round.min(game.apart()),
                Stage::Round(2) if apart_at_bell.is_none() => apart_at_bell = Some(game.apart()),
                _ => {}
            }
        }
        assert!(
            nearest_in_round < REACH,
            "the fighters never came into reach"
        );
        let apart = apart_at_bell.expect("the second round never began");
        assert!(
            apart > REACH,
            "the second round began with the fighters {apart:.2} body heights apart"
        );
        println!(
            "over after {lasted:.1} s, {on_the_clock} on the clock, down {:?} times",
            game.bout.knockdowns()
        );
        assert!(
            game.outcome().is_some() && (lasted - on_the_clock).abs() < 0.1,
            "{:?} after {lasted:.2} s of {on_the_clock}",
            game.outcome()
        );
    }

    fn env_number(name: &str, default: f64) -> f64 {
        std::env::var(name)
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(default)
    }

    /// Prints what every level does against every scripted player: punches
    /// thrown and landed clean by each side; how many of the opponent's clean
    /// punches went to the body; the opponent's counters; and how the bouts
    /// ended.
    #[test]
    #[ignore]
    fn print_bouts() {
        let bouts = env_number("RP_BOUTS", 2.0) as u64;
        let round = env_number("RP_ROUND", 30.0);
        let rounds = env_number("RP_ROUNDS", 1.0) as u32;
        let rules = Rules {
            rounds,
            round_seconds: round,
            break_seconds: if rounds > 1 {
                Rules::default().break_seconds
            } else {
                1.0
            },
        };
        let only_level = std::env::var("RP_LEVEL").ok();
        let only_player = std::env::var("RP_PLAYER").ok();
        let only_style = std::env::var("RP_STYLE")
            .ok()
            .map(|name| style::named(&name).expect("RP_STYLE names an opponent"));
        let mut jobs = Vec::new();
        for level in Level::ALL {
            // The dummy, no bout at all, only when it is asked for.
            let wanted = match only_level.as_deref() {
                Some(name) => name == level.name(),
                None => level != Level::Dummy,
            };
            if !wanted {
                continue;
            }
            for player in Player::ALL {
                let name = format!("{player:?}").to_lowercase();
                if only_player.as_deref().is_some_and(|wanted| wanted != name) {
                    continue;
                }
                for seed in 1..=bouts {
                    // `RP_SEED=N` keeps that seed alone.
                    if env_number("RP_SEED", seed as f64) as u64 == seed {
                        jobs.push((level, player, seed));
                    }
                }
            }
        }
        let results: Vec<(Level, Player, u64, Tally)> = std::thread::scope(|scope| {
            let handles: Vec<_> = jobs
                .iter()
                .enumerate()
                .map(|(bout, &(level, player, seed))| {
                    let who = only_style.unwrap_or(style::ALL[bout % style::ALL.len()]);
                    scope.spawn(move || {
                        let tally = play_bout(who, level, player, seed, rules);
                        println!(
                            "{} {player:?} seed {seed}: against {}",
                            level.name(),
                            who.name
                        );
                        (level, player, seed, tally)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect()
        });
        println!(
            "{:<7} {:<8} {:>4}  {:>13} {:>13} {:>13} {:>13} {:>17} {:>17} {:>6} {:>8} {:>6} {:>9}  outcome",
            "level",
            "player",
            "seed",
            "thrown P/O",
            "clean P/O",
            "counted P/O",
            "m/s P/O",
            "<6.5/7/7.5 P",
            "<6.5/7/7.5 O",
            "body O",
            "counters",
            "reach",
            "O back/in"
        );
        // Each level against each player: bouts the player won, lost, and
        // drew, and the punches each side had counted and its tiredness at
        // the end, added up over its bouts.
        struct Row {
            level: Level,
            player: Player,
            outcomes: [u32; 3],
            counted: [f64; 2],
            tired: [f64; 2],
            bones: [u32; 2],
            folded: [u32; 2],
            joints_out: [u32; 2],
            /// Seconds pressed together, in all its bouts and the longest on
            /// end.
            pressed: [f64; 2],
            bouts: u32,
        }
        let mut summary: Vec<Row> = Vec::new();
        for (level, player, _, tally) in &results {
            let row = match summary
                .iter_mut()
                .position(|row| row.level == *level && row.player == *player)
            {
                Some(index) => &mut summary[index],
                None => {
                    summary.push(Row {
                        level: *level,
                        player: *player,
                        outcomes: [0; 3],
                        counted: [0.0; 2],
                        tired: [0.0; 2],
                        bones: [0; 2],
                        folded: [0; 2],
                        joints_out: [0; 2],
                        pressed: [0.0; 2],
                        bouts: 0,
                    });
                    summary.last_mut().unwrap()
                }
            };
            let slot = match tally.outcome.and_then(|outcome| outcome.winner) {
                Some(LEFT) => 0,
                Some(_) => 1,
                None => 2,
            };
            row.outcomes[slot] += 1;
            for fighter in [LEFT, RIGHT] {
                row.counted[fighter] += f64::from(tally.counted[fighter]);
                row.tired[fighter] += tally.tiredness[fighter];
                row.bones[fighter] += tally.bone_through_skin[fighter];
                row.folded[fighter] += tally.joints_folded[fighter];
                row.joints_out[fighter] += tally.joints_out[fighter];
            }
            row.pressed[0] += tally.pressed;
            row.pressed[1] = row.pressed[1].max(tally.pressed_longest);
            row.bouts += 1;
        }
        for (level, player, seed, tally) in results {
            let speed = |fighter: usize| {
                tally.clean_speed[fighter] / f64::from(tally.clean[fighter].max(1))
            };
            println!(
                "{:<7} {:<8} {:>4}  {:>6}/{:<6} {:>6}/{:<6} {:>6}/{:<6} {:>6.1}/{:<6.1} {:>17} {:>17} {:>6} {:>8} {:>5.0}s {:>4}/{:<4}  {:?}{}  tired P {:.2} (most {:.2}) O {:.2} (most {:.2}), kicks {}/{}, {}/{} landed, {}/{} clean, {:.0}/{:.0} J each, down after {}/{}, folded {:.1}/{:.1} s, pressed together {:.0} s ({:.0} on end), dazed {}/{} times, down after {}/{}, knocked down {}/{}, on the floor {:.1}/{:.1} s, the longest {:.1}/{:.1}, hit there {} of {}/{} of {}, hurt there {}/{}",
                level.name(),
                format!("{player:?}").to_lowercase(),
                seed,
                tally.thrown[0],
                tally.thrown[1],
                tally.clean[0],
                tally.clean[1],
                tally.counted[0],
                tally.counted[1],
                speed(0),
                speed(1),
                format!("{}/{}/{}", tally.slow[0][0], tally.slow[0][1], tally.slow[0][2]),
                format!("{}/{}/{}", tally.slow[1][0], tally.slow[1][1], tally.slow[1][2]),
                tally.to_body[1],
                tally.counters,
                tally.in_reach,
                tally.opponent_steps[0],
                tally.opponent_steps[1],
                tally.outcome,
                if tally.fell { "  FELL" } else { "" },
                tally.tiredness[0],
                tally.most_tired[0],
                tally.tiredness[1],
                tally.most_tired[1],
                tally.kicks[0],
                tally.kicks[1],
                tally.kicks_landed[0],
                tally.kicks_landed[1],
                tally.kicks_clean[0],
                tally.kicks_clean[1],
                tally.kicks_joules[0] / f64::from(tally.kicks_landed[0].max(1)),
                tally.kicks_joules[1] / f64::from(tally.kicks_landed[1].max(1)),
                tally.kicked_down[0],
                tally.kicked_down[1],
                tally.folded[0],
                tally.folded[1],
                tally.pressed,
                tally.pressed_longest,
                tally.dazed[0],
                tally.dazed[1],
                tally.dazed_down[0],
                tally.dazed_down[1],
                tally.knocked_down[0],
                tally.knocked_down[1],
                tally.down[0],
                tally.down[1],
                tally.longest_down[0],
                tally.longest_down[1],
                tally.hit_down[0],
                tally.thrown_down[0],
                tally.hit_down[1],
                tally.thrown_down[1],
                tally.hurt_down[0],
                tally.hurt_down[1],
            );
        }
        println!();
        println!("level   player   player won/lost/drew  counted P/O (mean)  tired P/O at the end  bone through skin P/O (steps, all bouts)  joints folded down P/O (steps)  joints out or torn P/O  pressed together (s, all bouts/longest on end)");
        for Row {
            level,
            player,
            outcomes,
            counted,
            tired,
            bones,
            folded,
            joints_out,
            pressed,
            bouts,
        } in summary
        {
            let bouts = f64::from(bouts.max(1));
            println!(
                "{:<7} {:<8} {:>10}/{}/{}        {:>6.1}/{:<6.1}        {:.2}/{:.2}             {}/{}                                    {}/{}                           {}/{}                     {:.0}/{:.0}",
                level.name(),
                format!("{player:?}").to_lowercase(),
                outcomes[0],
                outcomes[1],
                outcomes[2],
                counted[0] / bouts,
                counted[1] / bouts,
                tired[0] / bouts,
                tired[1] / bouts,
                bones[0],
                bones[1],
                folded[0],
                folded[1],
                joints_out[0],
                joints_out[1],
                pressed[0],
                pressed[1],
            );
        }
    }
}
