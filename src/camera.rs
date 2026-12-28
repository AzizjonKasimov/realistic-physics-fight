//! The camera: which part of the ring the screen shows, and how large. It
//! frames the two fighters as a boxing broadcast does: it keeps to the middle
//! between them, as near as lets both heads, trunks, and arms stay on the
//! screen, and while they trade punches it comes so near that their shins
//! leave a wide screen's lower edge. It draws back to show both from head to
//! foot as they move apart, and at once when one is dazed or down, so that a
//! fall is seen whole. A hard hit has it push in on the struck head for a
//! moment (`impact.rs`).
//!
//! Until v0.21 it stood at the ring's middle and showed both from head to
//! foot always, and a fighter near one side of the ring had it show as much
//! of the empty other side: over whole bouts a fighter was drawn 23% as tall
//! as a phone held upright on average, 46% as one held sideways, and 76% as a
//! PC's window (`readouts.rs`, `print_framing`). "Most of the time when I
//! play, the characters are zoomed out for some reason" (the user,
//! 2026-12-26).

use realistic_physics as rp;
use rp::scenarios::SCENARIO_WIDTH;
use rp::BonePart;

use crate::game::{LEFT, RIGHT};

/// Room kept past the outermost bones of the fighters' heads, trunks, and
/// arms, in body heights: the flesh over them, and some air.
const PAD: f64 = 0.13;
/// The least of it kept at any moment, while the camera makes room.
const LEAST_PAD: f64 = 0.075;
/// The least the screen shows each side of the camera's middle, in body
/// heights: two fighters in reach of each other.
pub const LEAST_HALF: f64 = 0.36;
/// The most it shows: the world's sides are 1.13 from its middle.
pub const MOST_HALF: f64 = 1.11;
/// How much larger than from head to foot the fighters are drawn while they
/// trade punches, where the screen's height is what limits them: their shins
/// leave its lower edge.
pub const NEAREST: f64 = 1.28;
/// How wide the pair stands, in body heights between their outermost bones,
/// for the camera to come its nearest, and to show both from head to foot.
const TRADING: f64 = 0.60;
const PARTED: f64 = 0.82;
/// How long after a blow dazed it a fighter may still go down, in seconds:
/// the camera shows the floor meanwhile.
const MAY_FALL_SECONDS: f64 = 1.5;
/// How much the fighters may move or need less room before the camera follows,
/// in body heights, so that it does not sway with their stance.
const SLACK: f64 = 0.025;
/// How slowly the camera follows, in seconds: the time it takes to cover all
/// but a third of the way. To the side with the pair, out to make room, in
/// again once less is needed, down to the floor, and near again.
const ASIDE_SECONDS: f64 = 0.30;
const OUT_SECONDS: f64 = 0.12;
const IN_SECONDS: f64 = 0.80;
const TO_FLOOR_SECONDS: f64 = 0.22;
const NEAR_SECONDS: f64 = 0.70;

/// What the camera shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Where across the ring it looks, in body heights from the ring's
    /// middle, the left side below 0.
    pub middle: f64,
    /// How far each side of there the screen shows at least, in body heights.
    pub half: f64,
    /// How near it is where only the screen's height limits it: from 0, both
    /// fighters from head to foot, to 1, `NEAREST` times as large.
    pub near: f64,
    /// How far it has pushed in on a hard hit, from 0 to 1, and the place in
    /// the world it pushes in on.
    pub push: f64,
    pub on: rp::Vec2,
}

impl Default for Camera {
    /// Both fighters where they start, from head to foot.
    fn default() -> Camera {
        Camera {
            middle: 0.0,
            half: 0.62,
            near: 0.0,
            push: 0.0,
            on: rp::Vec2 {
                x: SCENARIO_WIDTH * 0.5,
                y: rp::world_frame().origin.y,
            },
        }
    }
}

/// `from` moved toward `to` as far as `dt` seconds take it, covering all but a
/// third of the way in `seconds`.
fn toward(from: f64, to: f64, dt: f64, seconds: f64) -> f64 {
    from + (to - from) * (1.0 - (-dt / seconds).exp())
}

impl Camera {
    /// The whole ring, both fighters from head to foot wherever they stand:
    /// where a card has to keep clear of them.
    pub fn whole_ring() -> Camera {
        Camera {
            half: MOST_HALF,
            ..Camera::default()
        }
    }

    /// Follows the fighters `dt` seconds on.
    pub fn follow(&mut self, world: &rp::World, dt: f64) {
        let (left, right) = extent(world);
        let middle = 0.5 * (left + right);
        if (middle - self.middle).abs() > SLACK {
            self.middle = toward(self.middle, middle, dt, ASIDE_SECONDS);
        }
        // Both stay on the screen however fast they move.
        let least = (right - self.middle).max(self.middle - left);
        let need = (least + PAD).clamp(LEAST_HALF, MOST_HALF);
        if need > self.half {
            let made = toward(self.half, need, dt, OUT_SECONDS);
            self.half = made.max((least + LEAST_PAD).min(MOST_HALF));
        } else if need < self.half - SLACK {
            self.half = toward(self.half, need, dt, IN_SECONDS);
        }
        let steady = [LEFT, RIGHT].into_iter().all(|fighter| {
            let dazed = world.rocked(fighter).1;
            !world.fighter_fallen(fighter) && dazed.is_none_or(|since| since > MAY_FALL_SECONDS)
        });
        let near = if steady {
            ((PARTED - (right - left)) / (PARTED - TRADING)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let seconds = if near < self.near && !steady {
            TO_FLOOR_SECONDS
        } else {
            NEAR_SECONDS
        };
        self.near = toward(self.near, near, dt, seconds);
    }
}

/// From where to where across the ring the fighters reach, in body heights
/// from its middle: the outermost bones of their heads, trunks, and arms, and
/// of a fighter down its legs' too, which lie as long as the rest of it.
pub fn extent(world: &rp::World) -> (f64, f64) {
    let down = [LEFT, RIGHT].map(|fighter| world.fighter_fallen(fighter));
    let height = rp::world_frame().height;
    world
        .bones()
        .iter()
        .filter(|bone| {
            let leg = matches!(bone.part, BonePart::Thigh | BonePart::Shin | BonePart::Foot);
            !bone.splinter && (!leg || down.get(bone.body as usize).copied().unwrap_or(false))
        })
        .flat_map(|bone| [bone.a.x, bone.b.x])
        .map(|x| (x - SCENARIO_WIDTH * 0.5) / height)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), x| {
            (least.min(x), most.max(x))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::vec2;

    use crate::controls::Act;
    use crate::game::Game;
    use crate::hud::Layout;

    /// Standing where they start, the fighters are framed and the camera
    /// stays still for their stance's sway.
    #[test]
    fn the_camera_does_not_sway_with_the_stance() {
        let mut game = Game::new(1, crate::opponent::Level::Normal);
        let mut middles = Vec::new();
        for step in 0..300 {
            game.second_player_joins();
            game.step();
            if step >= 120 {
                middles.push(game.camera.middle);
            }
        }
        let (least, most) = middles
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), &x| {
                (least.min(x), most.max(x))
            });
        assert!(most - least < 0.02, "it swayed {:.3}", most - least);
    }

    /// Wherever the fighters go, both their heads, trunks, and arms stay on
    /// the screen, on a phone held upright, large and small ones held sideways,
    /// and a PC, and no button lies over the head of one on its feet: the left
    /// one steps back to the ring's edge and comes in again, each step pressed
    /// once the one before is done.
    #[test]
    fn both_fighters_stay_on_the_screen() {
        let mut game = Game::new(1, crate::opponent::Level::Normal);
        let screens = [
            (390.0, 844.0, true),
            (844.0, 390.0, true),
            (667.0, 331.0, true),
            (640.0, 280.0, true),
            (568.0, 232.0, true),
            (1920.0, 945.0, false),
        ];
        let mut furthest = 0.0_f64;
        for step in 0..900 {
            game.second_player_joins();
            match step {
                70 | 160 => game.press(LEFT, Act::StepOut),
                340 | 430 | 520 => game.press(LEFT, Act::StepIn),
                600 | 680 => game.press(LEFT, Act::Cross),
                _ => {}
            }
            game.step();
            furthest = furthest.max(-game.stands(LEFT));
            for (width, height, touch) in screens {
                let layout = Layout::without_buttons(width, height, touch);
                let view = layout.view(&game.camera);
                for bone in game.world.bones().iter().filter(|bone| {
                    !matches!(bone.part, BonePart::Thigh | BonePart::Shin | BonePart::Foot)
                }) {
                    for end in [bone.a, bone.b] {
                        let at = view.to_screen(end);
                        assert!(
                            (0.0..=f64::from(width)).contains(&at.x)
                                && (0.0..=f64::from(height)).contains(&at.y),
                            "step {step}: a {:?} of fighter {} is drawn at {at:?}, off the {width}x{height} screen",
                            bone.part,
                            bone.body
                        );
                        let under = layout.button_at(vec2(at.x as f32, at.y as f32));
                        assert!(
                            bone.part != BonePart::Skull
                                || under.is_none()
                                || game.world.fighter_fallen(bone.body as usize),
                            "step {step}: {under:?} lies over the head of fighter {} on the {width}x{height} screen",
                            bone.body
                        );
                    }
                }
            }
        }
        assert!(furthest > 0.7, "the fighter went only {furthest:.2} out");
    }
}
