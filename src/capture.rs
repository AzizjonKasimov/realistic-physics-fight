//! Screenshot mode, so the game can be filmed without anyone at the keys:
//! `realistic_physics_fight --capture OUT.png [options]` plays a script of
//! the players' moves one simulation step a frame in a window off the screen
//! (`rp::window`), saves the picture as a PNG, and exits. Native only.
//!
//! ```text
//! --size WXH        window size (default 1280x720)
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
//! --seed S          what the computer opponent's decisions follow from
//!                   (default 1)
//! --level L         the opponent's level: easy, normal (the default),
//!                   hard, or dummy, which only stands there
//! --rounds N        how many rounds the bout has (default 3)
//! --round-seconds S how long a round lasts (default 60), and the rest
//! --break-seconds S between two (default 10): shorter for films of a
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
//!                   count, the end), or all; for films with captions of
//!                   their own, such as the YouTube Shorts
//! --floor Y         stand the fighters on the line Y pixels down the
//!                   window, in place of just above their buttons
//! --sound FILE      also write the game's sound for the play to FILE, a
//!                   WAV: what the game plays for each step, heard as the
//!                   game hears it and mixed as the game mixes it, one
//!                   step's time a step
//! ```
//!
//! Script steps: `wait=N` lets N steps pass. A fighter's move is its name
//! with the fighter's number, 1 the left and 2 the right: `jab1`, `cross1`,
//! `in1`, and `out1` press a jab, a cross, a step in, and a step back;
//! `block1=on`, `duck1=on`, and `lean1=on` hold a block, a duck, and a lean
//! back, and `=off` lets go. `player2` has a second player take the right
//! fighter, who then moves only as the script says. `keep` has the players
//! keep fighting once the fight is over, as the button on its card does;
//! `pause` pauses the fight, and once more has it go on.
//! `hold=NAME` and `release` draw one of the left fighter's buttons held
//! down (`jab1`, `block1`, ...), or one on the card that ends a fight
//! (`again`, `keep`), as a finger on it would, for pictures of the buttons in
//! use. For example
//! `in1:wait=30:jab1:wait=30:block1=on:hold=block1:wait=60:block1=off:release`.
//!
//! A gesture is the engine's way of writing both side-view fighters' moves,
//! as its capture mode films them (`--side --gesture`) and its random
//! fights print them (`print_random_fights` with `RP_SEED` and
//! `RP_GESTURE=1`): a tool and its place first, which the game passes over,
//! then `wait=N`, `jab`, `cross`, `step=in`, `step=out`, `back=on`,
//! `duck=on`, and `block=on` (and `=off`), the second fighter's with a 2
//! after the word (`cross2`, `step2=in`). Both fighters move only as it
//! says, so an engine fight plays in the game step for step as it played
//! there, unless a fighter punches while blocking or steps past the ring's
//! edge, which the game's rules change: random fight 90 knocks the left
//! fighter out on step 159. With `--replay` the moves reach the engine as
//! written, on the steps written: a bout the trial recorded, its own
//! opponent's decisions included, plays again step for step, on the engine
//! the game is built on, and the same moves on another engine show what
//! that engine does with them. Every saved frame names each bone showing
//! through unbroken skin there and where on the screen it shows.
//!
//! Besides each punch that lands, each count, and the ending, the capture
//! prints every move either fighter sets off or lets go of, the computer
//! opponent's too, on its step (`step 212: the right fighter leans back`),
//! to find the moments worth filming: it leans back as the other steps in,
//! counters as the other's arm comes back, blocks the second punch.

use std::env;
use std::path::{Path, PathBuf};
use std::process;

use macroquad::prelude::*;

use crate::bout::{Outcome, Rules};
use crate::controls::{Act, Button, Hold};
use crate::game::{Game, LEFT, RIGHT};
use crate::hud::{self, Layout, Prompts};
use crate::opponent::Level;
use crate::pads::PadKind;
use crate::page::button_name;

/// A capture asked for on the command line.
pub struct Request {
    path: PathBuf,
    script: Vec<Step>,
    frames: Option<usize>,
    every: Option<usize>,
    /// The first step `every` saves the screen on (`--from`).
    from: usize,
    seed: u64,
    level: Level,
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
}

/// One step of a capture's script.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Wait(usize),
    Press(usize, Act),
    Hold(usize, Hold, bool),
    SecondPlayer,
    KeepFighting,
    Pause,
    Show(Button),
    Release,
}

/// The window size `--size` asks for, if any.
pub fn window_size() -> Option<(i32, i32)> {
    let args: Vec<String> = env::args().collect();
    if !args.iter().any(|arg| arg == "--capture") {
        return None;
    }
    let size = value(&args, "--size")?;
    let (w, h) = size.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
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
        seed: number("--seed").unwrap_or(1) as u64,
        level,
        rules,
        touch: args.iter().any(|arg| arg == "--touch"),
        sandbox: args.iter().any(|arg| arg == "--sandbox"),
        pad,
        replay,
        settings: settings(&args),
        parts,
        floor,
        sound: value(&args, "--sound").map(PathBuf::from),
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
                .chain(
                    Hold::ALL
                        .into_iter()
                        .map(move |hold| Button::Hold(fighter, hold)),
                )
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
                (_, None, Some(Button::Act(fighter, act))) => Ok(Step::Press(fighter, act)),
                (_, Some("on"), Some(Button::Hold(fighter, hold))) => {
                    Ok(Step::Hold(fighter, hold, true))
                }
                (_, Some("off"), Some(Button::Hold(fighter, hold))) => {
                    Ok(Step::Hold(fighter, hold, false))
                }
                _ => Err(format!("unknown script step `{part}`")),
            }
        })
        .collect()
}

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
        let tool = index == 0
            && !part.contains('=')
            && !matches!(part, "jab" | "jab2" | "cross" | "cross2");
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
        let held = |setting: Option<&str>| match setting {
            Some("on") => Ok(true),
            Some("off") => Ok(false),
            _ => Err(format!("`{part}` wants =on or =off")),
        };
        steps.push(match (base, setting) {
            ("wait", Some(frames)) => Step::Wait(
                frames
                    .parse()
                    .map_err(|_| format!("`{part}` wants a number of steps"))?,
            ),
            ("jab", None) => Step::Press(fighter, Act::Jab),
            ("cross", None) => Step::Press(fighter, Act::Cross),
            ("step", Some("in")) => Step::Press(fighter, Act::StepIn),
            ("step", Some("out")) => Step::Press(fighter, Act::StepOut),
            ("back", _) => Step::Hold(fighter, Hold::Lean, held(setting)?),
            ("duck", _) => Step::Hold(fighter, Hold::Duck, held(setting)?),
            ("block", _) => Step::Hold(fighter, Hold::Block, held(setting)?),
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
        let tool = index == 0
            && !part.contains('=')
            && !matches!(part, "jab" | "jab2" | "cross" | "cross2");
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
        let held = |setting: Option<&str>| match setting {
            Some("on") => Ok(true),
            Some("off") => Ok(false),
            _ => Err(format!("`{part}` wants =on or =off")),
        };
        let made = match (base, setting) {
            ("wait", Some(frames)) => {
                let frames: usize = frames
                    .parse()
                    .map_err(|_| format!("`{part}` wants a number of steps"))?;
                steps.extend((0..frames).map(|_| Vec::new()));
                continue;
            }
            ("jab", None) => Move::Jab,
            ("cross", None) => Move::Cross,
            ("step", Some("in")) => Move::StepIn,
            ("step", Some("out")) => Move::StepOut,
            ("back", _) => Move::LeanBack(held(setting)?),
            ("duck", _) => Move::Duck(held(setting)?),
            ("block", _) => Move::Block(held(setting)?),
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
    let mut game = Game::with(request.seed, request.level, request.rules, materials);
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
    let mut holds = [[false; 3]; 2];
    let mut second_player = false;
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
    for frame in 0..frames {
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
                Step::Hold(fighter, hold, on) => holds[fighter][hold.index()] = on,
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
        // While no second player has taken the right fighter, each step
        // gives it what the computer opponent holds instead (`Game::step`).
        for fighter in [LEFT, RIGHT] {
            for hold in Hold::ALL {
                game.hold(fighter, hold, holds[fighter][hold.index()]);
            }
        }
        let ended = game.outcome().is_some();
        let counting = game.bout.count().is_some();
        let doing_before = [LEFT, RIGHT].map(|fighter| game.world.fighter_doing(fighter));
        match &request.replay {
            Some(replay) => game.step_moves(replay.get(frame).map_or(&[][..], Vec::as_slice)),
            None if game.running => {
                game.step();
            }
            None => {}
        }
        if let Some((foley, mix)) = sound.as_mut() {
            mix.step(&foley.hear(&game.world));
        }
        let side = |fighter: usize| if fighter == LEFT { "left" } else { "right" };
        // Each move either fighter sets off or lets go of, the computer
        // opponent's too, as the screen shows them, to find the moments a
        // film shows (it leans back as the other steps in, counters, blocks).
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
        // Each knockdown's count, as it begins and ends.
        match (counting, game.bout.count()) {
            (false, Some(count)) => println!(
                "step {}: the {} fighter was knocked down, knockdown {}; the count begins, the fighters {:.2} body heights apart",
                frame + 1,
                side(count.down),
                game.bout.knockdowns()[count.down],
                game.apart()
            ),
            (true, None) if game.outcome().is_none() => println!(
                "step {}: the count is over, the fight goes on, the fighters {:.2} body heights apart",
                frame + 1,
                game.apart()
            ),
            _ => {}
        }
        if let (false, Some((outcome, _))) = (ended, game.outcome()) {
            // How the fight ended, for scripts that play one to its end.
            let [left, right] = game.bout.clean();
            let how = match outcome {
                Outcome::KnockedOut { down, round } => format!(
                    "the {} fighter was counted out in round {round}",
                    side(down)
                ),
                Outcome::Stopped { down, round } => format!(
                    "the {} fighter went down a third time in round {round}, and the referee stopped it",
                    side(down)
                ),
                Outcome::Decision {
                    winner: Some(winner),
                } => {
                    format!(
                        "the {} fighter won on points, {left} to {right}",
                        side(winner)
                    )
                }
                Outcome::Decision { winner: None } => format!("a draw on points, {left} each"),
            };
            println!("step {}: {how}", frame + 1);
        }
        if let Some(every) = request.every.filter(|&every| every > 0) {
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
/// `--floor` where it is given, without the buttons for the moves no AI
/// has learned where the AI moves the fighters (`--set fighters_by_ai=true`).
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
    }
    let by_ai = request.settings.iter().any(|(at, name, value)| {
        at.is_none() && name == "fighters_by_ai" && value.trim() == "true"
    });
    if by_ai {
        layout = layout.without_holds();
    }
    layout
}

/// Draws the game as it is and saves the screen; `step` names a frame saved
/// on the way.
async fn save(game: &Game, request: &Request, held: &[Button], step: Option<usize>) {
    let layout = layout(request);
    hud::draw_parts(game, &layout, held, request.parts);
    next_frame().await;
    hud::draw_parts(game, &layout, held, request.parts);
    let path = step_path(&request.path, step);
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

/// What a fighter set off or let go of between two of its read-outs
/// (`World::fighter_doing`), in words: a punch thrown (a younger punch than
/// before is a new one), a step taken, and a lean back, a duck, or a block
/// held or let go, and going down or standing again.
fn moves_between(before: &realistic_physics::Doing, now: &realistic_physics::Doing) -> Vec<String> {
    let mut moves = Vec::new();
    if let Some(punch) = now.punch {
        if before.punch.map_or(true, |was| punch.age < was.age) {
            let target = if punch.to_body { " to the body" } else { "" };
            moves.push(format!("throws a {:?}{target}", punch.kind));
        }
    }
    if let Some(step) = now.step {
        if before.step.map_or(true, |was| step.progress < was.progress) {
            let way = if step.forward { "in" } else { "out" };
            let catching = if step.catching {
                ", catching itself"
            } else {
                ""
            };
            moves.push(format!("steps {way}{catching}"));
        }
    }
    for (held, was, starts, stops) in [
        (
            now.leaning,
            before.leaning,
            "leans back",
            "comes up from leaning back",
        ),
        (
            now.ducking,
            before.ducking,
            "ducks",
            "comes up from the duck",
        ),
        (
            now.blocking,
            before.blocking,
            "blocks",
            "lets go of the block",
        ),
        (now.fallen, before.fallen, "goes down", "stands again"),
    ] {
        if held != was {
            moves.push((if held { starts } else { stops }).to_string());
        }
    }
    moves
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
    for size in [13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 34.0] {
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
        let steps = parse(
            "in1:wait=30:jab1:block1=on:hold=block1:wait=40:block1=off:release:player2:cross2:duck2=on:out2",
        )
        .unwrap();
        assert_eq!(
            steps,
            vec![
                Step::Press(LEFT, Act::StepIn),
                Step::Wait(30),
                Step::Press(LEFT, Act::Jab),
                Step::Hold(LEFT, Hold::Block, true),
                Step::Show(Button::Hold(LEFT, Hold::Block)),
                Step::Wait(40),
                Step::Hold(LEFT, Hold::Block, false),
                Step::Release,
                Step::SecondPlayer,
                Step::Press(RIGHT, Act::Cross),
                Step::Hold(RIGHT, Hold::Duck, true),
                Step::Press(RIGHT, Act::StepOut),
            ]
        );
        for wrong in ["jump", "wait=soon", "jab1=on", "block1", "hold=nothing"] {
            assert!(parse(wrong).is_err(), "`{wrong}` read as a step");
        }
    }

    /// A gesture to replay (`--replay`, as the bout trial records one with
    /// `RP_GESTURE=1`) gives the engine each step's moves on that step: the
    /// moves before a `wait=N` all on one step, and N steps on to the next.
    #[test]
    fn a_replayed_gesture_gives_each_step_its_moves() {
        use realistic_physics::Move;
        let steps = parse_replay("block2=on:wait=2:jab:step2=out:wait=3:shove=60:wait=1").unwrap();
        assert_eq!(
            steps,
            vec![
                vec![(RIGHT, Move::Block(true))],
                vec![],
                vec![(LEFT, Move::Jab), (RIGHT, Move::StepOut)],
                vec![],
                vec![],
                vec![(LEFT, Move::Shoved(60))],
            ]
        );
        assert!(parse_replay("block2=up").is_err());
    }

    /// An engine gesture plays both fighters: its tool and place are passed
    /// over, its words become the fighters' moves, the second fighter's
    /// with a 2, and a shove, which the game has no key for, is refused.
    #[test]
    fn an_engine_gesture_plays_both_fighters() {
        let steps =
            parse_gesture("hammer:-1.6,0.92:wait=17:block=on:wait=8:step=out:jab2:back2=off")
                .unwrap();
        assert_eq!(
            steps,
            vec![
                Step::SecondPlayer,
                Step::Wait(17),
                Step::Hold(LEFT, Hold::Block, true),
                Step::Wait(8),
                Step::Press(LEFT, Act::StepOut),
                Step::Press(RIGHT, Act::Jab),
                Step::Hold(RIGHT, Hold::Lean, false),
            ]
        );
        for wrong in [
            "hammer:-1.6,0.95:shove=60",
            "hammer:-1.6,0.95:jbb",
            "duck=up",
        ] {
            assert!(parse_gesture(wrong).is_err(), "`{wrong}` read as a gesture");
        }
    }
}
