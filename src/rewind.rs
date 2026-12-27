//! Going back to just before a hard hit, so that it is seen in slow motion from
//! its start (`impact.rs`). How hard a punch was is known only once its fist
//! has landed, and it lands about seven steps after its key, 0.12 seconds:
//! too soon to play a copy of the fight ahead on a phone, whose step fills a
//! frame. Nor does anything seen of a fist on its way tell a hard one: over 33
//! minutes of bouts, to catch 8 of 10 hard hits five steps before they landed,
//! by the fist's place and speed, the head's, and a dozen signs more, 34
//! punches a minute would have to be slowed, 32 of them for nothing
//! (2026-12-26).
//!
//! So the game does as film editors do. They cut from one shot of a blow to a
//! nearer one that begins a few frames before it, and nobody sees that time
//! went back; it makes the blow look stronger. A step after a hard hit has
//! landed the picture cuts to the struck head, a tenth of a second earlier, and
//! the punch comes in again, slowly.
//!
//! The hit seen then is not a recording. It is the fight itself, gone back to a
//! copy of the world kept as the punch set off and told the same moves again,
//! as fighting games played over the internet go back and make their last steps
//! again (rollback). The engine's step is the same to the last bit whenever it
//! is made from the same world, so it comes to the same hit, with its bruises,
//! its blood, and its sound each at their moment, and from there the fight goes
//! on as it would have.

use std::collections::VecDeque;

use realistic_physics as rp;
use rp::sound::Foley;

use crate::game::{LEFT, RIGHT};

/// How many steps a copy is kept for: of 2,753 punches that landed on a head,
/// none took more than 17.
const LONGEST: u64 = 24;

/// What the world was told in a step, to be told it again.
#[derive(Clone, Debug, Default)]
pub struct Told {
    pub moves: Vec<(usize, rp::Move)>,
    /// The rest given to the fighters' arms after it between rounds, in
    /// seconds.
    pub rest: Option<f64>,
    /// The fighter knocked down in it, which its player feels.
    pub knocked_down: Option<usize>,
}

/// The world as a punch set off, after the fight's `step`th step, and what the
/// sound remembered of it.
pub struct Kept {
    pub world: rp::World,
    pub foley: Foley,
    pub step: u64,
}

/// The copies of the world to go back to, and what it was told since.
#[derive(Default)]
pub struct Rewind {
    /// The world as each fighter's last punch set off, and how long that punch
    /// had been on its way at the last step, while it was.
    kept: [Option<Box<Kept>>; 2],
    ages: [Option<f64>; 2],
    /// What the world was told in each step since the older copy, the oldest
    /// first, each with the step's number.
    told: VecDeque<(u64, Told)>,
    /// What it is still to be told again, having gone back.
    again: VecDeque<Told>,
    /// The world it must come to, for the tests.
    #[cfg(test)]
    comes_to: Option<u64>,
}

impl Rewind {
    /// Takes in the fight's `step`th step, in which the world was `told` that:
    /// keeps a copy of the world if a punch set off in it and it is `worth`
    /// one.
    pub fn watch(&mut self, world: &rp::World, foley: &Foley, step: u64, told: Told, worth: bool) {
        self.told.push_back((step, told));
        for by in [LEFT, RIGHT] {
            let punch = world.fighter_doing(by).and_then(|doing| doing.punch);
            let age = punch.filter(|punch| punch.going_out).map(|punch| punch.age);
            let set_off = match (self.ages[by], age) {
                (None, Some(_)) => true,
                (Some(was), Some(now)) => now < was,
                _ => false,
            };
            self.ages[by] = age;
            if set_off && worth {
                self.kept[by] = Some(Box::new(Kept {
                    world: world.clone(),
                    foley: foley.clone(),
                    step,
                }));
            } else if self.kept[by]
                .as_ref()
                .is_some_and(|kept| step - kept.step > LONGEST)
            {
                self.kept[by] = None;
            }
        }
        let oldest = self.kept.iter().flatten().map(|kept| kept.step).min();
        let needed = oldest.unwrap_or(step);
        while self.told.front().is_some_and(|&(step, _)| step <= needed) {
            self.told.pop_front();
        }
    }

    /// The world as `by`'s last punch set off, `now` being the last step made:
    /// what it was told since is told it again by `next`. None if no copy was
    /// kept.
    pub fn back(&mut self, by: usize, now: u64) -> Option<Kept> {
        let kept = self.kept[by].take()?;
        let since = std::mem::take(&mut self.told)
            .into_iter()
            .filter(|&(step, _)| step > kept.step);
        self.again = since.map(|(_, told)| told).collect();
        self.kept = [None, None];
        debug_assert_eq!(kept.step + self.again.len() as u64, now);
        Some(*kept)
    }

    /// What the world is told in the next of the steps made again, if any are
    /// left.
    pub fn next(&mut self) -> Option<Told> {
        self.again.pop_front()
    }

    /// The tests see to it that the steps made again come to the world they
    /// came to the first time.
    #[cfg(test)]
    pub fn must_come_to(&mut self, world: &rp::World) {
        self.comes_to = Some(rp::inspect::digest(world));
    }

    #[cfg(test)]
    pub fn check(&mut self, world: &rp::World) {
        if self.again.is_empty() {
            if let Some(comes_to) = self.comes_to.take() {
                assert_eq!(
                    rp::inspect::digest(world),
                    comes_to,
                    "the steps made again came to another world"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bout::Rules;
    use crate::game::Game;
    use crate::impact::{Kind, FROM_BEFORE};
    use crate::opponent::Level;
    use crate::style;
    use crate::trial::{watch_live, Player};

    /// What a hard hit was like on the screen, as the frames of a fight went.
    #[derive(Debug, Default)]
    struct Shown {
        /// When its fist touched, and the moment the screen had come to before
        /// it cut back, and the first it showed after, all in steps.
        touch: f64,
        came_to: f64,
        from: f64,
        /// Pictures from the cut to the touch, and pictures of the touch.
        coming: u32,
        still: u32,
        /// How often the punch was heard, and whether each time as the picture
        /// stood still on its touch.
        heard: u32,
        on_the_touch: bool,
        out: bool,
    }

    /// Plays `seconds` of a fight on `materials` frame by frame, as the game's
    /// loop does, and tells how each hard hit was shown, but for one still coming
    /// in as the time is up. The game sees to it that every way back comes to the
    /// same world (`Rewind::check`).
    fn hard_hits(materials: rp::Materials, seed: u64, seconds: f64) -> (Vec<Shown>, u64) {
        let rules = Rules::default();
        let game = Game::against(style::ALL[0], seed, Level::Hard, rules, materials);
        let mut hits: Vec<Shown> = Vec::new();
        let mut last = 0.0;
        let mut ends = 0;
        watch_live(game, Player::Presser, seed, seconds, 1.0 / 60.0, |game| {
            let now = game.shown_at();
            if let Some(touch) = game.impact.touches() {
                if now < last {
                    hits.push(Shown {
                        touch,
                        came_to: last,
                        from: now,
                        on_the_touch: true,
                        ..Shown::default()
                    });
                }
                hits.last_mut().expect("a hit comes after a cut").coming += 1;
            }
            let touching = |hit: &Shown| (now - hit.touch).abs() < 1.0e-6;
            if let Some(hit) = hits.last_mut().filter(|hit| touching(hit)) {
                hit.still += 1;
            }
            for sensed in game.take_sensed() {
                let at = sensed.touched_at();
                if let Some(hit) = hits.last_mut().filter(|hit| at == Some(hit.touch)) {
                    hit.heard += 1;
                    hit.on_the_touch &= touching(hit);
                }
            }
            if game.impact.showing() == Some(Kind::Out) {
                hits.last_mut().expect("a knockout was cut to").out = true;
            }
            last = now;
            ends = rp::inspect::digest(&game.world);
        });
        // The fight may be left as the last of them still comes in.
        if hits.last().is_some_and(|hit| last < hit.touch) {
            hits.pop();
        }
        (hits, ends)
    }

    /// Each hard hit is seen once, slowly, from before its fist touches: the
    /// screen had come to its touch at the most, not past the step it landed
    /// in, when the picture cut back to where the fist was on its way; it comes
    /// to the touch over a third of a second or more, stands still on it, and
    /// the punch is heard then and only then. So is one that knocks a fighter
    /// out.
    #[test]
    fn a_hard_hit_is_seen_and_heard_once_slowly() {
        let easy = rp::Materials {
            knockout_turn: 21.0,
            knockout_more_seconds: 0.0,
            ..rp::Materials::default()
        };
        let fights = [(rp::Materials::default(), 7), (easy, 7)];
        let shown = std::thread::scope(|scope| {
            let played = fights
                .map(|(materials, seed)| scope.spawn(move || hard_hits(materials, seed, 26.0).0));
            played.map(|fight| fight.join().expect("a fight played through"))
        });
        assert!(!shown[0].is_empty(), "no hard hit in the first fight");
        assert!(
            shown[1].iter().any(|hit| hit.out),
            "nobody was knocked out in the second: {:?}",
            shown[1]
        );
        for hit in shown.iter().flatten() {
            assert!(hit.came_to < hit.touch + 1.0, "it was over before: {hit:?}");
            let before = hit.touch - hit.from;
            assert!(
                (3.0..=FROM_BEFORE + 1.0e-6).contains(&before),
                "it began {before:.1} steps before the touch: {hit:?}"
            );
            assert!(hit.coming >= 20, "it came too fast: {hit:?}");
            assert!(hit.still >= 5, "it did not stop on the touch: {hit:?}");
            assert!(hit.heard == 1 && hit.on_the_touch, "{hit:?}");
        }
    }
}
