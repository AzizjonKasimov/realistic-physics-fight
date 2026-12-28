//! The place the fight stands in: a boxing ring in a dark hall, seen from its
//! side, with its canvas, its far ropes and their two posts, a crowd in the
//! dark behind them, and the lamps over it. Without it the fighters stood
//! before two shades of black, and a camera that follows them had nothing to
//! move past (`camera.rs`).
//!
//! Only drawn: nothing here touches the fight. Everything stands at a depth
//! behind the fighters and is drawn as a camera at `EYE` would see it, so that
//! the ropes and the crowd move less than the fighters as the camera goes
//! along, the farther the less. The ring is a real one's size: 5.3 m between
//! its ropes, four of them at 46, 76, 107, and 137 cm over the canvas (the
//! Association of Boxing Commissions' and World Boxing's rules ask for four
//! ropes and 4.9 to 6.1 m), the canvas about a metre over the hall's floor.
//!
//! The crowd rises, waves, and takes pictures as a hard hit lands, and settles
//! down again.

use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;
use realistic_physics as rp;
use rp::scenarios::SCENARIO_WIDTH;

use crate::camera::Camera;
use crate::impact::Kind;

/// How far the camera stands before the fighters and how high over the
/// canvas, in body heights, as the hall is drawn: from a seat a few rows back.
const EYE: (f64, f64) = (4.6, 0.95);
/// How far behind the fighters the far ropes are, and how far to each side of
/// the ring's middle its corners.
const ROPES_DEEP: f64 = 1.45;
const CORNER: f64 = 1.52;
/// The ropes' heights over the canvas, how thick they are, and how high the
/// posts stand, in body heights.
const ROPES: [f64; 4] = [0.26, 0.44, 0.61, 0.78];
const ROPE_THICK: f64 = 0.018;
const POST: (f64, f64) = (0.05, 0.86);
/// The crowd: how many rows, how far behind the fighters the first sits and
/// each after it, how high over the canvas the first row's heads are and how
/// much higher each after it, and how far apart people sit.
const ROWS: usize = 8;
const FIRST_ROW: (f64, f64) = (3.1, 0.13);
const EACH_ROW: (f64, f64) = (0.55, 0.185);
const SEAT: f64 = 0.27;
/// How many seats a row has to each side of the ring's middle. The windows of
/// PCs and phones show 26 to 53 of a row, and only one 17 times as wide as it
/// is high would show a row's end. Until v0.27 a row had none, and a window
/// that left the fighters next to no height, and so drew them tiny, showed
/// thousands of its seats: 419 by 209 ran at 20 frames a second and took 125
/// MB, where 40 are enough.
const SEATS_A_SIDE: f64 = 120.0;
/// How long the crowd takes to settle down after a hard hit, in seconds.
const SETTLES_SECONDS: f64 = 1.6;

const fn dark(r: u8, g: u8, b: u8) -> (u8, u8, u8) {
    (r, g, b)
}

/// The hall's dark, at its top and down behind the ropes.
const HALL: [(u8, u8, u8); 2] = [dark(7, 7, 11), dark(22, 20, 31)];
/// The canvas, under the lamps and away from them.
const CANVAS: [(u8, u8, u8); 2] = [dark(92, 100, 118), dark(26, 27, 36)];
/// The ropes, from the lowest, and the posts' pads: each fighter's colour in
/// the corner behind it.
const ROPE_COLOURS: [(u8, u8, u8); 4] = [
    dark(42, 60, 100),
    dark(98, 96, 104),
    dark(98, 96, 104),
    dark(106, 38, 41),
];
const PADS: [(u8, u8, u8); 2] = [dark(38, 72, 140), dark(142, 40, 42)];

fn rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgba(r, g, b, 255)
}

fn mixed(a: Color, b: Color, share: f64) -> Color {
    rp::draw::mix(a, b, share as f32)
}

/// A number from 0 to 1 that `seat` and `what` always give (SplitMix64's
/// finaliser).
fn drawn(seat: i64, what: u64) -> f64 {
    let mut z = (seat as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(what.wrapping_mul(0xD1B5_4A32_D192_ED03));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// The hall as it is now: how excited its crowd is.
#[derive(Clone, Debug, Default)]
pub struct Arena {
    /// Seconds of the player's time since the fight began.
    clock: f64,
    /// How excited the crowd is, from 0 to 1, and when it last jumped up.
    excited: f64,
    jumped: f64,
    was: Option<Kind>,
}

/// Shapes gathered to be drawn together, as triangles of one colour a corner.
#[derive(Default)]
struct Shapes {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
}

impl Shapes {
    fn corner(&mut self, at: Vec2, colour: Color) -> u16 {
        self.vertices
            .push(Vertex::new(at.x, at.y, 0.0, 0.0, 0.0, colour));
        (self.vertices.len() - 1) as u16
    }

    /// A shape of four corners in order, each its colour.
    fn four(&mut self, corners: [Vec2; 4], colours: [Color; 4]) {
        // The most macroquad draws at once: 10,000 corners and 5,000 indices.
        if self.indices.len() > 4800 {
            self.draw();
        }
        let [a, b, c, d] = [0, 1, 2, 3].map(|k| self.corner(corners[k], colours[k]));
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// The part of a disc `radii` wide and high round `at` from the angle
    /// `from` to `to`, `sides` straight edges round it.
    fn round(&mut self, at: Vec2, radii: Vec2, (from, to): (f32, f32), sides: u16, colour: Color) {
        if self.indices.len() + 3 * usize::from(sides) > 4800 {
            self.draw();
        }
        let middle = self.corner(at, colour);
        for side in 0..=sides {
            let angle = from + (to - from) * f32::from(side) / f32::from(sides);
            let corner = at + vec2(angle.cos() * radii.x, angle.sin() * radii.y);
            let corner = self.corner(corner, colour);
            if side > 0 {
                self.indices.extend([middle, corner - 1, corner]);
            }
        }
    }

    /// A line `wide` across from `from` to `to`.
    fn line(&mut self, from: Vec2, to: Vec2, wide: f32, colours: [Color; 2]) {
        let side = (to - from).normalize_or_zero().perp() * wide * 0.5;
        let [a, b] = colours;
        self.four(
            [from + side, to + side, to - side, from - side],
            [a, b, b, a],
        );
    }

    fn draw(&mut self) {
        if !self.indices.is_empty() {
            draw_mesh(&Mesh {
                vertices: std::mem::take(&mut self.vertices),
                indices: std::mem::take(&mut self.indices),
                texture: None,
            });
        }
    }
}

/// A band `tall` high under the line between the two `ends`, going over from
/// one colour to the other along it.
pub fn draw_fading(ends: [Vec2; 2], tall: f32, colours: [Color; 2]) {
    let mut shapes = Shapes::default();
    let down = vec2(0.0, tall);
    let ([a, b], [from, to]) = (ends, colours);
    shapes.four([a, b, b + down, a + down], [from, to, to, from]);
    shapes.draw();
}

/// Where the hall is drawn: its places as the camera sees them, through the
/// view the fighters are drawn with.
struct Sight {
    view: rp::View,
    floor: f64,
    /// Where the camera's eye looks straight at, on the screen.
    vanishes: rp::Vec2,
    width: f64,
}

impl Sight {
    /// The hall through `view`, over a floor at `floor` in the world, in a
    /// window `width` wide.
    fn new(floor: f64, view: rp::View, camera: &Camera, width: f32) -> Sight {
        let height = rp::world_frame().height;
        Sight {
            view,
            floor,
            vanishes: view.to_screen(rp::Vec2 {
                x: SCENARIO_WIDTH * 0.5 + camera.middle * height,
                y: floor - EYE.1 * height,
            }),
            width: f64::from(width),
        }
    }

    /// How much smaller what stands `deep` behind the fighters is drawn than
    /// they are.
    fn shrinks(deep: f64) -> f64 {
        EYE.0 / (EYE.0 + deep)
    }

    /// The place `across` from the ring's middle, `up` over the canvas, and
    /// `deep` behind the fighters, all in body heights, on the screen.
    fn at(&self, across: f64, up: f64, deep: f64) -> Vec2 {
        let height = rp::world_frame().height;
        let flat = self.view.to_screen(rp::Vec2 {
            x: SCENARIO_WIDTH * 0.5 + across * height,
            y: self.floor - up * height,
        });
        let shrinks = Sight::shrinks(deep);
        vec2(
            (self.vanishes.x + (flat.x - self.vanishes.x) * shrinks) as f32,
            (self.vanishes.y + (flat.y - self.vanishes.y) * shrinks) as f32,
        )
    }

    /// `length` body heights as long as they are `deep` behind the fighters,
    /// in pixels.
    fn long(&self, length: f64, deep: f64) -> f32 {
        (length * rp::world_frame().height * self.view.scale * Sight::shrinks(deep)) as f32
    }

    /// The places across the ring at the window's two sides, `deep` behind
    /// the fighters.
    fn sides(&self, deep: f64) -> (f64, f64) {
        let one = f64::from(self.long(1.0, deep));
        let middle = f64::from(self.at(0.0, 0.0, deep).x);
        (-middle / one, (self.width - middle) / one)
    }

    /// The seats of a row `deep` behind the fighters that the window shows,
    /// counted from the ring's middle.
    fn seats(&self, deep: f64) -> std::ops::RangeInclusive<i64> {
        let (from, to) = self.sides(deep);
        let first = (from / SEAT - 1.0).floor().max(-SEATS_A_SIDE);
        let last = (to / SEAT + 1.0).ceil().min(SEATS_A_SIDE);
        first as i64..=last as i64
    }
}

impl Arena {
    /// Lets `seconds` of the player's time pass, `showing` the hit being shown.
    pub fn pass(&mut self, seconds: f64, showing: Option<Kind>) {
        self.clock += seconds;
        self.excited *= (-seconds / SETTLES_SECONDS).exp();
        let big = |kind: Option<Kind>| kind.filter(|kind| *kind != Kind::Touch);
        if big(showing).is_some() && big(showing) != big(self.was) {
            self.excited = 1.0;
            self.jumped = self.clock;
        }
        self.was = showing;
    }

    /// Draws the hall behind the fighters, over the whole window.
    pub fn draw(&self, world: &rp::World, view: rp::View, camera: &Camera, (w, h): (f32, f32)) {
        let sight = Sight::new(world.floor_y(), view, camera, w);
        clear_background(rgb(HALL[0]));
        let mut shapes = Shapes::default();
        self.draw_dark(&mut shapes, &sight, (w, h));
        for row in (0..ROWS).rev() {
            self.draw_row(&mut shapes, &sight, row);
        }
        self.draw_flashes(&mut shapes, &sight);
        draw_lamps(&mut shapes, &sight, h);
        draw_canvas(&mut shapes, &sight, (w, h));
        draw_ropes(&mut shapes, &sight);
        shapes.draw();
    }

    /// The hall's dark, lighter down behind the ropes, where the lamps' light
    /// reaches.
    fn draw_dark(&self, shapes: &mut Shapes, sight: &Sight, (w, h): (f32, f32)) {
        let low = sight.at(0.0, 0.0, ROPES_DEEP).y;
        let high = low - sight.long(1.6, 0.0);
        let [top, near] = HALL.map(rgb);
        shapes.four(
            [vec2(0.0, high), vec2(w, high), vec2(w, low), vec2(0.0, low)],
            [top, top, near, near],
        );
        shapes.four(
            [vec2(0.0, low), vec2(w, low), vec2(w, h), vec2(0.0, h)],
            [near; 4],
        );
    }

    /// One row of the crowd: a head and shoulders for each seat, no two alike,
    /// darker the farther back, some with their arms up while it is excited.
    fn draw_row(&self, shapes: &mut Shapes, sight: &Sight, row: usize) {
        let back = row as f64;
        let deep = FIRST_ROW.0 + EACH_ROW.0 * back;
        let up = FIRST_ROW.1 + EACH_ROW.1 * back;
        let head = f64::from(sight.long(0.062, deep));
        let far = back / ROWS as f64;
        let hall = mixed(rgb(HALL[1]), rgb(HALL[0]), 0.25 + 0.6 * far);
        let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
        for seat in sight.seats(deep) {
            let who = seat * 64 + row as i64;
            if drawn(who, 1) < 0.06 {
                continue; // An empty seat.
            }
            let across = (seat as f64 + shift + 0.3 * (drawn(who, 2) - 0.5)) * SEAT;
            // They sway a little always, and jump up when it is exciting,
            // each in a time of their own.
            let time = self.clock * (1.1 + 0.8 * drawn(who, 3)) + 7.0 * drawn(who, 4);
            let sway = 0.006 * time.sin();
            let jump = (self.clock * (7.5 + 3.0 * drawn(who, 5)) + 6.0 * drawn(who, 6)).sin();
            let rises = self.excited * (0.035 + 0.035 * jump.max(0.0)) * (0.4 + drawn(who, 7));
            let at = sight.at(
                across + sway,
                up + 0.05 * (drawn(who, 8) - 0.5) + rises,
                deep,
            );
            let shade =
                |least: f64, most: f64, what: u64| least + (most - least) * drawn(who, what);
            let clothes = [
                rgb(dark(66, 60, 84)),
                rgb(dark(58, 66, 90)),
                rgb(dark(84, 58, 62)),
                rgb(dark(76, 74, 80)),
            ][(drawn(who, 9) * 4.0) as usize % 4];
            let skin = mixed(
                rgb(dark(104, 80, 72)),
                rgb(dark(62, 46, 44)),
                drawn(who, 10),
            );
            let fades = 0.48 + 0.42 * far;
            let clothes = mixed(clothes, hall, fades + shade(0.0, 0.15, 11));
            let skin = mixed(skin, hall, fades);
            let hair = mixed(rgb(dark(30, 24, 30)), hall, fades);
            let r = head as f32 * shade(0.92, 1.08, 12) as f32;
            let half_round = (std::f32::consts::PI, std::f32::consts::TAU);
            let full = (0.0, std::f32::consts::TAU);
            if self.excited > 0.15 && drawn(who, 13) < 0.35 {
                // Arms up, waving.
                let wave = (0.35 * jump) as f32 * r;
                for side in [-1.0_f32, 1.0] {
                    let shoulder = at + vec2(side * r * 1.7, r * 1.9);
                    let hand = at + vec2(side * r * 2.1 + wave, -r * 2.2 * self.excited as f32);
                    shapes.line(shoulder, hand, r * 0.75, [clothes, skin]);
                }
            }
            let shoulders = at + vec2(0.0, r * 3.1);
            shapes.round(shoulders, vec2(r * 2.35, r * 2.1), half_round, 8, clothes);
            shapes.four(
                [
                    shoulders + vec2(-r * 2.35, -0.5),
                    shoulders + vec2(r * 2.35, -0.5),
                    shoulders + vec2(r * 2.35, r * 4.0),
                    shoulders + vec2(-r * 2.35, r * 4.0),
                ],
                [clothes, clothes, hall, hall],
            );
            shapes.round(at, vec2(r * 0.92, r * 1.12), full, 10, skin);
            if drawn(who, 14) > 0.16 {
                shapes.round(
                    at - vec2(0.0, r * 0.12),
                    vec2(r, r * 1.14),
                    half_round,
                    7,
                    hair,
                );
            }
        }
    }

    /// The crowd's cameras flash for a second and a half after a hard hit.
    fn draw_flashes(&self, shapes: &mut Shapes, sight: &Sight) {
        let since = self.clock - self.jumped;
        if self.jumped <= 0.0 || since > 1.6 {
            return;
        }
        const FLASHES: i64 = 26;
        const LASTS: f64 = 0.10;
        let round = (self.jumped * 1000.0) as i64;
        for flash in 0..FLASHES {
            let who = round * 97 + flash;
            let begins = 1.45 * drawn(who, 21);
            let age = (since - begins) / LASTS;
            if !(0.0..1.0).contains(&age) {
                continue;
            }
            let back = (drawn(who, 22) * ROWS as f64).floor();
            let deep = FIRST_ROW.0 + EACH_ROW.0 * back;
            let (from, to) = sight.sides(deep);
            let at = sight.at(
                from + (to - from) * drawn(who, 23),
                FIRST_ROW.1 + EACH_ROW.1 * back - 0.05,
                deep,
            );
            let bright = (1.0 - age) as f32;
            let r = sight.long(0.05, deep);
            let clear = Color::new(0.9, 0.95, 1.0, 0.0);
            let glow = Color::new(0.9, 0.95, 1.0, 0.35 * bright);
            // A soft glow round a small bright star.
            const ROUND: u16 = 12;
            let middle = shapes.corner(at, glow);
            for k in 0..=ROUND {
                let angle = std::f32::consts::TAU * f32::from(k) / f32::from(ROUND);
                let corner = at + vec2(angle.cos(), angle.sin()) * r * 2.6;
                let corner = shapes.corner(corner, clear);
                if k > 0 {
                    shapes.indices.extend([middle, corner - 1, corner]);
                }
            }
            // The star itself shrinks rather than fades: faded, it was a grey dot.
            let star = r * 0.42 * bright.sqrt();
            let white = Color::new(1.0, 1.0, 1.0, 1.0);
            shapes.round(
                at,
                vec2(star, star),
                (0.0, std::f32::consts::TAU),
                12,
                white,
            );
        }
    }
}

/// The lamps over the ring, whose light falls on the canvas in soft cones.
fn draw_lamps(shapes: &mut Shapes, sight: &Sight, h: f32) {
    let deep = 0.4;
    let light = |alpha: f32| Color::new(0.80, 0.86, 1.0, alpha);
    for across in [-1.05, -0.35, 0.35, 1.05] {
        let lamp = sight.at(across, 2.05, deep);
        let foot = sight.at(across * 0.9, 0.0, deep).y.min(h);
        let (narrow, wide) = (sight.long(0.05, deep), sight.long(0.62, deep));
        // Brightest down the cone's middle, nothing at its sides.
        for side in [-1.0_f32, 1.0] {
            shapes.four(
                [
                    lamp,
                    lamp + vec2(side * narrow, 0.0),
                    vec2(lamp.x + side * wide, foot),
                    vec2(lamp.x, foot),
                ],
                [light(0.15), light(0.0), light(0.0), light(0.035)],
            );
        }
        let r = sight.long(0.035, deep);
        shapes.round(
            lamp,
            vec2(r * 2.0, r * 0.7),
            (0.0, std::f32::consts::TAU),
            12,
            Color::new(0.93, 0.95, 1.0, 0.85),
        );
    }
}

/// The canvas: lit under the lamps in the ring's middle and dark away from
/// them, from its far edge behind the ropes to the window's lower edge, with
/// the ring's name for its middle and the shade the ropes' side leaves.
fn draw_canvas(shapes: &mut Shapes, sight: &Sight, (w, h): (f32, f32)) {
    let [lit, unlit] = CANVAS.map(rgb);
    let far = ROPES_DEEP + 0.12;
    // How far before the fighters the window's lower edge cuts the canvas.
    let near = -1.6;
    const COLUMNS: usize = 24;
    const LINES: usize = 7;
    let shade = |across: f64, deep: f64| {
        let off = (across / 1.35).powi(2) + ((deep - 0.1) / 1.9).powi(2);
        mixed(lit, unlit, (0.9 * off).min(1.0))
    };
    for line in 0..LINES {
        let deep = |line: usize| far + (near - far) * line as f64 / LINES as f64;
        let (back, front) = (deep(line), deep(line + 1));
        if sight.at(0.0, 0.0, back).y > h {
            break;
        }
        for column in 0..COLUMNS {
            let side = |column: usize, deep: f64| {
                let (from, to) = sight.sides(deep);
                from + (to - from) * column as f64 / COLUMNS as f64
            };
            let corners = [
                (side(column, back), back),
                (side(column + 1, back), back),
                (side(column + 1, front), front),
                (side(column, front), front),
            ];
            shapes.four(
                corners.map(|(across, deep)| sight.at(across, 0.0, deep)),
                corners.map(|(across, deep)| shade(across, deep)),
            );
        }
    }
    // The apron's edge behind the ropes.
    let edge = sight.at(0.0, 0.0, far).y;
    let band = sight.long(0.02, far);
    let rim = mixed(lit, unlit, 0.55);
    shapes.four(
        [
            vec2(0.0, edge - band),
            vec2(w, edge - band),
            vec2(w, edge),
            vec2(0.0, edge),
        ],
        [rim; 4],
    );
}

/// The far ropes between their two posts, and the side ropes coming from the
/// posts toward the camera.
fn draw_ropes(shapes: &mut Shapes, sight: &Sight) {
    let thick = sight.long(ROPE_THICK, ROPES_DEEP).max(1.5);
    for (rope, &up) in ROPES.iter().enumerate() {
        let colour = rgb(ROPE_COLOURS[rope]);
        let shadow = mixed(colour, rgb(HALL[0]), 0.6);
        let ends = [-CORNER, CORNER].map(|across| sight.at(across, up, ROPES_DEEP));
        let below = vec2(0.0, thick * 0.45);
        shapes.line(ends[0] + below, ends[1] + below, thick, [shadow; 2]);
        shapes.line(ends[0], ends[1], thick * 0.8, [colour; 2]);
        // The side ropes, darker as they come out of the light.
        for (side, end) in [-CORNER, CORNER].into_iter().zip(ends) {
            let front = sight.at(side, up, -1.2);
            let wide = thick * 1.3;
            shapes.line(end, front, wide, [shadow, mixed(shadow, rgb(HALL[0]), 0.5)]);
        }
    }
    for (corner, across) in [-CORNER, CORNER].into_iter().enumerate() {
        let (foot, top) = (
            sight.at(across, 0.0, ROPES_DEEP),
            sight.at(across, POST.1, ROPES_DEEP),
        );
        let wide = sight.long(POST.0, ROPES_DEEP);
        let post = rgb(dark(70, 70, 78));
        shapes.line(foot, top, wide, [post; 2]);
        // Its pad, in the colour of the fighter whose corner it is.
        let pad = rgb(PADS[corner]);
        let (low, high) = (
            sight.at(across, 0.20, ROPES_DEEP),
            sight.at(across, 0.83, ROPES_DEEP),
        );
        shapes.line(low, high, wide * 2.0, [mixed(pad, BLACK, 0.35), pad]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{LEAST_HALF, MOST_HALF};
    use crate::hud::Layout;

    /// However low, narrow, or wide a window is, it draws at most a few
    /// hundred of a row's seats, wherever the camera is and pushed in or not:
    /// what a picture draws, the game keeps the memory for as long as the page
    /// is open. A phone's window and a PC's show no row's end.
    #[test]
    fn no_window_draws_more_than_a_few_hundred_seats_of_a_row() {
        const MOST: usize = 300;
        let floor = rp::world_frame().origin.y + rp::world_frame().height;
        let most_of_a_row = |width: f32, height: f32, touch: bool| {
            let layout = Layout::without_buttons(width, height, touch);
            let mut most = 0;
            for middle in [-1.0, 0.0, 0.4] {
                for (half, near) in [(LEAST_HALF, 1.0), (0.62, 0.0), (MOST_HALF, 0.0)] {
                    for push in [0.0, 1.0] {
                        let camera = Camera {
                            middle,
                            half,
                            near,
                            push,
                            ..Camera::default()
                        };
                        let sight = Sight::new(floor, layout.view(&camera), &camera, width);
                        for row in 0..ROWS {
                            let seats = sight.seats(FIRST_ROW.0 + EACH_ROW.0 * row as f64);
                            most = most.max(seats.count());
                        }
                    }
                }
            }
            most
        };
        for touch in [false, true] {
            for width in [1.0, 24.0, 100.0, 320.0, 419.0, 568.0, 812.0, 1280.0, 7680.0] {
                for height in (0..400).chain((400..2400).step_by(50)) {
                    let seats = most_of_a_row(width, height as f32, touch);
                    assert!(
                        seats <= MOST,
                        "{width}x{height}, touch {touch}: {seats} seats of a row"
                    );
                }
            }
        }
        for (width, height, touch) in [
            (568.0, 232.0, true),
            (844.0, 390.0, true),
            (390.0, 844.0, true),
            (1920.0, 945.0, false),
            (3440.0, 1440.0, false),
        ] {
            let seats = most_of_a_row(width, height, touch);
            assert!(
                (seats as f64) < SEATS_A_SIDE,
                "{width}x{height}: {seats} seats, near the end of a row"
            );
        }
    }
}
