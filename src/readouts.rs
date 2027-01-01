//! Read-outs of what whole bouts are like for their player, for judging the
//! camera, the big hits, and the opponents by numbers over many bouts rather
//! than by one that happened to be watched: `cargo test --release
//! print_framing -- --ignored --nocapture` (how large the fighters are drawn
//! on a PC and on phones, and how much of them is hidden), `print_hits` (how
//! hard punches land and how often a really hard one comes), and
//! `print_sameness` (how much one fight differs from the next). `RP_BOUTS=N`
//! plays N seeds of each (default 4), of `RP_SECONDS=S` (default 60).

use realistic_physics as rp;
use rp::scenarios::SCENARIO_WIDTH;

use crate::bout::Rules;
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
