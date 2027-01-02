//! Read-outs of what whole bouts are like for their player, for judging the
//! camera, the big hits, and the opponents by numbers over many bouts rather
//! than by one that happened to be watched: `cargo test --release
//! print_framing -- --ignored --nocapture` (how large the fighters are drawn
//! on a PC and on phones, and how much of them is hidden), `print_hits` (how
//! hard punches land and how often a really hard one comes),
//! `print_sameness` (how much one fight differs from the next),
//! `print_steps` (how far and how fast a step held carries a fighter), and
//! `print_over_one_down` (what a player does to a man he has knocked down by holding
//! RIGHT or LEFT, or by hammering PUNCH or KICK), both with `RP_AIS` for a training run's
//! AIs, and `print_rests` (where both fighters are as a rest between rounds ends). `RP_BOUTS=N` plays N seeds of each (default 4), of `RP_SECONDS=S` (default
//! 60).

use realistic_physics as rp;
use rp::scenarios::SCENARIO_WIDTH;

use crate::bout::{Rules, Stage};
use crate::controls::Act;
use crate::game::{Game, LEFT, RIGHT};
use crate::hud::Layout;
use crate::impact::{Kind, HARD};
use crate::opponent::{Level, REACH};
use crate::style::{self, Style};
use crate::trial::{watch_bout, watch_live, Player};

/// The scripted players who fight as people do: a busy careful one, one who
/// presses forward and hammers the buttons, and one at a boxer's pace.
const PEOPLE: [Player; 3] = [Player::Boxer, Player::Presser, Player::Paced];

fn number(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(default)
}

/// One round `seconds` long: a read-out is of the fight, not of its rests.
fn one_round(seconds: f64) -> Rules {
    Rules {
        rounds: 1,
        round_seconds: seconds,
        ..Rules::default()
    }
}

/// Plays each of `bouts` on a thread of its own, `read` shown each game's
/// steps with what it keeps of them, and returns what each kept.
fn play_each<Kept: Default + Send>(
    bouts: &[(Style, Level, Player, u64)],
    read: impl Fn(&Game, &mut Kept) + Sync,
) -> Vec<Kept> {
    let seconds = number("RP_SECONDS", 60.0);
    std::thread::scope(|scope| {
        let handles: Vec<_> = bouts
            .iter()
            .map(|&(who, level, player, seed)| {
                let read = &read;
                scope.spawn(move || {
                    let mut kept = Kept::default();
                    let materials = rp::Materials::default();
                    let game = Game::against(who, seed, level, one_round(seconds), materials);
                    watch_bout(game, player, seed, seconds, |game| read(game, &mut kept));
                    kept
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a bout played through"))
            .collect()
    })
}

/// Each of `RP_BOUTS` seeds (default `seeds`) of the bouts of `players` against
/// each of `levels`, each opponent in his turn.
fn bouts(levels: &[Level], players: &[Player], seeds: u64) -> Vec<(Style, Level, Player, u64)> {
    let seeds = number("RP_BOUTS", seeds as f64) as u64;
    let mut bouts = Vec::new();
    for &level in levels {
        for &player in players {
            for seed in 1..=seeds {
                let who = style::ALL[bouts.len() % style::ALL.len()];
                bouts.push((who, level, player, seed));
            }
        }
    }
    bouts
}

/// The value `share` of the way through `list`, from the least.
fn at(list: &mut [f64], share: f64) -> f64 {
    list.sort_by(f64::total_cmp);
    list[((list.len() - 1) as f64 * share).round() as usize]
}

fn mean(list: &[f64]) -> f64 {
    list.iter().sum::<f64>() / list.len().max(1) as f64
}

/// How far RIGHT and then LEFT, held, carry the left fighter, second by second, while
/// the other stands before him.
#[test]
#[ignore = "prints how a held step carries a fighter; run with --ignored --nocapture"]
fn print_steps() {
    if let Ok(folder) = std::env::var("RP_AIS") {
        rp::use_ais_from(std::path::Path::new(&folder)).expect("RP_AIS names a run's ais folder");
    }
    for seed in 1..=number("RP_BOUTS", 4.0) as u64 {
        let mut game = Game::with(
            seed,
            Level::Normal,
            one_round(60.0),
            rp::Materials::default(),
        );
        let mut told = Vec::new();
        for step in 0..70 + 10 * seed as usize + 900 {
            game.second_player_joins();
            let held = step.saturating_sub(70 + 10 * seed as usize);
            game.walk(LEFT, held > 300, (1..=300).contains(&held));
            game.step();
            if held % 60 == 0 && held > 0 || held == 1 {
                told.push(format!("{:+.2}", game.stands(LEFT)));
            }
        }
        println!(
            "RIGHT held for five seconds, then LEFT for ten, each second: {}",
            told.join(" ")
        );
    }
}

/// How far a fighter goes by himself who blocks, with a step held too and without, each
/// half second for three seconds.
#[test]
#[ignore = "prints how far one who blocks goes; run with --ignored --nocapture"]
fn print_steps_behind_a_block() {
    for (told, left, right) in [
        ("BLOCK alone", false, false),
        ("BLOCK and LEFT", true, false),
        ("BLOCK and RIGHT", false, true),
    ] {
        for seed in 1..=number("RP_BOUTS", 4.0) as u64 {
            let materials = rp::Materials::default();
            let mut game = Game::with(seed, Level::Normal, one_round(60.0), materials);
            let begins = 70 + 13 * seed as usize;
            let (mut from, mut went) = (0.0, Vec::new());
            for step in 0..begins + 181 {
                game.second_player_joins();
                let held = step >= begins;
                game.block(LEFT, held);
                game.walk(LEFT, held && left, held && right);
                game.step();
                if step == begins {
                    from = game.stands(LEFT);
                } else if held && (step - begins) % 30 == 0 {
                    went.push(format!("{:+.2}", game.stands(LEFT) - from));
                }
            }
            println!("{told}, each half second: {}", went.join(" "));
        }
    }
}

/// What a block saves from a kick in the game: a player walks in with one to three steps, stands
/// for a while and kicks, at the dummy, who takes it as it comes, and the same at a second player who
/// holds the block. For each how far apart they stood, what it drove into his body and his arms, in
/// joules, what of that he felt, and whether he went down in the two seconds after.
#[test]
#[ignore = "prints what a block saves from a kick; run with --ignored --nocapture"]
fn print_kicks_at_a_block() {
    let mut plays = Vec::new();
    for steps in 1..=3usize {
        for wait in 0..number("RP_TRIES", 6.0) as usize {
            plays.push((steps, wait));
        }
    }
    let kick = |(steps, wait): (usize, usize), blocks: bool| {
        let materials = rp::Materials::default();
        let mut game = Game::with(1, Level::Dummy, one_round(60.0), materials);
        let begins = 70 + 50 * steps + 40 + 7 * wait;
        let (mut apart, mut down) = (0.0, false);
        let (mut did, mut now): (Option<rp::Kicking>, _) = (None, None);
        for step in 0..begins + 140 {
            if blocks {
                game.second_player_joins();
                game.block(RIGHT, step + 40 >= begins);
            }
            if step >= 70 && step < 70 + 50 * steps && (step - 70) % 50 == 0 {
                game.press(LEFT, Act::Right);
            }
            if step == begins {
                apart = game.apart();
                game.press(LEFT, Act::Kick);
            }
            game.step();
            now = (game.world.fighter_doing(LEFT).and_then(|his| his.kick)).or(now);
            did = now.or(did);
            down |= step > begins && game.world.fighter_fallen(RIGHT);
        }
        let did = did.expect("a kick");
        (apart, did.hit, did.into_arms, did.felt, down)
    };
    let told = std::thread::scope(|scope| {
        let plays: Vec<_> = (plays.iter())
            .flat_map(|&play| [(play, false), (play, true)])
            .map(|(play, blocks)| scope.spawn(move || (play, blocks, kick(play, blocks))))
            .collect();
        (plays.into_iter())
            .map(|play| play.join().expect("a kick was played"))
            .collect::<Vec<_>>()
    });
    for ((steps, wait), blocks, (apart, hit, arms, felt, down)) in told {
        println!(
            "{steps} steps in, wait {wait}, {}: from {apart:.2}, {hit:3.0} J into his body, {arms:3.0} into his arms, {felt:3.0} felt{}",
            if blocks { "BLOCK  " } else { "nothing" },
            if down { ", down" } else { "" }
        );
    }
}

/// How long the two stand in one another, both on their feet with their hips less than a
/// quarter of a body height apart, in bouts of every scripted player; and how long a
/// fighter who is down takes to stand from when his muscles are his own again, by
/// whether the other was before him or behind his back.
#[test]
#[ignore = "prints how long two fighters stand in one another; run with --ignored --nocapture"]
fn print_in_one_another() {
    if let Ok(folder) = std::env::var("RP_AIS") {
        rp::use_ais_from(std::path::Path::new(&folder)).expect("RP_AIS names a run's ais folder");
    }
    let players = [
        Player::Idle,
        Player::Boxer,
        Player::Spammer,
        Player::Presser,
        Player::Kicker,
        Player::Kickboxer,
    ];
    let bouts: Vec<_> = players
        .into_iter()
        .flat_map(|player| {
            (1..=number("RP_BOUTS", 4.0) as u64)
                .map(move |seed| (style::PLAIN, Level::Normal, player, seed))
        })
        .collect();
    #[derive(Default)]
    struct Kept {
        steps: u32,
        inside: u32,
        now: u32,
        longest: u32,
        times: u32,
        /// How long each fighter has been getting up, how long of it with the other behind
        /// him, and what came of it each time, in steps.
        rising: [(u32, u32); 2],
        rises: Vec<(u32, bool)>,
    }
    let kept = play_each(&bouts, |game, kept: &mut Kept| {
        let up = ![LEFT, RIGHT]
            .map(|fighter| game.world.fighter_fallen(fighter))
            .contains(&true);
        let inside = up && game.apart().abs() < 0.25;
        kept.steps += 1;
        kept.inside += u32::from(inside);
        kept.now = if inside { kept.now + 1 } else { 0 };
        kept.times += u32::from(kept.now == 30);
        kept.longest = kept.longest.max(kept.now);
        for fighter in [LEFT, RIGHT] {
            let world = &game.world;
            if world.fighter_fallen(fighter) && !world.knocked_out(fighter) {
                let behind = world.other_ahead(fighter).is_some_and(|ahead| ahead < 0.0);
                kept.rising[fighter].0 += 1;
                kept.rising[fighter].1 += u32::from(behind);
            } else if !world.fighter_fallen(fighter) && kept.rising[fighter].0 > 0 {
                let (took, behind) = std::mem::take(&mut kept.rising[fighter]);
                kept.rises.push((took, 2 * behind > took));
            }
        }
    });
    let mut rises: [Vec<u32>; 2] = Default::default();
    for &(took, behind) in kept.iter().flat_map(|kept| &kept.rises) {
        rises[usize::from(behind)].push(took);
    }
    for (where_, times) in ["before him", "behind him"].iter().zip(&mut rises) {
        times.sort_unstable();
        let at = |share: f64| {
            let last = times.len().saturating_sub(1) as f64;
            times.get((share * last) as usize).copied().unwrap_or(0) as f64 / 60.0
        };
        println!(
            "the other {where_}: {} times up, after {:.1} s at the middle, {:.1} s one time in ten, {:.1} s the longest",
            times.len(),
            at(0.5),
            at(0.9),
            at(1.0)
        );
    }
    for (slot, player) in players.iter().enumerate() {
        let of = bouts.len() / players.len();
        let his = &kept[slot * of..(slot + 1) * of];
        println!(
            "{player:?}: {:.1}% of the time in one another, {} times for half a second or more, {:.1} s the longest",
            100.0 * his.iter().map(|kept| kept.inside).sum::<u32>() as f64
                / his.iter().map(|kept| kept.steps).sum::<u32>().max(1) as f64,
            his.iter().map(|kept| kept.times).sum::<u32>(),
            his.iter().map(|kept| kept.longest).max().unwrap_or(0) as f64 / 60.0
        );
    }
}

/// How each rest between two rounds ends, in bouts of three rounds of `RP_SECONDS` (20) against
/// the normal opponent: how soon both were home, and how many were still down or on their way as
/// the next round began.
#[test]
#[ignore = "prints how the rests between rounds end; run with --ignored --nocapture"]
fn print_rests() {
    let rules = Rules {
        round_seconds: number("RP_SECONDS", 20.0),
        ..Rules::default()
    };
    let players = [
        Player::Boxer,
        Player::Presser,
        Player::Kicker,
        Player::Guarded,
    ];
    let bouts = bouts(&[Level::Normal], &players, 6);
    let told: Vec<Vec<(f64, [f64; 2], [bool; 2], [bool; 2])>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (bouts.iter())
            .map(|&(who, level, player, seed)| {
                scope.spawn(move || {
                    let materials = rp::Materials::default();
                    let game = Game::against(who, seed, level, rules, materials);
                    let corners = [LEFT, RIGHT].map(|fighter| game.stands(fighter));
                    // (Of the rest under way: seconds into it since both have been home, who was down at
                    // the bell, and who is now.)
                    let mut rest: Option<(f64, Option<f64>, [bool; 2])> = None;
                    let mut told = Vec::new();
                    watch_bout(game, player, seed, 200.0, |game| {
                        let down = [LEFT, RIGHT].map(|fighter| game.world.fighter_fallen(fighter));
                        let crossed = game.stands(LEFT) > game.stands(RIGHT);
                        let off = [LEFT, RIGHT].map(|fighter| {
                            let home = corners[if crossed { 1 - fighter } else { fighter }];
                            (game.stands(fighter) - home).abs()
                        });
                        if matches!(game.bout.stage(), Stage::Break(_)) {
                            let (since, home, at_bell) = rest.unwrap_or((0.0, None, down));
                            let both = off.iter().all(|&off| off < 0.25) && down == [false; 2];
                            let home = if both { home.or(Some(since)) } else { None };
                            rest = Some((since + 1.0 / 60.0, home, at_bell));
                        } else if let Some((_, home, at_bell)) = rest.take() {
                            told.push((home.unwrap_or(f64::INFINITY), off, at_bell, down));
                        }
                    });
                    told
                })
            })
            .collect();
        (handles.into_iter())
            .map(|handle| handle.join().expect("a bout played through"))
            .collect()
    });
    let rests: Vec<_> = told.into_iter().flatten().collect();
    let (mut home, late): (Vec<f64>, Vec<f64>) =
        (rests.iter().map(|rest| rest.0)).partition(|home| home.is_finite());
    println!(
        "{} rests of {:.0} s: both home in {}, after {:.1} s at the middle and {:.1} s at the latest; not in {}",
        rests.len(),
        rules.break_seconds,
        home.len(),
        at(&mut home, 0.5),
        at(&mut home, 1.0),
        late.len()
    );
    let lay = (rests.iter().flat_map(|rest| rest.2))
        .filter(|&down| down)
        .count();
    println!("{lay} lay on the floor at the bell");
    for (_, off, at_bell, down) in rests.iter().filter(|rest| rest.0.is_infinite()) {
        println!(
            "  as the next began {off:.2?} from home, down {down:?}; down at the bell {at_bell:?}"
        );
    }
}

/// What the other fighter does while the left one's player presses (`print_obeys`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum He {
    Far,
    Stands,
    Punches,
    Kicks,
    Blocks,
}

/// What of it the left fighter did (`print_obeys`).
#[derive(Clone, Default)]
struct Obeyed {
    /// How far he went the way that was held after each quarter of a second, in metres, until he fell.
    went: Vec<f64>,
    /// And how far the other went the same way by the end.
    pushed: f64,
    /// Seconds from the blow's key until its arm was straight or its foot was up, if it came out.
    blow: Option<f64>,
    fell: bool,
}

/// Whether the left fighter does what his player presses, and how soon: each key, and each walk held
/// with a blow pressed half a second into it, while the other stands far off, stands before him,
/// hammers his blows, or blocks. For a walk, how far it goes in each quarter of a second (metres a second); for
/// a blow, how often it comes out within 0.7 s of its key (an arm straight, a foot at the height of
/// a knee), and how soon.
#[test]
#[ignore = "prints whether he does what is pressed; run with --ignored --nocapture"]
fn print_obeys() {
    if let Ok(folder) = std::env::var("RP_AIS") {
        rp::use_ais_from(std::path::Path::new(&folder)).expect("RP_AIS names a run's ais folder");
    }
    let tries = number("RP_BOUTS", 8.0) as u64;
    let only = std::env::var("RP_KEYS").unwrap_or_default();
    let all = [
        ("RIGHT held", 1.0, None),
        ("LEFT held", -1.0, None),
        ("PUNCH", 0.0, Some(Act::Punch)),
        ("KICK", 0.0, Some(Act::Kick)),
        ("RIGHT held and PUNCH", 1.0, Some(Act::Punch)),
        ("RIGHT held and KICK", 1.0, Some(Act::Kick)),
        ("LEFT held and PUNCH", -1.0, Some(Act::Punch)),
        ("LEFT held and KICK", -1.0, Some(Act::Kick)),
    ];
    for (name, way, blow) in all {
        if !only.is_empty() && !only.split(',').any(|one| one.trim() == name) {
            continue;
        }
        println!("{name}:");
        let does = [He::Far, He::Stands, He::Punches, He::Kicks, He::Blocks];
        let row: Vec<Obeyed> = std::thread::scope(|scope| {
            let handles: Vec<_> = (does.iter())
                .flat_map(|&he| (0..tries).map(move |seed| (he, seed)))
                .map(|(he, seed)| scope.spawn(move || obeys(seed, he, way, blow)))
                .collect();
            (handles.into_iter())
                .map(|handle| handle.join().expect("a try went wrong"))
                .collect()
        });
        for (he, played) in does.iter().zip(row.chunks(tries as usize)) {
            let mut told = Vec::new();
            if way != 0.0 {
                let went: Vec<String> = (0..6)
                    .map(|at| {
                        let mut here: Vec<f64> = (played.iter())
                            .filter_map(|one| one.went.get(at))
                            .copied()
                            .collect();
                        if here.is_empty() {
                            "-".to_string()
                        } else {
                            format!("{:.2}", self::at(&mut here, 0.5))
                        }
                    })
                    .collect();
                let mut pushed: Vec<f64> = played.iter().map(|one| one.pushed).collect();
                told.push(format!(
                    "went {} m by each quarter of a second, the other {:.2}",
                    went.join(" "),
                    self::at(&mut pushed, 0.5)
                ));
            }
            if blow.is_some() {
                let mut came: Vec<f64> = played.iter().filter_map(|one| one.blow).collect();
                let of = came.len();
                let soon = if came.is_empty() {
                    f64::NAN
                } else {
                    self::at(&mut came, 0.5)
                };
                told.push(format!("{of} of {tries} blows came out, after {soon:.2} s"));
            }
            let fell = played.iter().filter(|one| one.fell).count();
            println!("  he {he:?}: {}; fell {fell} times", told.join("; "));
        }
    }
}

/// One try of `print_obeys`.
fn obeys(seed: u64, he: He, way: f64, blow: Option<Act>) -> Obeyed {
    let easy = rp::Materials {
        // (Nobody goes out: what is asked is whether he does as he is told.)
        knockout_turn: 1.0e6,
        ..rp::Materials::default()
    };
    let mut game = Game::with(1 + seed, Level::Normal, one_round(60.0), easy);
    let wanted = if he == He::Far { 1.05 } else { 0.60 };
    for step in 0..70 + 2 * 60 + 5 * seed as usize {
        game.second_player_joins();
        let off = game.apart() - wanted;
        let walks = step > 70 && off.abs() > 0.06;
        // (Each from his own side, so that there is floor behind both.)
        game.walk(
            RIGHT,
            walks && off > 0.0 && game.stands(RIGHT) > 0.3,
            walks && off < 0.0,
        );
        game.walk(LEFT, false, walks && off > 0.0 && game.stands(LEFT) < -0.3);
        game.step();
    }
    // (Both stand still again.)
    for _ in 0..50 {
        game.second_player_joins();
        game.walk(LEFT, false, false);
        game.walk(RIGHT, false, false);
        game.step();
    }
    let height = rp::world_frame().height;
    let metres = 1.75 / height;
    // (Hips and feet, whose bones are more than one each.)
    let stands = |game: &Game, body: u8| {
        let of = |part: rp::BonePart| {
            let bones: Vec<f64> = (game.world.bones().iter())
                .filter(|bone| bone.body == body && bone.part == part && !bone.splinter)
                .map(|bone| 0.5 * (bone.a.x + bone.b.x))
                .collect();
            mean(&bones)
        };
        (of(rp::BonePart::Pelvis) + 2.0 * of(rp::BonePart::Foot)) / 3.0 * metres
    };
    let came_out = |game: &Game, blow: Act| {
        let bones: Vec<_> = (game.world.bones().iter())
            .filter(|bone| bone.body == 0 && !bone.splinter)
            .collect();
        let long = |bone: &rp::BoneSegment| (bone.b.x - bone.a.x).hypot(bone.b.y - bone.a.y);
        if blow == Act::Kick {
            let floor = game.world.floor_y();
            return (bones.iter().filter(|bone| bone.part == rp::BonePart::Foot))
                .any(|foot| floor - foot.a.y.max(foot.b.y) > 0.20 * height);
        }
        let of = |part| bones.iter().filter(move |bone| bone.part == part);
        of(rp::BonePart::Hand).any(|hand| {
            let arm = |part| of(part).find(|bone| bone.limb == hand.limb);
            let (Some(upper), Some(fore)) =
                (arm(rp::BonePart::UpperArm), arm(rp::BonePart::Forearm))
            else {
                return false;
            };
            let straight = (hand.b.x - upper.a.x).hypot(hand.b.y - upper.a.y);
            straight > 0.88 * (long(upper) + long(fore) + long(hand))
        })
    };
    let from = [0, 1].map(|body| stands(&game, body));
    let mut out = Obeyed::default();
    let key = if way == 0.0 { 0 } else { 30 };
    for step in 0..90 + key {
        game.second_player_joins();
        game.walk(LEFT, way < 0.0, way > 0.0);
        if let Some(blow) = blow.filter(|_| step == key) {
            game.press(LEFT, blow);
        }
        match he {
            He::Punches if step % 20 == 0 => game.press(RIGHT, Act::Punch),
            He::Kicks if step % 20 == 0 => game.press(RIGHT, Act::Kick),
            He::Blocks => game.block(RIGHT, true),
            _ => {}
        }
        game.step();
        out.fell |= game.world.fighter_fallen(LEFT);
        if out.fell {
            break;
        }
        if (step + 1) % 15 == 0 {
            out.went.push(way * (stands(&game, 0) - from[0]));
            out.pushed = way * (stands(&game, 1) - from[1]);
        }
        if let Some(blow) = blow.filter(|_| step >= key && step < key + 42 && out.blow.is_none()) {
            if came_out(&game, blow) {
                out.blow = Some((step + 1 - key) as f64 / 60.0);
            }
        }
    }
    out
}

/// What the left fighter's player does over the right one, knocked down by a punch, in the
/// eight seconds after: RIGHT held, LEFT held, away from him, PUNCH hammered, or KICK hammered. Each line tells
/// when he got past, whether he fell, what landed, and every half second where each of
/// them is (`v` one who is down). He lies limp for `RP_LIES` seconds (3; 2 to 5 in a fight), and `RP_ONLY=Kick`
/// tries that key alone.
#[test]
#[ignore = "prints what a player does over a man who is down; run with --ignored --nocapture"]
fn print_over_one_down() {
    if let Ok(folder) = std::env::var("RP_AIS") {
        rp::use_ais_from(std::path::Path::new(&folder)).expect("RP_AIS names a run's ais folder");
    }
    let only = std::env::var("RP_ONLY").ok();
    for pressed in [Act::Right, Act::Left, Act::Punch, Act::Body, Act::Kick] {
        if only
            .as_ref()
            .is_some_and(|only| *only != format!("{pressed:?}"))
        {
            continue;
        }
        let tries: Vec<String> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..number("RP_BOUTS", 4.0) as usize)
                .map(|wait| scope.spawn(move || over_one_down(pressed, 7 * wait)))
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("a try went wrong"))
                .collect()
        });
        println!("{pressed:?}:\n{}", tries.join("\n"));
    }
}

/// One try of `print_over_one_down`, the punch thrown `wait` steps later than it might be.
fn over_one_down(pressed: Act, wait: usize) -> String {
    // (For the 20 seconds and more that he lay here until 2027-01-03, a quick walk up to him looked better than it is.)
    let easy = rp::Materials {
        knockout_turn: 10.0,
        knockout_seconds: number("RP_LIES", 3.0),
        knockout_more_seconds: 0.0,
        ..rp::Materials::default()
    };
    let mut game = Game::with(1 + wait as u64, Level::Normal, one_round(60.0), easy);
    for step in 0..70 + 5 * 60 + wait {
        game.second_player_joins();
        let walks = step > 70 && game.apart() > REACH - 0.04;
        game.walk(
            if wait % 2 == 0 { RIGHT } else { LEFT },
            walks && wait % 2 == 0,
            walks && wait % 2 == 1,
        );
        game.step();
    }
    game.walk(LEFT, false, false);
    game.walk(RIGHT, false, false);
    let mut waited = 0;
    while !game.world.knocked_out(RIGHT) {
        game.second_player_joins();
        if waited % 40 == 0 {
            game.press(LEFT, Act::Punch);
        }
        game.step();
        waited += 1;
        if waited > 300 {
            return "  no punch knocked him out".to_string();
        }
    }
    let limit = rp::Materials::default().knockout_turn.to_string();
    game.world.set_setting("knockout_turn", &limit).unwrap();
    let (mut past, mut fell, mut told) = (None, false, Vec::new());
    let (mut landed, mut out_again, mut was_out, mut lay) = (0, 0, true, 0);
    for step in 0..(60.0 * number("RP_SECONDS", 8.0)) as usize {
        game.second_player_joins();
        match pressed {
            Act::Right => game.walk(LEFT, false, past.is_none()),
            Act::Left => game.walk(LEFT, true, false),
            act => game.press(LEFT, act),
        }
        game.step();
        fell |= game.world.fighter_fallen(LEFT);
        let out = game.world.knocked_out(RIGHT);
        out_again += usize::from(out && !was_out);
        was_out = out;
        lay += usize::from(game.world.fighter_fallen(RIGHT));
        landed += game
            .judge
            .landed()
            .iter()
            .filter(|blow| blow.by == LEFT)
            .count();
        if past.is_none() && game.faces(LEFT) < 0.0 {
            past = Some(step as f64 / 60.0);
        }
        if step % 30 == 0 {
            let place = |fighter| {
                let down = game.world.fighter_fallen(fighter);
                format!(
                    "{:+.2}{}",
                    game.stands(fighter),
                    if down { "v" } else { "" }
                )
            };
            told.push(format!("{}/{}", place(LEFT), place(RIGHT)));
        }
    }
    format!(
        "  past after {}, {}, {} landed, {} put him out again, he lay for {:.1} s; {}",
        past.map_or("-".to_string(), |past| format!("{past:.1} s")),
        if fell { "FELL" } else { "on his feet" },
        landed,
        out_again,
        lay as f64 / 60.0,
        told.join(" ")
    )
}

/// How large the fighters are drawn over whole bouts, as shares of the
/// screen's height, how far off the screen's middle the pair stands, how often
/// a head is behind one of the fighter's buttons, and how often a foot is under
/// the screen's lower edge, as it is while they trade punches (`camera.rs`).
/// The close-ups of hard hits are left out.
#[test]
#[ignore = "prints how the camera frames whole bouts; run with --ignored --nocapture"]
fn print_framing() {
    let screens = [
        ("PC browser 1920x945   ", 1920.0, 945.0, false),
        ("phone upright 412x860 ", 412.0, 860.0, true),
        ("phone sideways 900x400", 900.0, 400.0, true),
        ("common Android 800x290", 800.0, 290.0, true),
        ("iPhone SE     667x331 ", 667.0, 331.0, true),
        ("small Android 640x280 ", 640.0, 280.0, true),
        ("smallest      568x232 ", 568.0, 232.0, true),
    ];
    let played = play_each(
        &bouts(&[Level::Normal], &PEOPLE, 2),
        |game, kept: &mut Vec<_>| {
            let middle = 0.5 * (game.stands(LEFT) + game.stands(RIGHT));
            let heads: Vec<rp::Vec2> = game
                .world
                .bones()
                .iter()
                .filter(|bone| bone.part == rp::BonePart::Skull && !bone.splinter)
                .map(|bone| bone.a)
                .collect();
            let lowest_foot = game
                .world
                .bones()
                .iter()
                .filter(|bone| bone.part == rp::BonePart::Foot && !bone.splinter)
                .map(|bone| bone.a.y.max(bone.b.y))
                .fold(f64::NEG_INFINITY, f64::max);
            kept.push((game.camera, middle, heads, lowest_foot));
        },
    );
    for (name, width, height, touch) in screens {
        let layout = Layout::without_buttons(width, height, touch);
        let (mut tall, mut off) = (Vec::new(), Vec::new());
        let (mut behind, mut below) = (0, 0);
        for (camera, middle, heads, lowest_foot) in played.iter().flatten() {
            let view = layout.view(camera);
            let foot = rp::Vec2 {
                x: 0.0,
                y: *lowest_foot,
            };
            below += usize::from(view.to_screen(foot).y > f64::from(height));
            behind += usize::from(heads.iter().any(|&head| {
                let at = view.to_screen(head);
                layout
                    .button_at(macroquad::math::vec2(at.x as f32, at.y as f32))
                    .is_some()
            }));
            tall.push(100.0 * rp::world_frame().height * view.scale / f64::from(height));
            let x = view
                .to_screen(rp::Vec2 {
                    x: SCENARIO_WIDTH * 0.5 + middle * rp::world_frame().height,
                    y: 0.0,
                })
                .x;
            off.push(100.0 * (x / f64::from(width) - 0.5).abs());
        }
        println!(
            "{name}  a fighter is {:.0}% of the screen tall on average ({:.0}% to {:.0}%); the pair stands {:.0}% of the width off the middle half of the time, {:.0}% a tenth of the time; a head is behind a button {:.1}% of the time, a foot below the screen {:.0}%",
            mean(&tall),
            at(&mut tall, 0.0),
            at(&mut tall, 1.0),
            at(&mut off, 0.5),
            at(&mut off, 0.9),
            100.0 * behind as f64 / off.len() as f64,
            100.0 * below as f64 / off.len() as f64,
        );
    }
}

/// A punch that landed on a head: how far it changed the head's turning, in
/// radians a second, how fast its fist landed, in metres a second, the weight
/// behind it, in kilograms, and whether it was a cross.
struct Blow {
    turn: f64,
    speed: f64,
    weight: f64,
    cross: bool,
    /// How far apart the two stood as it landed, in body heights, whether the
    /// one who threw it was stepping in, and whether the one it struck was
    /// throwing a punch of his own.
    apart: f64,
    stepping_in: bool,
    into_a_punch: bool,
}

/// How hard the punches of whole bouts land on heads, how often a really hard
/// one comes, and how well a punch's landing tells how hard it turns the
/// head, which the engine measures over the three steps after it.
#[test]
#[ignore = "prints how hard punches land; run with --ignored --nocapture"]
fn print_hits() {
    #[derive(Default)]
    struct Kept {
        blows: Vec<Blow>,
        steps: u32,
        landing: [Option<Blow>; 2],
        counted: [u32; 2],
        dazed: [u32; 2],
        down: [bool; 2],
        downs: u32,
    }
    let played = play_each(
        &bouts(&[Level::Normal], &PEOPLE, 2),
        |game, kept: &mut Kept| {
            kept.steps += 1;
            for punch in game.world.landed_punches() {
                if punch.struck == rp::Struck::Head {
                    let doing = |who: usize| game.world.fighter_doing(who).unwrap_or_default();
                    kept.landing[punch.on] = Some(Blow {
                        turn: 0.0,
                        speed: punch.speed,
                        weight: punch.weight,
                        cross: punch.kind == rp::PunchKind::Cross,
                        apart: game.apart(),
                        stepping_in: doing(punch.by).step.is_some_and(|step| step.forward),
                        into_a_punch: doing(punch.on).punch.is_some_and(|punch| punch.going_out),
                    });
                }
            }
            for on in [LEFT, RIGHT] {
                let (count, turn) = game.world.head_blows(on);
                if count != kept.counted[on] {
                    kept.counted[on] = count;
                    if let Some(landing) = kept.landing[on].take() {
                        kept.blows.push(Blow { turn, ..landing });
                    }
                }
                kept.dazed[on] = game.world.rocked(on).0;
                let down = game.world.fighter_fallen(on);
                kept.downs += u32::from(down && !kept.down[on]);
                kept.down[on] = down;
            }
        },
    );
    let minutes = played.iter().map(|kept| f64::from(kept.steps)).sum::<f64>() / 3600.0;
    let dazed: u32 = played.iter().flat_map(|kept| kept.dazed).sum();
    let downs: u32 = played.iter().map(|kept| kept.downs).sum();
    let blows: Vec<Blow> = played.into_iter().flat_map(|kept| kept.blows).collect();
    let each_minute = |count: usize| count as f64 / minutes;
    println!(
        "{} blows to the head in {minutes:.1} minutes, {:.1} a minute; dazed {:.2} times a minute, down {:.2}",
        blows.len(),
        each_minute(blows.len()),
        f64::from(dazed) / minutes,
        f64::from(downs) / minutes,
    );
    let mut turns: Vec<f64> = blows.iter().map(|blow| blow.turn).collect();
    for share in [0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 0.99] {
        println!(
            "  {:>3.0} of 100 turn the head less than {:.1} rad/s",
            100.0 * share,
            at(&mut turns, share)
        );
    }
    for limit in [16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 30.0, 34.0] {
        let over: Vec<&Blow> = blows.iter().filter(|blow| blow.turn >= limit).collect();
        let crosses = over.iter().filter(|blow| blow.cross).count();
        println!(
            "  {limit:.0} rad/s or more: {:.2} a minute, {:.0} of 100 of them crosses",
            each_minute(over.len()),
            100.0 * crosses as f64 / over.len().max(1) as f64
        );
    }
    // What makes a punch hard.
    println!("  how far each turns the head on average (how many of 100 by {HARD:.0} or more):");
    for cross in [false, true] {
        let told = |what: &str, of: &dyn Fn(&Blow) -> bool| {
            let these: Vec<f64> = blows
                .iter()
                .filter(|blow| blow.cross == cross && of(blow))
                .map(|blow| blow.turn)
                .collect();
            let hard = these.iter().filter(|&&turn| turn >= HARD).count();
            println!(
                "    {:<6} {what:<24} {:>5.1} ({:>2.0})  {} punches",
                if cross { "cross" } else { "jab" },
                mean(&these),
                100.0 * hard as f64 / these.len().max(1) as f64,
                these.len()
            );
        };
        for (from, to) in [
            (0.0, 0.40),
            (0.40, 0.46),
            (0.46, 0.52),
            (0.52, 0.58),
            (0.58, 9.0),
        ] {
            told(&format!("from {from:.2} to {to:.2}"), &|blow| {
                (from..to).contains(&blow.apart)
            });
        }
        told("standing", &|blow| !blow.stepping_in);
        told("stepping in", &|blow| blow.stepping_in);
        told("into the other's punch", &|blow| blow.into_a_punch);
        told("not into one", &|blow| !blow.into_a_punch);
    }
    // How closely the turning follows what is known as the fist lands
    // (Pearson's correlation).
    let follows = |value: fn(&Blow) -> f64| {
        let x: Vec<f64> = blows.iter().map(value).collect();
        let y: Vec<f64> = blows.iter().map(|blow| blow.turn).collect();
        let (mx, my) = (mean(&x), mean(&y));
        let sum = |f: &dyn Fn(f64, f64) -> f64| -> f64 {
            x.iter().zip(&y).map(|(&x, &y)| f(x - mx, y - my)).sum()
        };
        sum(&|x, y| x * y) / (sum(&|x, _| x * x) * sum(&|_, y| y * y)).sqrt()
    };
    println!(
        "  the turning follows the landing's speed {:.2}, the weight behind it {:.2}, speed times weight {:.2}",
        follows(|blow| blow.speed),
        follows(|blow| blow.weight),
        follows(|blow| blow.speed * blow.weight)
    );
}

/// How often slow motion comes, how much of the player's time it takes, and how
/// the picture cuts to a hard hit: each opponent's bout played frame by frame,
/// as the game's loop does, with one careful player, one who presses, and one
/// who kicks too.
#[test]
#[ignore = "prints how often the fight slows down; run with --ignored --nocapture"]
fn print_moments() {
    const FRAME: f64 = 1.0 / 60.0;
    #[derive(Default)]
    struct Kept {
        kinds: [u32; 4],
        /// Falls while the fight was in slow motion, and others.
        falls: [u32; 2],
        down: [bool; 2],
        slowed: u32,
        frames: u32,
        was: Option<Kind>,
        /// For each cut, how far past the touch the screen had come before it
        /// and how far before the touch it began again, in steps.
        cuts: Vec<(f64, f64)>,
        shown: f64,
    }
    let seconds = number("RP_SECONDS", 40.0);
    let seeds = number("RP_BOUTS", 1.0) as u64;
    let bouts: Vec<(Style, Player, u64)> = style::ALL
        .into_iter()
        .flat_map(|who| {
            [Player::Boxer, Player::Presser, Player::Kickboxer].map(|player| (who, player))
        })
        .flat_map(|(who, player)| (0..seeds).map(move |seed| (who, player, 7 + seed)))
        .collect();
    let told: Vec<Kept> = std::thread::scope(|scope| {
        let handles: Vec<_> = bouts
            .iter()
            .map(|&(who, player, seed)| {
                scope.spawn(move || {
                    let rules = one_round(seconds);
                    let materials = rp::Materials::default();
                    let game = Game::against(who, seed, Level::Normal, rules, materials);
                    let mut kept = Kept::default();
                    watch_live(game, player, seed, seconds, FRAME, |game| {
                        let now = game.impact.showing();
                        if let Some(kind) = now.filter(|_| now != kept.was) {
                            kept.kinds[kind as usize] += 1;
                        }
                        kept.was = now;
                        for fighter in [LEFT, RIGHT] {
                            let down = game.world.fighter_fallen(fighter);
                            if down && !kept.down[fighter] {
                                kept.falls[usize::from(!game.impact.slowed())] += 1;
                            }
                            kept.down[fighter] = down;
                        }
                        kept.slowed += u32::from(game.impact.slowed());
                        kept.frames += 1;
                        let shown = game.shown_at();
                        if let Some(touch) = game.impact.touches().filter(|_| shown < kept.shown) {
                            kept.cuts.push((kept.shown - touch, touch - shown));
                            println!(
                                "{} against {player:?}, seed {seed}: a hard hit at step {touch:.1}",
                                game.who().name
                            );
                        }
                        kept.shown = shown;
                    });
                    kept
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a bout played through"))
            .collect()
    });
    let sum = |of: &dyn Fn(&Kept) -> u32| told.iter().map(|kept| f64::from(of(kept))).sum::<f64>();
    let minutes = sum(&|kept| kept.frames) / 3600.0;
    println!("in {minutes:.1} minutes of the player's time, each a minute:");
    let names = [
        "touches that hold",
        "hard punches",
        "knockouts",
        "hard kicks",
    ];
    for (kind, name) in names.iter().enumerate() {
        println!("  {name}: {:.1}", sum(&|kept| kept.kinds[kind]) / minutes);
    }
    println!(
        "  falls: {:.1} in slow motion, {:.1} not",
        sum(&|kept| kept.falls[0]) / minutes,
        sum(&|kept| kept.falls[1]) / minutes
    );
    println!(
        "  slowed for {:.0} of 100 of the time",
        100.0 * sum(&|kept| kept.slowed) / sum(&|kept| kept.frames)
    );
    let cuts: Vec<(f64, f64)> = told.into_iter().flat_map(|kept| kept.cuts).collect();
    if cuts.is_empty() {
        return;
    }
    let (mut past, mut before): (Vec<f64>, Vec<f64>) = cuts.iter().copied().unzip();
    let unseen = past.iter().filter(|&&past| past < 0.0).count();
    println!(
        "{} cuts to a hard hit: the touch had not been seen yet in {unseen}, and the screen was {:.1} steps past it half of the time, {:.1} at the most; each began {:.1} steps before the touch half of the time, {:.1} at the least",
        cuts.len(),
        at(&mut past, 0.5),
        at(&mut past, 1.0),
        at(&mut before, 0.5),
        at(&mut before, 0.0),
    );
}

/// What an opponent did in a bout, by what its player sees of it: how one
/// fight differs from the next is how far these differ.
#[derive(Default)]
struct Manner {
    steps: u32,
    punches: u32,
    crosses: u32,
    steps_in: u32,
    steps_back: u32,
    /// Steps of the fight in reach of each other, and the distance added up.
    in_reach: u32,
    apart: f64,
    /// The punches it threw within half a second of the one before, and how
    /// long since its last.
    in_flurries: u32,
    since_punch: u32,
    was: rp::Doing,
}

impl Manner {
    fn read(&mut self, game: &Game) {
        let now = game.world.fighter_doing(RIGHT).unwrap_or_default();
        self.steps += 1;
        self.since_punch += 1;
        self.apart += game.apart();
        self.in_reach += u32::from(game.apart() <= REACH);
        let began = match (self.was.punch, now.punch) {
            (None, Some(_)) => true,
            (Some(was), Some(is)) => is.age < was.age,
            _ => false,
        };
        if began {
            self.punches += 1;
            self.in_flurries += u32::from(self.since_punch <= 36);
            self.since_punch = 0;
            let cross = now
                .punch
                .is_some_and(|punch| punch.kind == rp::PunchKind::Cross);
            self.crosses += u32::from(cross);
        }
        if let (None, Some(step)) = (self.was.step, now.step) {
            if step.forward {
                self.steps_in += 1;
            } else {
                self.steps_back += 1;
            }
        }
        self.was = now;
    }

    /// Punches a minute, crosses and punches in flurries of 100, steps in and
    /// back a minute, how much of the time in reach of 100, and how far apart
    /// on average, in hundredths of a body height.
    fn told(&self) -> [f64; 7] {
        let minutes = f64::from(self.steps) / 3600.0;
        let of_punches = |count: u32| 100.0 * f64::from(count) / f64::from(self.punches.max(1));
        [
            f64::from(self.punches) / minutes,
            of_punches(self.crosses),
            of_punches(self.in_flurries),
            f64::from(self.steps_in) / minutes,
            f64::from(self.steps_back) / minutes,
            100.0 * f64::from(self.in_reach) / f64::from(self.steps),
            100.0 * self.apart / f64::from(self.steps),
        ]
    }
}

const TOLD: [&str; 7] = [
    "punches/min",
    "% crosses",
    "% in flurries",
    "steps in/min",
    "back/min",
    "% in reach",
    "apart",
];

/// How the opponents differ, against the same player (`RP_PLAYER`, the careful
/// boxer unless given) at one level (`RP_LEVEL`): what each does, on average
/// over the seeds and how far it spreads from one fight to the next, and how
/// often he won, hurt, and went down.
#[test]
#[ignore = "prints how alike fights are; run with --ignored --nocapture"]
fn print_sameness() {
    let wanted = |name: &str| std::env::var(name).ok();
    let player = Player::ALL
        .into_iter()
        .find(|player| {
            wanted("RP_PLAYER").is_some_and(|name| name == format!("{player:?}").to_lowercase())
        })
        .unwrap_or(Player::Boxer);
    let level = Level::ALL
        .into_iter()
        .find(|level| wanted("RP_LEVEL").is_some_and(|name| name == level.name()))
        .unwrap_or(Level::Normal);
    let styles: Vec<Style> = match wanted("RP_STYLE") {
        Some(name) => vec![style::named(&name).expect("RP_STYLE names an opponent")],
        None => style::ALL.into_iter().chain([style::PLAIN]).collect(),
    };
    let seeds = number("RP_BOUTS", 2.0) as u64;
    let bouts: Vec<(Style, Level, Player, u64)> = styles
        .iter()
        .flat_map(|&who| (1..=seeds).map(move |seed| (who, level, player, seed)))
        .collect();
    #[derive(Default)]
    struct Kept {
        manner: Manner,
        clean: [u32; 2],
        dazed: [u32; 2],
        falls: [u32; 2],
        down: [bool; 2],
    }
    let played = play_each(&bouts, |game, kept: &mut Kept| {
        kept.manner.read(game);
        kept.clean = game.bout.clean();
        for fighter in [LEFT, RIGHT] {
            kept.dazed[fighter] = game.world.rocked(fighter).0;
            let down = game.world.fighter_fallen(fighter);
            kept.falls[fighter] += u32::from(down && !kept.down[fighter]);
            kept.down[fighter] = down;
        }
    });
    println!(
        "{level:?}, against a {player:?}\n{:<10}{}   clean him/you  dazed him/you  falls him/you (a bout)",
        "",
        TOLD.map(|name| format!("{name:>14}")).join("")
    );
    for style in styles {
        let his: Vec<&Kept> = bouts
            .iter()
            .zip(&played)
            .filter(|((who, ..), _)| who.name == style.name)
            .map(|(_, kept)| kept)
            .collect();
        let cells: Vec<String> = (0..TOLD.len())
            .map(|k| {
                let values: Vec<f64> = his.iter().map(|kept| kept.manner.told()[k]).collect();
                let middle = mean(&values);
                let off: Vec<f64> = values
                    .iter()
                    .map(|value| (value - middle).powi(2))
                    .collect();
                format!("{:>14}", format!("{middle:.0} +/-{:.0}", mean(&off).sqrt()))
            })
            .collect();
        let each = |of: &dyn Fn(&Kept) -> u32| {
            his.iter().map(|kept| f64::from(of(kept))).sum::<f64>() / his.len() as f64
        };
        println!(
            "{:<10}{}   {:>5.1} / {:<5.1}  {:>5.1} / {:<5.1}  {:>5.1} / {:<5.1}",
            style.name,
            cells.join(""),
            each(&|kept| kept.clean[RIGHT]),
            each(&|kept| kept.clean[LEFT]),
            each(&|kept| kept.dazed[RIGHT]),
            each(&|kept| kept.dazed[LEFT]),
            each(&|kept| kept.falls[RIGHT]),
            each(&|kept| kept.falls[LEFT]),
        );
    }
}
