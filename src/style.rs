//! The opponents: six fighters, each with a way of fighting of his own, one
//! drawn at random for each fight, so that no two in a row are the same (the
//! user's idea, 2026-12-26: "it feels the same every time you just come to the
//! game and play against the computer ... each time you play it might do
//! something random"). Until v0.21 there was one: whoever played against him,
//! he threw 35 to 39 punches a minute, give or take 5, and took a step six to
//! nine times (`readouts.rs`, `print_sameness`).
//!
//! What makes people enjoy a game and go on playing is above all wanting to
//! see what happens next (Kao et al. 2024, 1,699 players,
//! doi:10.1145/3613904.3642656), and boxing's own answer is the styles real
//! boxers have: the swarmer who crowds you, the out-boxer who hits and is
//! gone, the counter-puncher who waits for you, the slugger with one hard
//! shot. Each opponent is one of them, named after the thing in physics that
//! says how he fights, and the player reads it before the fight with what to
//! do about it, as Punch-Out!! lets a player learn each boxer.
//!
//! A style only shapes what the opponent decides (`opponent.rs`): how he
//! moves and hits is the same AI and the same body for all, whatever he looks
//! like. How late he sees things and how often he errs stays his level's.

use realistic_physics as rp;
use rp::draw::Kit;

/// How a fighter takes being hurt: dazed by a blow, or knocked down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    /// He fights on as he did.
    Cool,
    /// He comes back swinging.
    Angry,
    /// He keeps away until his head is clear.
    Careful,
}

/// How an opponent fights. Where a number stands beside his level's own
/// (`opponent::Traits`), 1 leaves it as the level has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// What the screen calls him, and what it says of him before the fight.
    pub name: &'static str,
    pub says: &'static str,
    /// How he looks; his tag has the colour of his shorts.
    pub kit: Kit,
    /// How much longer than his level's he waits between his attacks.
    pub wait: f64,
    /// How often an attack of his is one punch, two, three, and so on, by
    /// weight; empty for his level's own jabs and crosses.
    pub burst: &'static [u32],
    /// The share of his punches that are crosses.
    pub crosses: f64,
    /// How much likelier he punches back at a punch of the player's, and how
    /// much longer he waits before the next time.
    pub counters: f64,
    pub counter_wait: f64,
    /// How much likelier he holds off: after he is hit, or for no reason.
    pub holds_off: f64,
    /// How much likelier he gives ground, or lets a flurry blow over; 0 for
    /// one who never does.
    pub yields: f64,
    /// The chance that, hit, he punches back at once.
    pub fires_back: f64,
    /// The chance that being hit, or punched at, does not stop an attack of
    /// his under way.
    pub stubborn: f64,
    /// How often a second he steps in on a player already in reach.
    pub presses: f64,
    /// The chance that he kicks in place of a punch, where a kick can land
    /// (`opponent::KICKS`); 0 for one who never does.
    pub kicks: f64,
    /// How long he stays out of reach before he comes in with an attack, the
    /// shortest and the longest, in seconds; none for one who comes in as soon
    /// as he can.
    pub lurks: Option<(f64, f64)>,
    /// The chance he steps back out after an attack.
    pub leaves: f64,
    /// How long it takes him to get going, in seconds, about half a round for
    /// one a player should feel start slowly: his waits begin long
    /// and shrink until then, and a blow that hurts him sends him back to the
    /// beginning; 0 for one who is the same all along.
    pub gathers: f64,
    /// How long he fights in one way before he takes up another opponent's,
    /// the shortest and the longest, in seconds.
    pub changes: Option<(f64, f64)>,
    pub temper: Temper,
}

/// The opponent the game had alone until v0.21: a bit of everything, as his
/// level has it, and no kicks. The tests and the trial's tables of the levels
/// play him.
pub const PLAIN: Style = Style {
    name: "OPPONENT",
    says: "",
    kit: Kit::RIGHT,
    wait: 1.0,
    burst: &[],
    crosses: 0.4,
    counters: 1.0,
    counter_wait: 1.0,
    holds_off: 1.0,
    yields: 1.0,
    fires_back: 0.15,
    stubborn: 0.0,
    presses: 0.0,
    kicks: 0.0,
    lurks: None,
    leaves: 0.0,
    gathers: 0.0,
    changes: None,
    temper: Temper::Cool,
};

/// The opponents a fight is drawn from.
pub const ALL: [Style; 6] = [
    // The swarmer.
    Style {
        name: "GRAVITY",
        says: "He always comes closer.",
        kit: Kit {
            skin: [(158, 108, 82), (178, 124, 96)],
            hair: (24, 18, 18),
            head: None,
            beard: 0.9,
            cloth: [(70, 34, 112), (138, 76, 200)],
            band: [(28, 24, 34), (46, 40, 54)],
        },
        wait: 0.7,
        burst: &[1, 4, 4, 2],
        crosses: 0.45,
        counters: 0.6,
        holds_off: 0.2,
        yields: 0.0,
        fires_back: 0.4,
        stubborn: 0.8,
        presses: 1.6,
        kicks: 0.12,
        temper: Temper::Angry,
        ..PLAIN
    },
    // The out-boxer.
    Style {
        name: "ORBIT",
        says: "He hits you and moves away.",
        kit: Kit {
            skin: [(200, 148, 124), (218, 168, 144)],
            hair: (138, 98, 52),
            head: Some(5.5),
            beard: 0.0,
            cloth: [(14, 92, 96), (40, 168, 168)],
            ..Kit::RIGHT
        },
        burst: &[5, 4, 1],
        crosses: 0.35,
        counters: 0.3,
        holds_off: 0.4,
        yields: 2.0,
        kicks: 0.6,
        lurks: Some((0.25, 1.3)),
        leaves: 0.95,
        temper: Temper::Careful,
        ..PLAIN
    },
    // The counter-puncher.
    Style {
        name: "REACTION",
        says: "Hit him, and he hits back.",
        kit: Kit::RIGHT,
        wait: 3.2,
        burst: &[1],
        crosses: 0.7,
        counters: 2.4,
        counter_wait: 0.15,
        holds_off: 0.2,
        yields: 0.0,
        fires_back: 0.8,
        stubborn: 0.8,
        kicks: 0.45,
        temper: Temper::Cool,
        ..PLAIN
    },
    // The slugger.
    Style {
        name: "FORCE",
        says: "He throws only his hardest shots.",
        kit: Kit {
            skin: [(106, 70, 54), (128, 86, 66)],
            hair: (20, 16, 16),
            head: Some(3.5),
            beard: 0.4,
            cloth: [(124, 82, 14), (222, 164, 44)],
            band: [(24, 22, 22), (42, 40, 40)],
        },
        wait: 1.7,
        burst: &[1],
        crosses: 1.0,
        counters: 0.5,
        holds_off: 0.8,
        yields: 1.0,
        stubborn: 0.9,
        kicks: 0.6,
        lurks: Some((0.9, 2.2)),
        leaves: 0.45,
        temper: Temper::Angry,
        ..PLAIN
    },
    // The one who builds up.
    Style {
        name: "INERTIA",
        says: "Slow to start. Hard to stop.",
        kit: Kit {
            skin: [(204, 150, 124), (222, 170, 144)],
            hair: (142, 62, 26),
            head: Some(4.5),
            beard: 0.8,
            cloth: [(134, 54, 12), (232, 112, 36)],
            ..Kit::RIGHT
        },
        wait: 1.0,
        burst: &[2, 3, 3, 3, 2],
        crosses: 0.5,
        counters: 0.5,
        holds_off: 0.25,
        yields: 0.0,
        fires_back: 0.3,
        stubborn: 0.9,
        presses: 0.5,
        kicks: 0.25,
        gathers: 14.0,
        temper: Temper::Careful,
        ..PLAIN
    },
    // The one nobody can read.
    Style {
        name: "CHAOS",
        says: "Nobody knows what he does next.",
        kit: Kit {
            skin: [(172, 122, 92), (192, 140, 108)],
            hair: (26, 22, 24),
            head: Some(6.5),
            beard: 0.28,
            cloth: [(44, 92, 24), (102, 178, 56)],
            band: [(186, 160, 40), (242, 214, 72)],
        },
        kicks: 0.4,
        changes: Some((4.0, 9.0)),
        temper: Temper::Angry,
        ..PLAIN
    },
];

/// Who the `fight`th fight of a visit is against, from 0: every opponent once,
/// in an order that follows from `seed`, before any comes again, and never the
/// same twice in a row.
pub fn drawn(seed: u64, fight: u64) -> Style {
    let count = ALL.len() as u64;
    let order = |lap: u64| {
        let mut left: Vec<usize> = (0..ALL.len()).collect();
        let mut state = seed.wrapping_add(lap.wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1;
        let mut order = Vec::new();
        while !left.is_empty() {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let draw = state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33;
            order.push(left.remove(draw as usize % left.len()));
        }
        order
    };
    let mut now = order(0);
    for lap in 1..=fight / count {
        // A lap that would begin with whom the one before it ended with begins
        // with the next, and has him last.
        let last = now.last().copied();
        now = order(lap);
        if now.first().copied() == last {
            now.rotate_left(1);
        }
    }
    ALL[now[(fight % count) as usize]]
}

/// The opponent called `name`, in any case: for captures and read-outs.
#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn named(name: &str) -> Option<Style> {
    ALL.into_iter()
        .chain([PLAIN])
        .find(|style| style.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever the visit, six fights in a row are against six opponents, and
    /// the next is never against the one before.
    #[test]
    fn every_opponent_comes_before_any_comes_again() {
        for seed in 0..200 {
            let fights: Vec<&str> = (0..18).map(|fight| drawn(seed, fight).name).collect();
            assert!(
                fights.windows(2).all(|pair| pair[0] != pair[1]),
                "seed {seed}: {fights:?}"
            );
            let mut first: Vec<&str> = fights[..ALL.len()].to_vec();
            first.sort_unstable();
            first.dedup();
            assert_eq!(first.len(), ALL.len(), "seed {seed}: {fights:?}");
        }
        // And visits do not all begin with the same one.
        let begins: std::collections::HashSet<&str> =
            (0..60).map(|seed| drawn(seed, 0).name).collect();
        assert_eq!(begins.len(), ALL.len());
    }

    /// What the screen says of each fits a phone held upright, and uses only
    /// letters its font draws.
    #[test]
    fn what_is_said_of_each_is_short() {
        for style in ALL {
            assert!(style.name.len() <= 9, "{}", style.name);
            assert!((10..=38).contains(&style.says.len()), "{}", style.says);
            assert!(style.says.is_ascii() && style.name.is_ascii());
        }
    }
}
