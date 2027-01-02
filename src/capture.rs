//! Screenshot mode, so the game can be filmed without anyone at the keys:
//! `realistic_physics_fight --capture OUT.png [options]` plays a script of
//! the players' moves one simulation step a frame in a window off the screen
//! (`rp::window`), saves the picture as a PNG, and exits. Native only.
//!
//! ```text
//! --size WXH[,WXH]  window size (default 1280x720); of several, each picture
//!                   is saved at every one, as OUT-WXH.png: a window only
//!                   changes how the fight is drawn, so one play shows them all
//! --script SPEC     the players' moves, steps separated by `:` (below)
//! --gesture SPEC    both fighters' moves as the engine writes and films
//!                   them (below), in place of a script; @FILE reads it
//!                   from FILE
//! --replay          gives the gesture's moves to the engine step for
//!                   step as they are, as a bout recorded by the trial
//!                   (`RP_GESTURE=1`) gave them: neither the players' keys,
//!                   the computer opponent, nor the game's rules play, so
//!                   the bout plays again exactly as it did
//! --frames N        steps to play (default: the script's own, plus 60)
//! --set NAME=VALUE  plays with an engine setting changed, as the engine's
//!                   own tools do (`Materials`), from the start or, after
//! --set-at STEP     from that many steps on, to show a change and the way
//!                   before from the same moment
//! --every N         also save the screen every N steps, as OUT-NNNN.png,
//! --from STEP       from that step on (default the first): the steps before
//!                   are played without a picture, so that a moment late in
//!                   a bout is there in seconds
//! --live            films the game as its player sees it, a picture for each
//!                   60th of a second of the player's time: in the slow
//!                   motion of a hard hit several pictures show one step, and
//!                   `--every N` keeps every Nth picture, numbered through;
//!                   its sound begins with its first picture
//! --seed S          what the computer opponent's decisions follow from
//!                   (default 1)
//! --level L         the opponent's level: easy, normal (the default),
//!                   hard, or dummy, which only stands there
//! --against NAME    who the opponent is (`style.rs`): gravity, orbit,
//!                   reaction, force, inertia, or chaos; the plain one the
//!                   bout trial plays unless given
//! --rounds N        how many rounds the bout has (default 3)
//! --round-seconds S how long a round lasts (default 60), and the rest
//! --break-seconds S between two (default 5): shorter for films of a
//!                   whole bout
//! --touch           draw the buttons as on a touch screen
//! --sandbox         show the Sandbox button, as the browser version does
//! --pad KIND        show a game controller's buttons, as when the player
//!                   uses one: playstation, xbox, or other
//! --hide PARTS      leave parts of the screen around the fight out, by
//!                   name, separated by commas: title (the game's and the
//!                   engine's versions), chips (the buttons along the top),
//!                   round (the round, its clock, and the clean punches),
//!                   tags (who plays each fighter, and its stamina bar),
//!                   buttons (the fighter's buttons along the bottom and
//!                   the second player's keys), cards (between rounds, the
//!                   end), or all; for films with captions of their own, such
//!                   as the YouTube Shorts
//! --floor Y         stand the fighters on the line Y pixels down the
//!                   window, in place of just above their buttons
//! --sound FILE      also write the game's sound for the play to FILE, a
//!                   WAV: what the game plays for each step, heard as the
//!                   game hears it and mixed as the game mixes it, one
//!                   step's time a step
//! ```
//!
//! Script steps: `wait=N` lets N steps pass. A fighter's move is its name with
//! the fighter's number, 1 the left and 2 the right: `punch1`, `kick1`, `left1`, and
//! `right1` press a punch, a kick, and a step to the left and to the right; `in1` and
//! `out1` step to the other and away from him, whichever way that is; `walk1=right`, `walk1=left` and
//! `walk1=off` hold a step's key and let it go; and `block1=on` and
//! `block1=off` hold the block and let it go. `player2` has
//! a second player take the right fighter, who then moves only as the script
//! says. `keep` has the players keep fighting once the fight is over, as the
//! button on its card does; `pause` pauses the fight, and once more has it go
//! on. `hold=NAME` and `release` draw one of the left fighter's buttons held
//! down (`punch1`, `left1`, ...), or one on the card that ends a fight (`again`,
//! `keep`), as a finger on it would, for pictures of the buttons in use. For
//! example `wait=70:in1:wait=40:punch1:hold=punch1:wait=10:release:wait=60`: the
//! AI takes the fighters after their first second.
//!
//! A gesture is the engine's way of writing both side-view fighters' moves, as
//! its capture mode films them (`--side --gesture`) and its random fights
//! print them (`print_random_fights` with `RP_SEED` and `RP_GESTURE=1`): a
//! tool and its place first, which the game passes over, then `wait=N`, `punch`,
//! `kick`, `block=on`, `block=off`, `step=in`, and `step=out`, the second fighter's with a 2
//! after the word (`punch2`, `step2=in`); a `jab` and a `cross`, for which the game has no
//! buttons, are punches here. Both fighters move only as it says, so an
//! engine fight of punches plays in the game step for step as it played there, unless a
//! fighter steps past the ring's edge, which the game's rules stop. With
//! `--replay` the moves reach the engine as written, on the steps written: a
//! bout the trial recorded, its own opponent's decisions included, plays again
//! step for step, on the engine the game is built on, and the same moves on
//! another engine show what that engine does with them. Every saved frame
//! names each bone showing through unbroken skin there and where on the screen
//! it shows.
//!
//! Besides each punch that lands, each knockdown, and the ending, the capture
//! prints every move either fighter sets off, the computer opponent's too, on
//! its step (`step 212: the right fighter steps out`), to find the moments
//! worth filming.

use std::env;
use std::path::{Path, PathBuf};
use std::process;

use macroquad::prelude::*;

use crate::bout::Rules;
use crate::controls::{Act, Button};
use crate::game::{Game, LEFT, RIGHT};
use crate::hud::{self, Layout, Prompts};
use crate::opponent::Level;
use crate::pads::PadKind;
use crate::page::button_name;
use crate::style::{self, Style};

/// A capture asked for on the command line.
pub struct Request {
    path: PathBuf,
    script: Vec<Step>,
    frames: Option<usize>,
    every: Option<usize>,
    /// The first step `every` saves the screen on (`--from`).
    from: usize,
    /// Films the game as its player sees it (`--live`).
    live: bool,
    seed: u64,
    level: Level,
    who: Style,
    rules: Rules,
    touch: bool,
    sandbox: bool,
    /// The game controller whose buttons the screen shows, if any.
    pad: Option<PadKind>,
    /// With `--replay`, the moves the engine is given on each step, each
    /// with its fighter, in place of a script.
    replay: Option<Vec<Vec<(usize, realistic_physics::Move)>>>,
    /// Engine settings to change (`--set`), each with how many steps are
    /// played before it changes (`--set-at`), none from the start.
    settings: Vec<(Option<usize>, String, String)>,
    /// The parts of the screen around the fight that are drawn (`--hide`).
    parts: hud::Parts,
    /// The line the fighters stand on, in window pixels (`--floor`).
    floor: Option<f32>,
    /// Where the game's sound for the play goes (`--sound`).
    sound: Option<PathBuf>,
    /// The window sizes each picture is saved at (`--size`).
    sizes: Vec<(i32, i32)>,
}

/// One step of a capture's script.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Wait(usize),
    Press(usize, Act),
    /// A step toward the other fighter, or away from him.
    Toward(usize, bool),
    /// The block, held or let go.
    Block(usize, bool),
    /// A fighter's player holds a step's key, to the left (-1) or to the right (1), or none (0).
    Walk(usize, i8),
    SecondPlayer,
    KeepFighting,
    Pause,
    Show(Button),
    Release,
}

/// The length of a picture filmed live (`--live`), in seconds: a frame of a 60
/// Hz screen.
const LIVE_FRAME: f64 = 1.0 / 60.0;

/// The window size `--size` asks for, if any: the first of several.
pub fn window_size() -> Option<(i32, i32)> {
    let args: Vec<String> = env::args().collect();
    if !args.iter().any(|arg| arg == "--capture") {
        return None;
    }
    sizes(&args).first().copied()
}

/// Every window size `--size` asks for.
fn sizes(args: &[String]) -> Vec<(i32, i32)> {
    let Some(sizes) = value(args, "--size") else {
        return Vec::new();
    };
    let read = |size: &str| {
        let (w, h) = size.trim().split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    };
    sizes
        .split(',')
        .map(|size| {
            read(size).unwrap_or_else(|| {
                fail(&format!("--size wants WIDTHxHEIGHT, not `{size}`"));
            })
        })
        .collect()
}

/// The capture the command line asks for, if it asks for one.
pub fn request() -> Option<Request> {
    let args: Vec<String> = env::args().collect();
    let path = PathBuf::from(value(&args, "--capture")?);
    let gesture = value(&args, "--gesture").map(|spec| match spec.strip_prefix('@') {
        Some(file) => std::fs::read_to_string(file)
            .unwrap_or_else(|error| fail(&format!("cannot read {file}: {error}"))),
        None => spec,
    });
    let replay = args.iter().any(|arg| arg == "--replay");
    let script = match (value(&args, "--script"), &gesture) {
        (Some(_), Some(_)) => fail("--script and --gesture each give the moves; pass one"),
        (Some(spec), None) => parse(&spec).unwrap_or_else(|error| fail(&error)),
        (None, Some(_)) if replay => Vec::new(),
        (None, Some(spec)) => parse_gesture(spec).unwrap_or_else(|error| fail(&error)),
        (None, None) => Vec::new(),
    };
    let replay = replay.then(|| {
        let spec = gesture.unwrap_or_else(|| fail("--replay plays a --gesture"));
        parse_replay(&spec).unwrap_or_else(|error| fail(&error))
    });
    let number = |name: &str| {
        value(&args, name).map(|text| {
            text.parse::<usize>()
                .unwrap_or_else(|_| fail(&format!("{name} wants a number, not `{text}`")))
        })
    };
    let level = match value(&args, "--level") {
        None => Level::Normal,
        Some(name) => Level::ALL
            .into_iter()
            .find(|level| level.name() == name)
            .unwrap_or_else(|| {
                fail(&format!(
                    "--level wants easy, normal, hard, or dummy, not `{name}`"
                ))
            }),
    };
    let seconds = |name: &str, default: f64| {
        value(&args, name).map_or(default, |text| {
            text.parse::<f64>()
                .ok()
                .filter(|seconds| *seconds > 0.0)
                .unwrap_or_else(|| fail(&format!("{name} wants seconds, not `{text}`")))
        })
    };
    let pad = value(&args, "--pad").map(|name| {
        PadKind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .unwrap_or_else(|| {
                fail(&format!(
                    "--pad wants playstation, xbox, or other, not `{name}`"
                ))
            })
    });
    let defaults = Rules::default();
    let rules = Rules {
        rounds: number("--rounds").map_or(defaults.rounds, |rounds| rounds.max(1) as u32),
        round_seconds: seconds("--round-seconds", defaults.round_seconds),
        break_seconds: seconds("--break-seconds", defaults.break_seconds),
    };
    let mut parts = hud::Parts::ALL;
    if let Some(names) = value(&args, "--hide") {
        for name in names
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            if !parts.hide(name) {
                fail(&format!(
                    "--hide knows {}, and all, not `{name}`",
                    hud::Parts::NAMES.join(", ")
                ));
            }
        }
    }
    let floor = value(&args, "--floor").map(|text| {
        text.parse::<f32>()
            .ok()
            .filter(|y| *y > 0.0)
            .unwrap_or_else(|| {
                fail(&format!(
                    "--floor wants pixels down the window, not `{text}`"
                ))
            })
    });
    Some(Request {
        path,
        script,
        frames: number("--frames"),
        every: number("--every"),
        from: number("--from").unwrap_or(0),
        live: args.iter().any(|arg| arg == "--live"),
        seed: number("--seed").unwrap_or(1) as u64,
        level,
        who: value(&args, "--against").map_or(style::PLAIN, |name| {
            style::named(&name).unwrap_or_else(|| {
                let names = style::ALL.map(|style| style.name.to_ascii_lowercase());
                fail(&format!(
                    "--against wants {}, not `{name}`",
                    names.join(", ")
                ))
            })
        }),
        rules,
        touch: args.iter().any(|arg| arg == "--touch"),
        sandbox: args.iter().any(|arg| arg == "--sandbox"),
        pad,
        replay,
        settings: settings(&args),
        parts,
        floor,
        sound: value(&args, "--sound").map(PathBuf::from),
        sizes: sizes(&args),
    })
}

/// Each `--set NAME=VALUE`, with the `--set-at` step before it, if any.
fn settings(args: &[String]) -> Vec<(Option<usize>, String, String)> {
    let mut at = None;
    let mut settings = Vec::new();
    for pair in args.windows(2) {
        match pair[0].as_str() {
            "--set-at" => {
                at = Some(pair[1].parse().unwrap_or_else(|_| {
                    fail(&format!(
                        "--set-at wants a number of steps, not `{}`",
                        pair[1]
                    ))
                }));
            }
            "--set" => {
                let (name, value) = pair[1]
                    .split_once('=')
                    .unwrap_or_else(|| fail(&format!("--set wants NAME=VALUE, not `{}`", pair[1])));
                settings.push((at, name.to_string(), value.to_string()));
            }
            _ => {}
        }
    }
    settings
}

fn value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|at| args.get(at + 1))
        .cloned()
}

fn fail(message: &str) -> ! {
    eprintln!("capture: {message}");
    process::exit(2);
}

/// The button of a fighter's move, by its name with the fighter's number.
fn fighter_button(name: &str) -> Option<Button> {
    [LEFT, RIGHT]
        .into_iter()
        .flat_map(|fighter| {
            Act::ALL
                .into_iter()
                .map(move |act| Button::Act(fighter, act))
        })
        .find(|&button| button_name(button) == name)
}

/// The button of the card that ends a fight, by its name: `again`, `keep`.
fn card_button(name: &str) -> Option<Button> {
    [Button::Again, Button::KeepFighting]
        .into_iter()
        .find(|&button| button_name(button) == name)
}

fn parse(spec: &str) -> Result<Vec<Step>, String> {
    spec.split(':')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, setting) = match part.split_once('=') {
                Some((name, setting)) => (name, Some(setting)),
                None => (part, None),
            };
            match (name, setting, fighter_button(name)) {
                ("wait", Some(steps), _) => steps
                    .parse()
                    .map(Step::Wait)
                    .map_err(|_| format!("`{part}` wants a number of steps")),
                ("hold", Some(button), _) => fighter_button(button)
                    .or_else(|| card_button(button))
                    .map(Step::Show)
                    .ok_or_else(|| format!("no button `{button}`")),
                ("player2", None, _) => Ok(Step::SecondPlayer),
                ("keep", None, _) => Ok(Step::KeepFighting),
                ("pause", None, _) => Ok(Step::Pause),
                ("release", None, _) => Ok(Step::Release),
                ("in1", None, _) => Ok(Step::Toward(LEFT, true)),
                ("out1", None, _) => Ok(Step::Toward(LEFT, false)),
                ("in2", None, _) => Ok(Step::Toward(RIGHT, true)),
                ("out2", None, _) => Ok(Step::Toward(RIGHT, false)),
                ("walk1" | "walk2", Some(way), _) => {
                    let fighter = if name == "walk1" { LEFT } else { RIGHT };
                    walk_way(way)
                        .map(|way| Step::Walk(fighter, way))
                        .ok_or_else(|| format!("`{part}` walks left, right, or off"))
                }
                (_, Some(held @ ("on" | "off")), Some(Button::Act(fighter, Act::Block))) => {
                    Ok(Step::Block(fighter, held == "on"))
                }
                (_, None, Some(Button::Act(fighter, act))) if act != Act::Block => {
                    Ok(Step::Press(fighter, act))
                }
                _ => Err(format!("unknown script step `{part}`")),
            }
        })
        .collect()
}

/// Which way a held step's key walks, as a script and a gesture write it.
fn walk_way(word: &str) -> Option<i8> {
    match word {
        "left" => Some(-1),
        "right" => Some(1),
        "off" => Some(0),
        _ => None,
    }
}

/// A gesture's words that are strikes, and so no tool at its beginning.
const STRIKES: [&str; 8] = [
    "punch", "punch2", "jab", "jab2", "cross", "cross2", "kick", "kick2",
];

/// The steps of an engine gesture (the module's notes): both fighters
/// played by it, the tool and its place passed over.
fn parse_gesture(spec: &str) -> Result<Vec<Step>, String> {
    let mut steps = vec![Step::SecondPlayer];
    let parts = spec
        .split(':')
        .map(str::trim)
        .filter(|part| !part.is_empty());
    for (index, part) in parts.enumerate() {
        // The tool, first, and the place it starts at, which the side-view
        // fighters never hold.
        let tool = index == 0 && !part.contains('=') && !STRIKES.contains(&part);
        if tool || part.contains(',') {
            continue;
        }
        let (word, setting) = match part.split_once('=') {
            Some((word, setting)) => (word, Some(setting)),
            None => (part, None),
        };
        let (base, fighter) = match word.strip_suffix('2') {
            Some(base) => (base, RIGHT),
            None => (word, LEFT),
        };
        steps.push(match (base, setting) {
            ("wait", Some(frames)) => Step::Wait(
                frames
                    .parse()
                    .map_err(|_| format!("`{part}` wants a number of steps"))?,
            ),
            ("punch" | "jab" | "cross", None) => Step::Press(fighter, Act::Punch),
            ("kick", None) => Step::Press(fighter, Act::Kick),
            ("body", None) => Step::Press(fighter, Act::Body),
            ("block", Some("on")) => Step::Block(fighter, true),
            ("block", Some("off")) => Step::Block(fighter, false),
            ("step", Some("in")) => Step::Toward(fighter, true),
            ("step", Some("out")) => Step::Toward(fighter, false),
            ("walk", Some(way)) => Step::Walk(
                fighter,
                walk_way(way).ok_or_else(|| format!("`{part}` walks left, right, or off"))?,
            ),
            ("shove", _) => return Err(format!("the game has no shoves: `{part}`")),
            _ => return Err(format!("unknown gesture step `{part}`")),
        });
    }
    Ok(steps)
}

/// The moves an engine gesture gives on each step (the module's notes), for
/// `--replay`: its tool and place passed over, each `wait=N` moving on N
/// steps.
fn parse_replay(spec: &str) -> Result<Vec<Vec<(usize, realistic_physics::Move)>>, String> {
    use realistic_physics::Move;
    let mut steps: Vec<Vec<(usize, Move)>> = vec![Vec::new()];
    let parts = spec
        .split(':')
        .map(str::trim)
        .filter(|part| !part.is_empty());
    for (index, part) in parts.enumerate() {
        let tool = index == 0 && !part.contains('=') && !STRIKES.contains(&part);
        if tool || part.contains(',') {
            continue;
        }
        let (word, setting) = match part.split_once('=') {
            Some((word, setting)) => (word, Some(setting)),
            None => (part, None),
        };
        let (base, fighter) = match word.strip_suffix('2') {
            Some(base) => (base, RIGHT),
            None => (word, LEFT),
        };
        let made = match (base, setting) {
            ("wait", Some(frames)) => {
                let frames: usize = frames
                    .parse()
                    .map_err(|_| format!("`{part}` wants a number of steps"))?;
                steps.extend((0..frames).map(|_| Vec::new()));
                continue;
            }
            ("punch", None) => Move::Punch,
            ("block", Some("on")) => Move::Block(true),
            ("block", Some("off")) => Move::Block(false),
            ("jab", None) => Move::Jab,
            ("cross", None) => Move::Cross,
            ("kick", None) => Move::Kick,
            ("step", Some("in")) => Move::StepIn,
            ("step", Some("out")) => Move::StepOut,
            ("walk", Some(way)) => Move::Walk(
                walk_way(way).ok_or_else(|| format!("`{part}` walks left, right, or off"))?,
            ),
            ("shove", Some(newton_seconds)) => Move::Shoved(
                newton_seconds
                    .parse()
                    .map_err(|_| format!("`{part}` wants newton seconds"))?,
            ),
            _ => return Err(format!("unknown gesture step `{part}`")),
        };
        steps.last_mut().expect("a step").push((fighter, made));
    }
    // The last step's own wait leaves an empty step after it.
    if steps.last().is_some_and(Vec::is_empty) {
        steps.pop();
    }
    Ok(steps)
}

/// Plays the script and saves the screen.
pub async fn run(request: Request) {
    warm_glyphs().await;
    let mut materials = realistic_physics::Materials::default();
    let from_the_start: Vec<(String, String)> = request
        .settings
        .iter()
        .filter(|(at, ..)| at.is_none())
        .map(|(_, name, value)| (name.clone(), value.clone()))
        .collect();
    for (name, value) in &from_the_start {
        materials
            .set(name, value)
            .unwrap_or_else(|error| fail(&error));
    }
    // The engine lays them over the body the AI learned on, whose own
    // settings would win over the materials' otherwise.
    realistic_physics::scenarios::use_settings(from_the_start);
    let mut game = Game::against(
        request.who,
        request.seed,
        request.level,
        request.rules,
        materials,
    );
    let length: usize = match &request.replay {
        Some(replay) => replay.len(),
        None => request
            .script
            .iter()
            .map(|step| match step {
                Step::Wait(frames) => *frames,
                _ => 0,
            })
            .sum(),
    };
    let frames = request.frames.unwrap_or(length + 60);
    let mut script = request.script.iter().copied().peekable();
    let mut waiting = 0;
    let mut shown: Vec<Button> = Vec::new();
    let mut second_player = false;
    let mut walks = [0_i8; 2];
    // The game hears the world after each step and mixes it as it plays it
    // (`main.rs`: `Game::advance` and `Player`), one step's time a step.
    let bank = request
        .sound
        .as_ref()
        .map(|_| realistic_physics::sound::SoundBank::render());
    let mut sound = bank.as_ref().map(|bank| {
        (
            realistic_physics::sound::Foley::new(),
            realistic_physics::sound::Mixdown::new(bank, game.world.materials().fixed_dt),
        )
    });
    // The pictures filmed live so far, saved or not.
    let mut filmed = 0;
    for frame in 0..frames {
        // Filmed live, the frames of slow motion that bring no step yet are
        // pictures too, and as long in the sound.
        while request.live && game.running && game.steps_due(LIVE_FRAME) == 0 {
            let mix = sound.as_mut().map(|(_, mix)| mix);
            film(&mut game, &request, &shown, frame, &mut filmed, mix).await;
        }
        for (_, name, value) in request
            .settings
            .iter()
            .filter(|(at, ..)| *at == Some(frame))
        {
            game.world
                .set_setting(name, value)
                .unwrap_or_else(|error| fail(&error));
        }
        // Every step of the script due by this frame.
        while waiting == 0 && request.replay.is_none() {
            let Some(step) = script.next() else {
                break;
            };
            match step {
                Step::Wait(frames) => waiting = frames,
                Step::Press(fighter, act) => game.press(fighter, act),
                Step::Toward(fighter, toward) => {
                    let way = if toward { 1.0 } else { -1.0 } * game.faces(fighter);
                    game.press(fighter, if way > 0.0 { Act::Right } else { Act::Left });
                }
                Step::Block(fighter, held) => game.block(fighter, held),
                Step::Walk(fighter, way) => walks[fighter] = way,
                Step::SecondPlayer => second_player = true,
                Step::KeepFighting => game.keep_fighting(),
                Step::Pause => game.running = !game.running,
                Step::Show(button) => shown.push(button),
                Step::Release => shown.clear(),
            }
        }
        waiting = waiting.saturating_sub(1);
        if second_player {
            game.second_player_joins();
        }
        for fighter in [LEFT, RIGHT] {
            game.walk(fighter, walks[fighter] < 0, walks[fighter] > 0);
        }
        let ended = game.outcome().is_some();
        let knockdowns = game.bout.knockdowns();
        let doing_before = [LEFT, RIGHT].map(|fighter| game.world.fighter_doing(fighter));
        match &request.replay {
            Some(replay) => game.step_moves(replay.get(frame).map_or(&[][..], Vec::as_slice)),
            None if game.running => {
                game.step();
            }
            None => {}
        }
        // Filmed live, the game itself says when each step is heard (`film`).
        if let Some((foley, mix)) = sound.as_mut().filter(|_| !request.live) {
            mix.step(&foley.hear(&game.world));
        }
        let side = |fighter: usize| if fighter == LEFT { "left" } else { "right" };
        // Each move either fighter sets off, the computer opponent's too, as
        // the screen shows them, to find the moments a film shows.
        for fighter in [LEFT, RIGHT] {
            if let (Some(before), Some(now)) =
                (doing_before[fighter], game.world.fighter_doing(fighter))
            {
                for change in moves_between(&before, &now) {
                    println!("step {}: the {} fighter {change}", frame + 1, side(fighter));
                }
            }
        }
        // Every punch that landed and on what, numbered as the saved frames
        // are, to find the moments worth filming slowly.
        for punch in game.world.landed_punches() {
            println!(
                "step {}: the {} fighter's {:?} landed on the {:?} at {:.1} m/s",
                frame + 1,
                side(punch.by),
                punch.kind,
                punch.struck,
                punch.speed
            );
        }
        // And each kick that hurt the one it landed on, once its worst is over.
        let dt = game.world.materials().fixed_dt;
        for fighter in [LEFT, RIGHT] {
            let hurt = game.world.winded(fighter);
            if let Some((_, hurts)) = hurt.filter(|(since, _)| (0.1..0.1 + dt).contains(since)) {
                println!(
                    "step {}: a kick to the body hurts the {} fighter, {:.0} of 100",
                    frame + 1,
                    side(fighter),
                    100.0 * hurts
                );
            }
        }
        for fighter in [LEFT, RIGHT] {
            let times = game.bout.knockdowns()[fighter];
            if times > knockdowns[fighter] {
                println!(
                    "step {}: the {} fighter was knocked down, knockdown {times}, the fighters {:.2} body heights apart",
                    frame + 1,
                    side(fighter),
                    game.apart()
                );
            }
        }
        if let (false, Some((outcome, _))) = (ended, game.outcome()) {
            // How the fight ended, for scripts that play one to its end.
            let [left, right] = game.bout.clean();
            let how = match outcome.winner {
                Some(winner) => {
                    format!(
                        "the {} fighter won on points, {left} to {right}",
                        side(winner)
                    )
                }
                None => format!("a draw on points, {left} each"),
            };
            println!("step {}: {how}", frame + 1);
        }
        if request.live {
            let mix = sound.as_mut().map(|(_, mix)| mix);
            film(&mut game, &request, &shown, frame + 1, &mut filmed, mix).await;
        } else if let Some(every) = request.every.filter(|&every| every > 0) {
            if frame + 1 >= request.from && (frame + 1) % every == 0 {
                save(&game, &request, &shown, Some(frame + 1)).await;
            }
        }
    }
    if let (Some(path), Some((_, mix))) = (&request.sound, sound) {
        std::fs::write(path, realistic_physics::sound::wav_bytes(&mix.finish()))
            .unwrap_or_else(|error| fail(&format!("cannot write {}: {error}", path.display())));
        println!("wrote {}", path.display());
    }
    save(&game, &request, &shown, None).await;
}

/// The window's layout as the capture asks for it: the fighters standing on
/// `--floor` where it is given.
fn layout(request: &Request) -> Layout {
    let mut layout = Layout::new(
        screen_width(),
        screen_height(),
        request.touch,
        request.sandbox,
        Prompts {
            left: request.pad,
            connected: request.pad,
        },
    );
    if let Some(floor) = request.floor {
        layout.bottom = floor;
        layout.floor = floor;
    }
    layout
}

/// A picture filmed live after `step` steps: the game as its player's screen
/// shows it now, between its last two steps, saved if `--every` and `--from`
/// want it, and what is heard with it added to `mix`.
async fn film(
    game: &mut Game,
    request: &Request,
    held: &[Button],
    step: usize,
    filmed: &mut usize,
    mix: Option<&mut realistic_physics::sound::Mixdown<'_>>,
) {
    // Whether it is saved or not: here the game cuts to a hard hit.
    let was = game.impact.showing();
    game.blend();
    let now = game.impact.showing();
    if game.impact.slowed() && now != was {
        println!(
            "picture {}, step {step}: slow motion, {now:?}, from step {:.1}",
            *filmed + 1,
            game.shown_at()
        );
    }
    let mut heard = realistic_physics::sound::Heard::default();
    for sensed in game.take_sensed() {
        heard.cues.extend(sensed.heard.cues);
        heard.beds = sensed.heard.beds;
    }
    if step >= request.from {
        if let Some(mix) = mix {
            mix.step(&heard);
        }
        *filmed += 1;
        if request
            .every
            .is_some_and(|every| every > 0 && *filmed % every == 0)
        {
            save(game, request, held, Some(*filmed)).await;
        }
    }
    game.restore();
}

/// Draws the game as it is and saves the screen, at each size asked for;
/// `step` names a frame saved on the way.
async fn save(game: &Game, request: &Request, held: &[Button], step: Option<usize>) {
    if request.sizes.len() < 2 {
        save_as(game, request, held, step_path(&request.path, step)).await;
        return;
    }
    for &(width, height) in &request.sizes {
        resize(width, height).await;
        let path = sized_path(&request.path, width, height);
        save_as(game, request, held, step_path(&path, step)).await;
    }
}

/// Makes the window `width` by `height`, which takes a frame or two.
async fn resize(width: i32, height: i32) {
    let wanted = (width as f32, height as f32);
    for _ in 0..60 {
        if (screen_width(), screen_height()) == wanted {
            return;
        }
        request_new_screen_size(wanted.0, wanted.1);
        next_frame().await;
    }
    fail(&format!(
        "the window did not become {width}x{height}: it is {}x{}",
        screen_width(),
        screen_height()
    ));
}

/// Draws the game as it is and saves the screen as `path`.
async fn save_as(game: &Game, request: &Request, held: &[Button], path: PathBuf) {
    let layout = layout(request);
    hud::draw_parts(game, &layout, held, request.parts);
    next_frame().await;
    hud::draw_parts(game, &layout, held, request.parts);
    // Each bone showing through unbroken skin, and where on the screen.
    let view = layout.view(&game.camera);
    for bare in realistic_physics::inspect::bare_bones(&game.world) {
        if realistic_physics::inspect::shown(&game.world, &bare)
            == Some(realistic_physics::inspect::Shown::Whole)
        {
            let at = view.to_screen(bare.farthest);
            println!(
                "{}: bone {} ({}) shows {:.1} px through unbroken skin, on the screen at ({:.0}, {:.0})",
                path.display(),
                bare.bone,
                realistic_physics::inspect::bone_name(&game.world, bare.bone),
                bare.out,
                at.x,
                at.y
            );
        }
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|error| fail(&format!("cannot create {}: {error}", parent.display())));
    }
    // The screen's alpha is whatever the last thing drawn on each pixel left
    // there (translucent buttons and flesh leave it as low as 106), not how
    // opaque the screen is: saved as it is, viewers drew the shot over their
    // own background, washed out. The colours are what the screen shows.
    let mut shot = get_screen_data();
    for pixel in shot.bytes.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    shot.export_png(&path.to_string_lossy());
    println!("wrote {}", path.display());
    next_frame().await;
}

/// What a fighter set off between two of its read-outs
/// (`World::fighter_doing`), in words: a punch thrown (a younger punch than
/// before is a new one), a kick, a step taken, and going down or standing again.
fn moves_between(before: &realistic_physics::Doing, now: &realistic_physics::Doing) -> Vec<String> {
    let mut moves = Vec::new();
    if let Some(punch) = now.punch {
        if before.punch.map_or(true, |was| punch.age < was.age) {
            moves.push(format!("throws a {:?}", punch.kind));
        }
    }
    if let Some(kick) = now.kick {
        if before.kick.map_or(true, |was| kick.age < was.age) {
            moves.push("kicks".to_string());
        }
    }
    if let Some(step) = now.step {
        if before.step.map_or(true, |was| step.progress < was.progress) {
            let way = if step.forward { "in" } else { "out" };
            moves.push(format!("steps {way}"));
        }
    }
    if now.fallen != before.fallen {
        let how = if now.fallen {
            "goes down"
        } else {
            "stands again"
        };
        moves.push(how.to_string());
    }
    moves
}

/// OUT-568x232.png, for one of several window sizes.
fn sized_path(path: &Path, width: i32, height: i32) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{stem}-{width}x{height}.png"))
}

/// OUT.png, or OUT-0012.png for a frame saved on the way.
fn step_path(path: &Path, step: Option<usize>) -> PathBuf {
    let Some(step) = step else {
        return path.to_path_buf();
    };
    let stem = path.file_stem().map_or_else(
        || "capture".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    path.with_file_name(format!("{stem}-{step:04}.png"))
}

/// Draws every character the screen uses at its text sizes once, before any
/// screen grab: text drawn for the first time grows the glyph atlas partway
/// through a frame and garbles it.
async fn warm_glyphs() {
    let characters: String = (' '..='~').collect();
    for size in hud::TEXT_SIZES {
        draw_text(&characters, 0.0, size, size, WHITE);
    }
    next_frame().await;
    clear_background(BLACK);
    next_frame().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_reads_as_its_steps() {
        let steps =
            parse("in1:wait=30:punch1:hold=punch1:wait=40:release:kick1:player2:block2=on:left2:block2=off:out2")
                .unwrap();
        assert_eq!(
            steps,
            vec![
                Step::Toward(LEFT, true),
                Step::Wait(30),
                Step::Press(LEFT, Act::Punch),
                Step::Show(Button::Act(LEFT, Act::Punch)),
                Step::Wait(40),
                Step::Release,
                Step::Press(LEFT, Act::Kick),
                Step::SecondPlayer,
                Step::Block(RIGHT, true),
                Step::Press(RIGHT, Act::Left),
                Step::Block(RIGHT, false),
                Step::Toward(RIGHT, false),
            ]
        );
        for wrong in ["jump", "wait=soon", "punch1=on", "block1", "hold=nothing"] {
            assert!(parse(wrong).is_err(), "`{wrong}` read as a step");
        }
    }

    /// A gesture to replay (`--replay`, as the bout trial records one with
    /// `RP_GESTURE=1`) gives the engine each step's moves on that step: the
    /// moves before a `wait=N` all on one step, and N steps on to the next.
    #[test]
    fn a_replayed_gesture_gives_each_step_its_moves() {
        use realistic_physics::Move;
        let steps =
            parse_replay("kick2:wait=2:jab:step2=out:wait=3:shove=60:block2=on:wait=1").unwrap();
        assert_eq!(
            steps,
            vec![
                vec![(RIGHT, Move::Kick)],
                vec![],
                vec![(LEFT, Move::Jab), (RIGHT, Move::StepOut)],
                vec![],
                vec![],
                vec![(LEFT, Move::Shoved(60)), (RIGHT, Move::Block(true))],
            ]
        );
        assert!(parse_replay("step2=up").is_err());
    }

    /// An engine gesture plays both fighters: its tool and place are passed
    /// over, its words become the fighters' moves, the second fighter's
    /// with a 2, and a shove, which the game has no key for, is refused.
    #[test]
    fn an_engine_gesture_plays_both_fighters() {
        let steps = parse_gesture(
            "hammer:-1.6,0.92:wait=17:cross:wait=8:step=out:kick2:block2=on:step2=in",
        )
        .unwrap();
        assert_eq!(
            steps,
            vec![
                Step::SecondPlayer,
                Step::Wait(17),
                Step::Press(LEFT, Act::Punch),
                Step::Wait(8),
                Step::Toward(LEFT, false),
                Step::Press(RIGHT, Act::Kick),
                Step::Block(RIGHT, true),
                Step::Toward(RIGHT, true),
            ]
        );
        for wrong in [
            "hammer:-1.6,0.95:shove=60",
            "hammer:-1.6,0.95:jbb",
            "step=up",
        ] {
            assert!(parse_gesture(wrong).is_err(), "`{wrong}` read as a gesture");
        }
    }
}
