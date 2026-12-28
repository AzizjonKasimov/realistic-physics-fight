//! The screen around the fighters: the game's name and version and its few
//! buttons along the top, the opponent's level among them, the round and its
//! clock with each fighter's clean punches between them, a tag over each
//! fighter saying who plays it, and the left fighter's moves as buttons along
//! the bottom, sized for fingers on a touch screen: its steps at the left,
//! under a left thumb, and its jab and its cross at the right, under a right
//! thumb. Each button shows the key that makes its move, or once the player
//! uses a game controller the controller's own button (`glyphs.rs`). A second
//! player's keys are written between them. Between rounds a card gives the
//! score, and once the fight is over a card says how it ended and who won,
//! with a button to fight again and one to keep fighting. The fighters are
//! drawn by the engine (`rp::draw`), as large as the camera has them
//! (`camera.rs`): on a wide window down to its lower edge, between their
//! buttons at its two sides, and on a phone held upright, whose buttons fill
//! its width, above them. A low window, as a small phone's held sideways, has
//! no room for either: there the buttons are round and let the fight behind
//! them show, and the tags and the referee's count stand at the window's
//! sides, so that the fighters get nearly all of its height (`Stand`).

use std::sync::atomic::{AtomicU32, Ordering};

use macroquad::prelude::*;
use realistic_physics as rp;
use rp::draw::{with_alpha, Palette};
use rp::scenarios::SCENARIO_WIDTH;

use crate::bout::{self, Count, Outcome, Stage};
use crate::camera::{Camera, NEAREST};
use crate::controls::{Act, Button};
use crate::game::{version_label, Game, LEFT, RIGHT};
use crate::glyphs::{self, Face, Glyph, Way};
use crate::opponent::Level;
use crate::pads::PadKind;

/// Each fighter's colour on the screen, on its tag and its bar, its count,
/// and the buttons of its punches: a light shade of its clothes' (the
/// engine's `draw/clothes.rs`), blue for the left one, which the player
/// plays, and red for the right one.
const FIGHTERS: [Color; 2] = [
    Color::new(0.45, 0.68, 0.98, 0.96),
    Color::new(0.94, 0.45, 0.39, 0.96),
];

/// Room kept round the edges of the window and between the rows and the
/// fighters, in screen pixels.
const MARGIN: f32 = 10.0;
/// The height of the buttons along the top.
const CHIP_HEIGHT: f32 = 30.0;
/// The height of the fighter's buttons, for a mouse and for fingers.
const MOVE_HEIGHT: [f32; 2] = [106.0, 114.0];
/// The room between two of the fighter's buttons.
const BUTTON_GAP: f32 = 6.0;
/// The least room left beside the fighters at each side of the window.
const FIGHTER_SIDE_MARGIN: f64 = 12.0;
/// How much of the window's width between the fighter's two groups of buttons
/// leaves the fighters room to stand there, down at the window's lower edge.
const OPEN_BETWEEN: f32 = 0.38;
/// How far above that edge they stand, as a share of the window's height.
const FLOOR_SHOWN: f32 = 0.035;
/// The least of a window's height that has to be left over the fighter's
/// buttons for the fighters to stand there. Where less is, and the buttons
/// leave no room between them either, the window is low.
const LEAST_OVER: f32 = 0.5;
/// How far down a window the fighters' heads begin at most, as a share of its
/// height: in one hardly higher than the top row they stand behind the row
/// rather than get no height at all.
const LOWEST_HEADS: f32 = 0.36;
/// A low window's round buttons: how large they are across as a share of the
/// window's height, and at most of its width; and the least and the most in
/// pixels. The least is over the 44 a finger needs, and on the smallest phones
/// they are 60: the 9.6 mm a thumb needs to hit targets one after another as
/// well as larger ones (Parhi, Karlson and Bederson, 2006).
const ROUND_SHARE: (f32, f32) = (0.26, 0.15);
const ROUND_ACROSS: (f32, f32) = (52.0, 84.0);
/// The room between two of them and at the window's sides, and over the
/// window's lower edge.
const ROUND_GAP_BESIDE: f32 = 14.0;
const ROUND_GAP_UNDER: f32 = 10.0;
/// How opaque a round button's back and its rim are.
const ROUND_BACK: f32 = 0.36;
const ROUND_RIM: f32 = 0.80;
/// How much larger the camera's push on a hard hit draws the fighters, and
/// how far down the window it holds the struck head.
const PUSHED: f64 = 1.75;
/// The least the push leaves showing each side of the window's middle, in body
/// heights.
const PUSHED_HALF: f64 = 0.27;
const PUSHED_DOWN: f64 = 0.40;
/// Windows narrower than this get the buttons' short labels.
const NARROW_WIDTH: f32 = 760.0;
/// The room round a card's lines at its sides, and above and under them.
const CARD_PAD: Vec2 = vec2(26.0, 12.0);
/// The card that ends a fight: how wide it is where the window has room for
/// it, the sizes of its three lines (how the fight ended, who won, and by
/// what), and its two buttons, as tall as a finger needs (44 px, Apple's
/// least for a touch target), with the room over them.
const ENDING_WIDTH: f32 = 360.0;
const ENDING_TEXT: [f32; 3] = [34.0, 18.0, 16.0];
/// In a low window its first two lines are one, so that it leaves the faces
/// free, or a fighter on the floor; and the least it is wide there.
const LOW_ENDING_TEXT: [f32; 2] = [18.0, 15.0];
const LOW_ENDING_WIDTH: f32 = 246.0;
/// The referee's count in a low window (`Spot::Side`): the sizes of its lines
/// (the count, who is down, and which knockdown it is), and the least it is
/// wide, so that it stays as it is while they change.
const LOW_COUNT_TEXT: [f32; 3] = [28.0, 15.0, 13.0];
const LOW_COUNT_WIDTH: f32 = 132.0;
const CHOICE_HEIGHT: f32 = 44.0;
const CHOICE_GAP: f32 = 12.0;
/// The ink of the words on a button filled with the accent colour.
const ON_ACCENT: Color = Color::new(0.10, 0.07, 0.02, 1.0);
/// Every size the HUD writes text at.
pub const TEXT_SIZES: [f32; 10] = [13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 20.0, 28.0, 34.0, 52.0];

/// Where a row under the top row begins.
const SECOND_ROW: f32 = MARGIN + CHIP_HEIGHT + 6.0;

/// Two lines of a window `height` tall: under the top row of buttons, which
/// the fighters' heads stay under, and over the fighter's buttons.
fn fighters_between(height: f32, touch: bool) -> (f32, f32) {
    (
        MARGIN + CHIP_HEIGHT + MARGIN + 34.0,
        height - MARGIN - MOVE_HEIGHT[usize::from(touch)] - MARGIN,
    )
}

/// Where the fighters stand in a window, and their buttons.
struct Stand {
    /// The window is low (`LEAST_OVER`).
    low: bool,
    /// The lines `Layout` has.
    top: f32,
    bottom: f32,
    floor: f32,
    /// The room between the fighter's two groups of buttons, from where to
    /// where, if the fighters stand there.
    between: Option<(f32, f32)>,
    buttons: Vec<(Button, Rect)>,
}

impl Stand {
    /// Where the fighters stand in a window `width` by `height`: down at its
    /// lower edge where their buttons leave room between them; otherwise over
    /// the buttons, as on a phone held upright; and in a low window, which has
    /// room for neither, down at its lower edge too, behind smaller buttons
    /// that let them show.
    ///
    /// Until v0.27 they stood over the buttons there as well, in what was left
    /// of the height: 62 pixels on a phone of 640 by 280, and none at all under
    /// 218. Every phone less than 813 pixels long had that: the two such sizes
    /// among the six most common, 360 by 800 and 360 by 780, are 12 of 100
    /// phones (StatCounter, November 2026).
    fn new(width: f32, height: f32, touch: bool) -> Stand {
        let (top, bottom) = fighters_between(height, touch);
        let buttons = fighter_buttons(width, bottom, touch);
        let edge = height * (1.0 - FLOOR_SHOWN);
        let between = between_buttons(width, &buttons);
        let open = between.1 - between.0 >= OPEN_BETWEEN * width;
        let low = !open && bottom - top < LEAST_OVER * height;
        let highest = LOWEST_HEADS * height;
        if low {
            let buttons = round_buttons(width, height);
            return Stand {
                low,
                top: SECOND_ROW.min(highest),
                bottom: height - round_across(width, height) - 2.0 * ROUND_GAP_UNDER,
                floor: edge,
                between: Some(between_buttons(width, &buttons)),
                buttons,
            };
        }
        Stand {
            low,
            top: top.min(highest),
            bottom,
            floor: if open { edge } else { bottom },
            between: open.then_some(between),
            buttons,
        }
    }
}

/// From where to where the fighter's two groups of buttons, among `buttons`,
/// leave the middle of a window `width` wide free.
fn between_buttons(width: f32, buttons: &[(Button, Rect)]) -> (f32, f32) {
    let middle = width * 0.5;
    let moves = buttons
        .iter()
        .filter(|(button, _)| matches!(button, Button::Act(..)))
        .map(|(_, rect)| rect);
    let left = moves.clone().filter(|rect| rect.right() <= middle);
    let right = moves.filter(|rect| rect.x >= middle);
    (
        left.map(|rect| rect.right()).fold(0.0, f32::max),
        right.map(|rect| rect.x).fold(width, f32::min),
    )
}

/// Whose buttons the screen shows: the kind of game controller the left
/// fighter's player uses, if they use one, on its buttons and in its texts;
/// and the kind of any controller connected, for the second player's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prompts {
    pub left: Option<PadKind>,
    pub connected: Option<PadKind>,
}

/// Where everything around the fighters sits in a window.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    /// The fighters' heads stay under this line.
    pub top: f32,
    /// The fighter's buttons lie under this line.
    pub bottom: f32,
    /// The fighters stand on this line, or under it while the camera is near
    /// them.
    pub floor: f32,
    /// Each button and where it is.
    pub buttons: Vec<(Button, Rect)>,
    /// The buttons are sized for fingers and show no keys.
    pub touch: bool,
    /// The window is too narrow for the buttons' longer labels.
    pub narrow: bool,
    /// The window is low: the fighter's buttons are round and let the fight
    /// behind them show, and the tags stand at the window's sides (`Stand`).
    pub low: bool,
    /// The room between the fighter's two groups of buttons (`open_between`).
    between: Option<(f32, f32)>,
    pub prompts: Prompts,
}

impl Layout {
    /// The layout of a window `width` by `height`, with a Sandbox button
    /// where there is a sandbox to go back to, showing `prompts`' buttons.
    pub fn new(width: f32, height: f32, touch: bool, sandbox: bool, prompts: Prompts) -> Layout {
        let narrow = width < NARROW_WIDTH;
        let mut buttons = Vec::new();
        // Along the top, right to left.
        let mut x = width - MARGIN;
        let top = [
            (Button::Sandbox, sandbox),
            (Button::Sound, true),
            (Button::Restart, true),
            (Button::Pause, true),
            (Button::Level, true),
        ];
        for (button, shown) in top {
            if !shown {
                continue;
            }
            // The level's chip as wide as its longest name, so it does not
            // move the others as it changes.
            let w = chip_width(&top_label(
                button,
                narrow,
                touch,
                false,
                false,
                Level::Normal,
                prompts.left,
            ));
            x -= w;
            buttons.push((button, Rect::new(x, MARGIN, w, CHIP_HEIGHT)));
            x -= 6.0;
        }
        let mut layout = Layout::of_moves(width, height, touch);
        buttons.append(&mut layout.buttons);
        Layout {
            buttons,
            narrow,
            prompts,
            ..layout
        }
    }

    /// The layout with only the fighter's own buttons.
    fn of_moves(width: f32, height: f32, touch: bool) -> Layout {
        let stand = Stand::new(width, height, touch);
        Layout {
            width,
            height,
            top: stand.top,
            bottom: stand.bottom,
            floor: stand.floor,
            buttons: stand.buttons,
            touch,
            narrow: width < NARROW_WIDTH,
            low: stand.low,
            between: stand.between,
            prompts: Prompts::default(),
        }
    }

    /// The layout of a window without the buttons along its top, which need
    /// the window to measure their labels: for tests of where the fighters
    /// and their buttons stand.
    #[cfg(test)]
    pub fn without_buttons(width: f32, height: f32, touch: bool) -> Layout {
        Layout::of_moves(width, height, touch)
    }

    /// The same layout with the two buttons of the card that ends a fight as
    /// `outcome`, while it stands.
    pub fn with_choices(self, outcome: Outcome) -> Layout {
        let under = under_the_round(&self);
        self.with_choices_under(under, outcome)
    }

    /// `with_choices` for a card that stands no higher than `under`. A button
    /// the card lies over is gone while it stands, or it would take the card's
    /// finger.
    fn with_choices_under(mut self, under: f32, outcome: Outcome) -> Layout {
        let (card, choices) = self.ending(under, outcome);
        self.buttons.retain(|(_, rect)| !rect.overlaps(&card));
        self.buttons.extend(choices);
        self
    }

    /// The room between the fighter's two groups of buttons, from where to
    /// where, if the fighters stand there, down at the window's lower edge.
    fn open_between(&self) -> Option<(f32, f32)> {
        self.between.filter(|_| self.floor > self.bottom)
    }

    /// Where the card that ends a fight as `outcome` stands, and its two
    /// buttons: after a decision, with both fighters on their feet, over
    /// their legs between the fighter's buttons where there is room, clear of
    /// their faces, and otherwise under the line `under`, clear of one lying
    /// on the floor; in a low window no wider than between the buttons either
    /// way. It stands in one place however the camera follows the
    /// fighters meanwhile: a button that moved would be missed.
    fn ending(&self, under: f32, outcome: Outcome) -> (Rect, [(Button, Rect); 2]) {
        let text = if self.low {
            &LOW_ENDING_TEXT[..]
        } else {
            &ENDING_TEXT[..]
        };
        let tall = 2.0 * CARD_PAD.y + lines_tall(text) + CHOICE_GAP + CHOICE_HEIGHT;
        let standing = matches!(outcome, Outcome::Decision { .. });
        let between = self.open_between();
        let room = match between.filter(|_| standing || self.low) {
            Some((from, to)) if self.low => (to - from - 2.0 * BUTTON_GAP).max(LOW_ENDING_WIDTH),
            Some((from, to)) => to - from - 2.0 * BUTTON_GAP,
            None => self.width - 2.0 * MARGIN,
        };
        let wide = ENDING_WIDTH.min(room);
        let y = if standing && between.is_some() {
            self.height - MARGIN - tall
        } else {
            under
        };
        let card = Rect::new((self.width - wide) * 0.5, y, wide, tall);
        let each = (wide - 2.0 * CARD_PAD.y - BUTTON_GAP) * 0.5;
        let (left, top) = (
            card.x + CARD_PAD.y,
            card.bottom() - CARD_PAD.y - CHOICE_HEIGHT,
        );
        let choice = |column: f32| {
            let x = left + column * (each + BUTTON_GAP);
            Rect::new(x, top, each, CHOICE_HEIGHT)
        };
        let choices = [
            (Button::Again, choice(0.0)),
            (Button::KeepFighting, choice(1.0)),
        ];
        (card, choices)
    }

    /// The button at screen position `at`, if any.
    pub fn button_at(&self, at: Vec2) -> Option<Button> {
        self.buttons
            .iter()
            .find(|(_, rect)| rect.contains(at))
            .map(|&(button, _)| button)
    }

    /// Where the scenarios' body frame is drawn, but for the push of a hard
    /// hit: the place across the ring `camera` looks at in the window's
    /// middle, and the fighters as large as lets the window show as far each
    /// side of there as `camera` asks. Where the window's height allows no
    /// more than their whole height, they stand on its floor line; and near,
    /// they are drawn up to `NEAREST` times as large as that, their heads
    /// where they were and their feet below it.
    pub fn fighters_frame(&self, camera: &Camera) -> rp::BodyFrame {
        let world = rp::world_frame();
        let width = self.width as f64;
        let room = (width - 2.0 * FIGHTER_SIDE_MARGIN).max(1.0);
        let whole = (self.floor - self.top).max(1.0) as f64;
        let near = 1.0 + (NEAREST - 1.0) * camera.near;
        let height = (whole * near).min(room / (2.0 * camera.half));
        let scale = height / world.height;
        let looks_at = SCENARIO_WIDTH * 0.5 + camera.middle * world.height;
        rp::BodyFrame {
            origin: rp::Vec2 {
                x: width * 0.5 + (world.origin.x - looks_at) * scale,
                y: (self.floor as f64 - height).max(self.top as f64),
            },
            height,
        }
    }

    /// How much larger than in the view `calm` the push on a hard hit draws
    /// the fighters: less on a narrow window, which must still show the whole
    /// struck head beside its middle.
    fn pushed(&self, calm: rp::View) -> f64 {
        let half = 0.5 * self.width as f64 / (calm.scale * rp::world_frame().height);
        PUSHED.min((half / PUSHED_HALF).max(1.0))
    }

    /// How the world is drawn in this window as `camera` has it, pushed in on
    /// a hard hit.
    pub fn view(&self, camera: &Camera) -> rp::View {
        let calm = rp::View::fitting(rp::world_frame(), self.fighters_frame(camera));
        if camera.push <= 0.0 {
            return calm;
        }
        // The struck head moves toward the window's middle as the fighters
        // grow round it.
        let scale = calm.scale * self.pushed(calm).powf(camera.push);
        let from = calm.to_screen(camera.on);
        let to = rp::Vec2 {
            x: self.width as f64 * 0.5,
            y: self.height as f64 * PUSHED_DOWN,
        };
        rp::View {
            scale,
            offset: rp::Vec2 {
                x: from.x + (to.x - from.x) * camera.push - camera.on.x * scale,
                y: from.y + (to.y - from.y) * camera.push - camera.on.y * scale,
            },
        }
    }
}

/// The left fighter's buttons in a window `width` wide, under the line
/// `bottom` the fighters stand on: at the left its step back and its step in,
/// at the right its jab and its cross.
fn fighter_buttons(width: f32, bottom: f32, touch: bool) -> Vec<(Button, Rect)> {
    let each = ((width * 0.5 - MARGIN - BUTTON_GAP - 8.0) / 2.0).clamp(48.0, 118.0);
    let next = each + BUTTON_GAP;
    let button = |act: Act, x: f32| {
        let place = Rect::new(x, bottom + MARGIN, each, MOVE_HEIGHT[usize::from(touch)]);
        (Button::Act(LEFT, act), place)
    };
    let right = width - MARGIN - each;
    vec![
        button(Act::StepOut, MARGIN),
        button(Act::StepIn, MARGIN + next),
        button(Act::Jab, right - next),
        button(Act::Cross, right),
    ]
}

/// How large a low window's round buttons are across.
fn round_across(width: f32, height: f32) -> f32 {
    let (of_height, of_width) = ROUND_SHARE;
    let (least, most) = ROUND_ACROSS;
    (of_height * height)
        .min(of_width * width)
        .clamp(least, most)
}

/// The left fighter's buttons in a low window `width` by `height`, in the
/// order they always stand: round ones in its two lower corners. A finger is
/// taken all round each, to a pixel short of the next one's half of the room
/// between them, and down to the window's edge.
fn round_buttons(width: f32, height: f32) -> Vec<(Button, Rect)> {
    let across = round_across(width, height);
    let next = across + ROUND_GAP_BESIDE;
    let tall = across + 2.0 * ROUND_GAP_UNDER;
    let side = 0.5 * ROUND_GAP_BESIDE;
    let right = width - side - next;
    [
        (Act::StepOut, side),
        (Act::StepIn, side + next),
        (Act::Jab, right - next),
        (Act::Cross, right),
    ]
    .map(|(act, x)| {
        let place = Rect::new(x + 0.5, height - tall, next - 1.0, tall);
        (Button::Act(LEFT, act), place)
    })
    .to_vec()
}

/// The parts of the screen around the fight, each of which a capture can
/// leave out (`--hide`, `capture.rs`), so a film shows the fight with only
/// what it needs: a video's own captions where the buttons along the top
/// would be, or the fighters' stamina bars without the keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    /// The game's name and version, and the engine's, at the top left.
    pub title: bool,
    /// The buttons along the top: the level, pause, restart, sound, and
    /// the sandbox.
    pub chips: bool,
    /// The round, its clock, and each fighter's clean punches.
    pub round: bool,
    /// The tag over each fighter, with its stamina bar.
    pub tags: bool,
    /// The fighter's buttons along the bottom, and the second player's
    /// keys between them.
    pub buttons: bool,
    /// The cards between rounds and at the end, the count, and the pause.
    pub cards: bool,
}

impl Parts {
    /// Everything, as the game draws it.
    pub const ALL: Parts = Parts {
        title: true,
        chips: true,
        round: true,
        tags: true,
        buttons: true,
        cards: true,
    };

    /// The names `hide` knows, `all` besides. Only the capture, which the
    /// browser build has none of, leaves parts out.
    #[cfg(not(target_arch = "wasm32"))]
    pub const NAMES: [&'static str; 6] = ["title", "chips", "round", "tags", "buttons", "cards"];

    /// Leaves out the part called `name`, or every part for `all`; false
    /// for a name it does not know.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn hide(&mut self, name: &str) -> bool {
        let part = match name {
            "all" => {
                *self = Parts {
                    title: false,
                    chips: false,
                    round: false,
                    tags: false,
                    buttons: false,
                    cards: false,
                };
                return true;
            }
            "title" => &mut self.title,
            "chips" => &mut self.chips,
            "round" => &mut self.round,
            "tags" => &mut self.tags,
            "buttons" => &mut self.buttons,
            "cards" => &mut self.cards,
            _ => return false,
        };
        *part = false;
        true
    }
}

/// Draws the fight and everything around it, with the buttons in `held`
/// drawn pressed.
pub fn draw(game: &Game, layout: &Layout, held: &[Button]) {
    draw_parts(game, layout, held, Parts::ALL);
}

/// Draws the fight and the `parts` of the screen around it, with the
/// buttons in `held` drawn pressed.
pub fn draw_parts(game: &Game, layout: &Layout, held: &[Button], parts: Parts) {
    cache_letters();
    let palette = Palette::default();
    let view = layout.view(&game.camera);
    // While the camera is near, the floor lies under the window's edge.
    let floor_y = rp::draw::ground_on_screen(&game.world, view, f32::INFINITY);
    let world_floor_y = view
        .to_world(rp::Vec2 {
            x: 0.0,
            y: floor_y as f64,
        })
        .y as f32;
    let scene = rp::draw::Scene {
        world: &game.world,
        rim: &game.rim,
        palette,
        width: layout.width,
        height: layout.height,
        floor_y,
        world_floor_y,
        anatomy: false,
        debug: false,
        show_tool: false,
        tool_blood: 0.0,
        pressing: false,
    };
    let window = (layout.width, layout.height);
    game.arena.draw(&game.world, view, &game.camera, window);
    set_camera(&rp::draw::WorldCamera::of(view));
    rp::draw::draw_body_layers(&scene);
    rp::draw::draw_effects(&scene);
    set_default_camera();
    // A card between rounds, during a count, or at the end stands where the
    // tags are. A hard hit is seen to its end first, in slow motion, before any
    // card.
    let slowed = game.impact.slowed();
    let count = game.bout.count().filter(|_| !slowed);
    let resting = match game.bout.stage() {
        Stage::Break(round) if !slowed => Some(round),
        _ => None,
    };
    let outcome = game.ended();
    let carded = parts.cards && (resting.is_some() || count.is_some() || outcome.is_some());
    // Nor do the tags stand in a close-up's way.
    if parts.tags && !carded && game.camera.push < 0.2 {
        draw_tags(game, layout, view, &palette);
    }
    if parts.title {
        draw_title(layout, &palette);
    }
    if parts.round {
        draw_round(game, layout, &palette);
    }
    for &(button, rect) in &layout.buttons {
        let shown = match button {
            Button::Act(..) => parts.buttons,
            // Drawn with their card (`draw_ending`).
            Button::Again | Button::KeepFighting => false,
            _ => parts.chips,
        };
        if shown {
            draw_button(game, layout, button, rect, held.contains(&button), &palette);
        }
    }
    // A friend reads their keys while the fight stands still: the rest of the
    // time the fighters' legs are where they are written, and the page's own
    // card lists them too.
    if !layout.touch && parts.buttons && !game.running {
        draw_second_players_keys(layout, &palette);
    }
    if !parts.cards {
        return;
    }
    if let Some(round) = resting {
        draw_break(game, layout, round, &palette);
    }
    if let Some(count) = count {
        draw_count(game, layout, count, &palette);
    }
    draw_introduction(game, layout, &palette);
    if let Some((outcome, since)) = outcome {
        draw_ending(game, layout, outcome, since, held, &palette);
    }
    if !game.running {
        draw_paused(game, layout, &palette);
    }
}

/// How long the opponent's introduction stands as a fight begins, and how long
/// it takes to come and go, in seconds.
const INTRODUCED_SECONDS: f64 = 3.2;
const INTRODUCED_FADE: f64 = 0.35;

/// Who the player is about to fight and what is said of him, across the
/// window as the fight begins. Nobody to introduce where a friend or a phone
/// plays him, nor for the dummy.
fn draw_introduction(game: &Game, layout: &Layout, palette: &Palette) {
    let who = game.who();
    let now = game.elapsed;
    if now >= INTRODUCED_SECONDS
        || who.says.is_empty()
        || game.level() == Level::Dummy
        || game.second_player_plays()
    {
        return;
    }
    let shown = (now / INTRODUCED_FADE).min((INTRODUCED_SECONDS - now) / INTRODUCED_FADE);
    let shown = shown.clamp(0.0, 1.0) as f32;
    let (name_size, says_size) = if layout.narrow {
        (34.0, 15.0)
    } else {
        (52.0, 20.0)
    };
    let tall = name_size + says_size + 34.0;
    // Under the round's chip on a phone held upright, where there is room over
    // the fighters' heads, and otherwise between the fighter's buttons, over
    // his and the other's feet.
    let above = layout.fighters_frame(&Camera::whole_ring()).origin.y as f32 - layout.top;
    let y = if above >= tall {
        under_the_round(layout) + 14.0
    } else {
        layout.height - tall - MARGIN
    };
    let back = with_alpha(palette.hud_back, 0.82 * shown);
    let clear = with_alpha(palette.hud_back, 0.0);
    // A band that fades out toward the window's sides, or in a low window
    // toward the buttons.
    let middle = layout.width * 0.5;
    let wide = match layout.open_between().filter(|_| layout.low) {
        Some((from, to)) => 0.5 * (to - from),
        None => (layout.width * 0.5).min(420.0),
    };
    for (from, to) in [(middle - wide, middle), (middle + wide, middle)] {
        crate::arena::draw_fading([vec2(from, y), vec2(to, y)], tall, [clear, back]);
    }
    let colour = colour_of(game, RIGHT);
    let mut baseline = y + 12.0 + name_size * 0.8;
    for (text, size, ink) in [
        (who.name, name_size, colour),
        (who.says, says_size, palette.hud_text),
    ] {
        let wide = measure_text(text, None, size as u16, 1.0).width;
        draw_text(
            text,
            middle - wide * 0.5,
            baseline,
            size,
            with_alpha(ink, shown * ink.a),
        );
        baseline += says_size + 14.0;
    }
}

/// The colour `fighter` has on the screen: a light shade of his clothes'.
fn colour_of(game: &Game, fighter: usize) -> Color {
    if fighter == LEFT {
        return FIGHTERS[LEFT];
    }
    let [_, (r, g, b)] = game.right_kit().cloth;
    with_alpha(
        rp::draw::mix(Color::from_rgba(r, g, b, 255), WHITE, 0.16),
        0.96,
    )
}

/// How long the card that ends a fight takes to show, in seconds.
const ENDING_FADE_SECONDS: f64 = 0.25;

/// Who plays the right fighter, as the screen names it: a phone's player by
/// the name typed on the phone.
fn right_fighter(game: &Game) -> &str {
    if let Some(name) = game.phone_name(RIGHT) {
        name
    } else if game.second_player_plays() {
        "PLAYER 2"
    } else if game.level() == Level::Dummy {
        "DUMMY"
    } else {
        game.who().name
    }
}

/// The card that ends a fight: KNOCKOUT for a fighter still down at ten,
/// STOPPED after a third knockdown, with who won and in which round, or
/// after the last round the DECISION on clean punches; and its two buttons,
/// those in `held` drawn pressed.
fn draw_ending(
    game: &Game,
    layout: &Layout,
    outcome: Outcome,
    since: f64,
    held: &[Button],
    palette: &Palette,
) {
    let shown = (since / ENDING_FADE_SECONDS).min(1.0) as f32;
    let [yours, theirs] = game.bout.clean();
    let winner = |fighter: Option<usize>| match fighter {
        Some(LEFT) => game
            .phone_name(LEFT)
            .map_or_else(|| "YOU WIN".to_string(), |name| format!("{name} WINS")),
        Some(_) => format!("{} WINS", right_fighter(game)),
        None => "A DRAW".to_string(),
    };
    let (title, result, detail) = match outcome {
        Outcome::KnockedOut { down, round } => (
            "KNOCKOUT",
            winner(Some(1 - down)),
            format!("counted out in round {round}"),
        ),
        Outcome::Stopped { down, round } => (
            "STOPPED",
            winner(Some(1 - down)),
            format!("three knockdowns, in round {round}"),
        ),
        Outcome::Decision { winner: fighter } => {
            let (most, least) = (yours.max(theirs), yours.min(theirs));
            let punches = if most == 1 { "punch" } else { "punches" };
            let detail = if fighter.is_some() {
                format!("{most} clean {punches} to {least}")
            } else {
                format!("{most} clean {punches} each")
            };
            ("DECISION", winner(fighter), detail)
        }
    };
    let (card, choices) = layout.ending(under_the_round(layout), outcome);
    let both = format!("{title}: {result}");
    if layout.low {
        let [title_size, detail_size] = LOW_ENDING_TEXT;
        let lines = [
            (both.as_str(), title_size, palette.tool_accent),
            (detail.as_str(), detail_size, palette.hud_text),
        ];
        draw_card_at(card, &lines, shown, 0.92, palette);
    } else {
        let [title_size, result_size, detail_size] = ENDING_TEXT;
        let lines = [
            (title, title_size, palette.tool_accent),
            (result.as_str(), result_size, palette.hud_text),
            (detail.as_str(), detail_size, palette.hud_text),
        ];
        draw_card_at(card, &lines, shown, 0.92, palette);
    }
    for (button, rect) in choices {
        let pressed = held.contains(&button);
        draw_choice(layout, button, rect, pressed, shown, palette);
    }
}

/// One of the two buttons of the card that ends a fight, shown as far as
/// `shown` from 0 to 1: its name, after the key that presses it or the
/// controller's button that does while the player uses one. KEEP FIGHTING is
/// filled with the accent colour: FIGHT AGAIN has the restart button too.
fn draw_choice(
    layout: &Layout,
    button: Button,
    rect: Rect,
    held: bool,
    shown: f32,
    palette: &Palette,
) {
    let filled = button == Button::KeepFighting;
    let (name, key, face) = if filled {
        ("KEEP FIGHTING", "F", Face::Right)
    } else {
        ("FIGHT AGAIN", "R", Face::Bottom)
    };
    let (fill, edge, ink) = if filled {
        (palette.tool_accent, palette.tool_accent, ON_ACCENT)
    } else {
        (palette.hud_back, palette.hud_muted, palette.hud_text)
    };
    let fade = |colour: Color| with_alpha(colour, shown * colour.a);
    let Rect { x, y, w, h } = rect;
    draw_rectangle(x, y, w, h, fade(fill));
    if held {
        draw_rectangle(x, y, w, h, with_alpha(palette.hud_text, 0.25 * shown));
    }
    draw_rectangle_lines(x, y, w, h, 2.0, fade(edge));
    let size = 16.0;
    let measure = |text: &str| measure_text(text, None, size as u16, 1.0).width;
    let glyph = layout.prompts.left.map(|kind| Glyph::Face(kind, face));
    let cap = match glyph {
        Some(glyph) => glyph.width(glyphs::SIZE),
        None if layout.touch => 0.0,
        None => measure(key) + 12.0,
    };
    let gap = if cap > 0.0 { 8.0 } else { 0.0 };
    let middle = y + h * 0.5;
    let left = x + (w - cap - gap - measure(name)) * 0.5;
    if let Some(glyph) = glyph {
        // The controllers' signs are drawn whole, never faded.
        if shown >= 1.0 {
            glyph.draw(left + cap * 0.5, middle, glyphs::SIZE, palette);
        }
    } else if cap > 0.0 {
        let tall = 20.0;
        draw_rectangle_lines(left, middle - tall * 0.5, cap, tall, 1.5, fade(ink));
        draw_text(key, left + 6.0, middle + size * 0.3, size, fade(ink));
    }
    draw_text(name, left + cap + gap, middle + size * 0.3, size, fade(ink));
}

/// The card while the referee counts over a fighter knocked down: the
/// count, who is down, and which knockdown it is of the three that end a
/// fight.
fn draw_count(game: &Game, layout: &Layout, count: Count, palette: &Palette) {
    let called = count.called();
    let number = if called == 0 {
        "DOWN".to_string()
    } else {
        called.to_string()
    };
    let is = if layout.low && count.up { "UP" } else { "DOWN" };
    let who = if count.down == LEFT {
        game.phone_name(LEFT)
            .map_or_else(|| format!("YOU ARE {is}"), |name| format!("{name} IS {is}"))
    } else {
        format!("{} IS {is}", right_fighter(game))
    };
    let knockdowns = game.bout.knockdowns()[count.down];
    let mut which = format!("knockdown {knockdowns} of {}", bout::KNOCKDOWNS_STOP_IT);
    if count.up && layout.low {
        // At a low window's side there is room for one of the two.
        which = "count goes to eight".to_string();
    } else if count.up {
        which += ", up: the count goes to eight";
    }
    let ([number_size, who_size, which_size], at) = if layout.low {
        (LOW_COUNT_TEXT, Spot::Side(count.down))
    } else {
        ([34.0, 18.0, 15.0], Spot::Top)
    };
    let lines = [
        (number.as_str(), number_size, palette.tool_accent),
        (who.as_str(), who_size, palette.hud_text),
        (which.as_str(), which_size, palette.hud_muted),
    ];
    draw_card(layout, &lines, at, palette);
}

/// The card between two rounds: the round that ended, each fighter's clean
/// punches in it, and when the next begins.
fn draw_break(game: &Game, layout: &Layout, round: u32, palette: &Palette) {
    let [yours, theirs] = game.bout.clean_in(round);
    let you = game.phone_name(LEFT).unwrap_or("YOU");
    let opponent = right_fighter(game);
    let title = format!("END OF ROUND {round}");
    let score = format!("{you} {yours} - {theirs} {opponent}, clean punches");
    let next = format!(
        "round {} in {}",
        round + 1,
        game.bout.seconds_left().unwrap_or(0.0).ceil() as u32
    );
    let lines = [
        (title.as_str(), 20.0, palette.tool_accent),
        (score.as_str(), 16.0, palette.hud_text),
        (next.as_str(), 15.0, palette.hud_muted),
    ];
    draw_card(layout, &lines, Spot::Legs, palette);
}

/// The room over a card's line: wider under the title than between the lines
/// under it.
fn line_gap(line: usize) -> f32 {
    match line {
        0 => 0.0,
        1 => 14.0,
        _ => 9.0,
    }
}

/// How tall a card's lines of text of these `sizes` stand together.
fn lines_tall(sizes: &[f32]) -> f32 {
    let lines = sizes.iter().enumerate();
    lines.map(|(line, size)| size + line_gap(line)).sum()
}

/// The highest a card stands: under the top row and the round's chip, where
/// the tags it hides were.
fn under_the_round(layout: &Layout) -> f32 {
    let chip = round_chip(layout);
    chip.y + chip.h + 6.0
}

/// Where a card stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    /// With both fighters on their feet: over their legs where the window has
    /// room there, otherwise at the top.
    Legs,
    /// Under the round's chip, over the top of the fight: clear of a fighter
    /// lying on the floor, and on a phone held upright of both their heads.
    Top,
    /// In a low window, on this fighter's side, in his tag's place, while the
    /// other one goes to his own corner. At the top it would hide how he goes
    /// down and gets up: over 32 counts a head was behind it there 27 to 52% of
    /// the time, and here 0 to 5%.
    Side(usize),
}

/// A card of `lines`, each a text, its size, and its colour, as large as they
/// need, standing `at`.
fn draw_card(layout: &Layout, lines: &[(&str, f32, Color)], at: Spot, palette: &Palette) {
    let widest = lines
        .iter()
        .map(|&(text, size, _)| measure_text(text, None, size as u16, 1.0).width)
        .fold(0.0, f32::max);
    let sizes: Vec<f32> = lines.iter().map(|&(_, size, _)| size).collect();
    let place = card_place(layout, widest, &sizes, under_the_round(layout), at);
    draw_card_at(place, lines, 1.0, 0.85, palette);
}

/// Where a card stands `at`, round lines of these `sizes`, the widest of them
/// `widest` wide, and no higher than `under`.
fn card_place(layout: &Layout, widest: f32, sizes: &[f32], under: f32, at: Spot) -> Rect {
    let tall = lines_tall(sizes) + 2.0 * CARD_PAD.y;
    if let Spot::Side(fighter) = at {
        let wide = (widest + 2.0 * CARD_PAD.y).max(LOW_COUNT_WIDTH);
        return Rect::new(low_side(layout, fighter, wide), under, wide, tall);
    }
    let wide = widest + 2.0 * CARD_PAD.x;
    let y = if at == Spot::Legs && layout.open_between().is_some() {
        layout.height - MARGIN - tall
    } else {
        under
    };
    Rect::new((layout.width - wide) * 0.5, y, wide, tall)
}

/// A card at `place` with its `lines` from its top down, shown as far as
/// `shown` from 0 to 1, its back `back` opaque.
fn draw_card_at(
    place: Rect,
    lines: &[(&str, f32, Color)],
    shown: f32,
    back: f32,
    palette: &Palette,
) {
    let Rect { x, y, w, h } = place;
    draw_rectangle(x, y, w, h, with_alpha(palette.hud_back, back * shown));
    draw_rectangle_lines(x, y, w, h, 2.0, with_alpha(palette.tool_accent, shown));
    let mut baseline = y + CARD_PAD.y;
    for (line, &(text, size, colour)) in lines.iter().enumerate() {
        baseline += line_gap(line) + size;
        let wide = measure_text(text, None, size as u16, 1.0).width;
        draw_text(
            text,
            x + (w - wide) * 0.5,
            baseline - size * 0.2,
            size,
            with_alpha(colour, shown * colour.a),
        );
    }
}

/// Puts every letter the HUD can write, at every size it writes them, in
/// the font's atlas before the frame writes any, again whenever the
/// screen's density changes. Text is measured at its size and drawn at its
/// size times the density, and a letter new to the atlas can grow it.
/// Grown in the middle of a frame, macroquad deletes the atlas's texture
/// under the text the frame already wrote: the browser logs
/// "glBindTexture called with an already deleted texture" for each, and
/// that text is lost for the frame (v0.1.2 on a 390x844 phone, where
/// "engine v0.15.2" brought a new letter).
fn cache_letters() {
    static CACHED_AT: AtomicU32 = AtomicU32::new(0);
    let density = macroquad::miniquad::window::dpi_scale();
    if CACHED_AT.swap(density.to_bits(), Ordering::Relaxed) == density.to_bits() {
        return;
    }
    let font = get_default_font();
    let letters: Vec<char> = (' '..='~').collect();
    for size in TEXT_SIZES {
        font.populate_font_cache(&letters, size as u16);
        font.populate_font_cache(&letters, (size * density).ceil() as u16);
    }
}

/// What stands at the top left, as `title_forms` has it: `fullest_title`
/// picks how much of it.
fn draw_title(layout: &Layout, palette: &Palette) {
    let Some(shown) = shown_title(layout) else {
        return;
    };
    let (title, engine) = &title_forms()[shown];
    let w = chip_width_at(title, 17.0);
    draw_chip(MARGIN, MARGIN, w, title, palette.tool_accent, palette, 17.0);
    if let Some(engine) = engine {
        draw_chip(
            MARGIN + w + 6.0,
            MARGIN,
            chip_width_at(engine, 14.0),
            engine,
            with_alpha(palette.hud_border, 0.0),
            palette,
            14.0,
        );
    }
}

/// The title's chips, the fullest first: the game's name and version with
/// the engine's version beside them, without it, and the name alone.
fn title_forms() -> [(String, Option<String>); 3] {
    let name = "FIST OF NEWTON";
    let versioned = format!("{name} {}", version_label());
    let engine = format!("engine {}", rp::version_label());
    [
        (versioned.clone(), Some(engine)),
        (versioned, None),
        (name.to_owned(), None),
    ]
}

/// Which of `title_forms` this window has room for. A low window shows none
/// rather than push the round's chip under the top row, over the fighters'
/// heads.
fn shown_title(layout: &Layout) -> Option<usize> {
    let ends = title_forms().map(|form| title_form_end(&form));
    let (round, buttons) = (round_width(), top_buttons_start(layout));
    let shown = fullest_title(ends, round, buttons);
    let beside = ends[shown] + round + 2.0 * ROUND_GAP <= buttons;
    (beside || !layout.low).then_some(shown)
}

/// The fullest title, of forms that end at `ends`, that leaves the round's
/// chip, `round` wide, its place in the top row before the buttons, which
/// begin at `buttons`; where none does, as on a phone held upright, the
/// fullest that ends before the buttons. On a phone held sideways a round's
/// chip pushed under the top row would cover the fighters' tags.
fn fullest_title(ends: [f32; 3], round: f32, buttons: f32) -> usize {
    let fits = |room: f32| ends.iter().position(|end| end + room <= buttons);
    fits(round + 2.0 * ROUND_GAP)
        .or_else(|| fits(6.0))
        .unwrap_or(ends.len() - 1)
}

/// Where a form of the title ends along the top.
fn title_form_end((title, engine): &(String, Option<String>)) -> f32 {
    let after_title = MARGIN + chip_width_at(title, 17.0);
    match engine {
        Some(engine) => after_title + 6.0 + chip_width_at(engine, 14.0),
        None => after_title,
    }
}

/// Where the title's chips end along the top.
fn title_end(layout: &Layout) -> f32 {
    shown_title(layout).map_or(0.0, |shown| title_form_end(&title_forms()[shown]))
}

/// Where the buttons along the top begin, from the left.
fn top_buttons_start(layout: &Layout) -> f32 {
    layout
        .buttons
        .iter()
        .filter(|(_, rect)| rect.y < MARGIN + CHIP_HEIGHT)
        .map(|(_, rect)| rect.x)
        .fold(layout.width, f32::min)
}

/// The sizes of the round chip's clock and of the counts at its sides.
const ROUND_TEXT: f32 = 16.0;
const COUNT_TEXT: f32 = 20.0;
/// The room the round's chip keeps from the title and from the buttons.
const ROUND_GAP: f32 = 8.0;

/// How wide the round's chip is: as its longest text needs, so that it stays
/// put as the clock and the counts change.
fn round_width() -> f32 {
    let measure = |text: &str, size: f32| measure_text(text, None, size as u16, 1.0).width;
    measure("ROUND 3/3  0:59", ROUND_TEXT) + 2.0 * measure("88", COUNT_TEXT) + 48.0
}

/// Where the round's chip stands: in the top row between the title and the
/// buttons where it fits, else in a row of its own under it, as on a phone
/// held upright.
fn round_chip(layout: &Layout) -> Rect {
    let w = round_width();
    let (from, to) = (
        title_end(layout) + ROUND_GAP,
        top_buttons_start(layout) - ROUND_GAP,
    );
    if to - from >= w {
        let x = ((layout.width - w) * 0.5).clamp(from, to - w);
        Rect::new(x, MARGIN, w, CHIP_HEIGHT)
    } else {
        let x = (layout.width - w) * 0.5;
        Rect::new(x, SECOND_ROW, w, CHIP_HEIGHT)
    }
}

/// The round under way and its clock, or the rest's, the player's clean
/// punches at its left and the other fighter's at its right. Once the fight
/// is over, the last round and the counts stay; a free fight has no round.
fn draw_round(game: &Game, layout: &Layout, palette: &Palette) {
    let bout = &game.bout;
    let rounds = bout.rules.rounds;
    let middle = match (bout.stage(), bout.seconds_left()) {
        (Stage::Round(round), Some(left)) => {
            let seconds = left.ceil() as u32;
            format!(
                "ROUND {round}/{rounds}  {}:{:02}",
                seconds / 60,
                seconds % 60
            )
        }
        (Stage::Break(_), Some(left)) => format!("REST  0:{:02}", left.ceil() as u32),
        (Stage::Free, _) => "FREE FIGHT".to_string(),
        _ => format!("ROUND {}/{rounds}", bout.round()),
    };
    let [yours, theirs] = bout.clean();
    let (yours, theirs) = (yours.to_string(), theirs.to_string());
    let measure = |text: &str, size: f32| measure_text(text, None, size as u16, 1.0).width;
    let chip = round_chip(layout);
    let pad = 12.0;
    draw_rectangle(chip.x, chip.y, chip.w, chip.h, palette.hud_back);
    draw_rectangle_lines(chip.x, chip.y, chip.w, chip.h, 1.0, palette.hud_border);
    let baseline = |size: f32| chip.y + chip.h * 0.5 + size * 0.32;
    draw_text(
        &yours,
        chip.x + pad,
        baseline(COUNT_TEXT),
        COUNT_TEXT,
        FIGHTERS[LEFT],
    );
    draw_text(
        &middle,
        chip.x + (chip.w - measure(&middle, ROUND_TEXT)) * 0.5,
        baseline(ROUND_TEXT),
        ROUND_TEXT,
        palette.hud_text,
    );
    draw_text(
        &theirs,
        chip.x + chip.w - pad - measure(&theirs, COUNT_TEXT),
        baseline(COUNT_TEXT),
        COUNT_TEXT,
        colour_of(game, RIGHT),
    );
}

/// The height of the tag over each fighter's head, and the least room
/// between two tags.
const TAG_HEIGHT: f32 = 24.0;
const TAG_GAP: f32 = 6.0;
/// In a low window, the least a tag is wide, and how far it is at most from the
/// left one's left side to the right one's right side: on a long phone they
/// stand clear of the camera in its end, 44 pixels deep on an iPhone.
const LOW_TAG_WIDTH: f32 = 96.0;
const LOW_TAGS_ACROSS: f32 = 648.0;

/// A tag over a fighter's head, where it is drawn, and how much strength
/// the fighter's arms have left, from 1 fresh down.
struct Tag {
    text: String,
    accent: Color,
    x: f32,
    y: f32,
    w: f32,
    stamina: f32,
}

/// The height of the stamina bar under a tag, and the room between them.
const STAMINA_HEIGHT: f32 = 5.0;
const STAMINA_GAP: f32 = 3.0;

/// Who plays `fighter`, as its tag names it: a phone's player by the name
/// typed on the phone.
fn tag_name(game: &Game, fighter: usize) -> &str {
    if fighter == LEFT {
        game.phone_name(LEFT).unwrap_or("YOU")
    } else {
        right_fighter(game)
    }
}

/// A tag over each fighter's head: who plays it, and under it a bar of how
/// much strength the fighter's arms have left, which punching flat out
/// wears down and resting brings back (the engine's `fatigue.rs`). Both tags
/// are as wide as the longer name, its own centred in it, so both bars are
/// the same length and a full bar looks the same under either fighter: sized
/// to its own name, YOU's bar was half as long as OPPONENT's and looked
/// weaker when both were fresh (the user's report, 2026-11-27). Over two
/// fighters standing close, as on a phone where they are drawn small, the
/// two tags would overlap: each moves aside by half as much as they would.
///
/// In a low window they stand still under the top row instead, each on its
/// fighter's side, as fighting games on phones have them: over the heads they
/// would take a sixth of its height.
fn draw_tags(game: &Game, layout: &Layout, view: rp::View, palette: &Palette) {
    let size = 16.0;
    let w = [LEFT, RIGHT]
        .map(|fighter| measure_text(tag_name(game, fighter), None, size as u16, 1.0).width)
        .into_iter()
        .fold(0.0, f32::max)
        + 18.0;
    let w = if layout.low { w.max(LOW_TAG_WIDTH) } else { w };
    let mut tags: Vec<Tag> = Vec::new();
    for fighter in [LEFT, RIGHT] {
        let Some(top) = head_top(&game.world, fighter) else {
            continue;
        };
        let at = view.to_screen(top);
        let (x, y) = if layout.low {
            (low_side(layout, fighter, w), under_the_round(layout))
        } else {
            let tall = TAG_HEIGHT + STAMINA_GAP + STAMINA_HEIGHT;
            (at.x as f32 - w * 0.5, at.y as f32 - tall - 10.0)
        };
        let stamina = game
            .world
            .fighter_stamina(fighter)
            .map_or(1.0, |stamina| stamina.both()) as f32;
        tags.push(Tag {
            text: tag_name(game, fighter).to_string(),
            accent: colour_of(game, fighter),
            x,
            y,
            w,
            stamina,
        });
    }
    if let [a, b] = &mut tags[..] {
        let (first, second) = if a.x <= b.x { (a, b) } else { (b, a) };
        let overlap = first.x + first.w + TAG_GAP - second.x;
        if overlap > 0.0 && (first.y - second.y).abs() < TAG_HEIGHT + TAG_GAP {
            first.x -= overlap * 0.5;
            second.x += overlap * 0.5;
        }
    }
    for tag in &tags {
        draw_rectangle(tag.x, tag.y, tag.w, TAG_HEIGHT, palette.hud_back);
        draw_rectangle_lines(tag.x, tag.y, tag.w, TAG_HEIGHT, 1.5, tag.accent);
        let text_w = measure_text(&tag.text, None, size as u16, 1.0).width;
        draw_text(
            &tag.text,
            tag.x + (tag.w - text_w) * 0.5,
            tag.y + TAG_HEIGHT * 0.5 + 5.5,
            size,
            tag.accent,
        );
        let bar_y = tag.y + TAG_HEIGHT + STAMINA_GAP;
        draw_rectangle(tag.x, bar_y, tag.w, STAMINA_HEIGHT, palette.hud_back);
        draw_rectangle(
            tag.x,
            bar_y,
            tag.w * tag.stamina.clamp(0.0, 1.0),
            STAMINA_HEIGHT,
            tag.accent,
        );
        draw_rectangle_lines(tag.x, bar_y, tag.w, STAMINA_HEIGHT, 1.0, palette.hud_border);
    }
}

/// Where what stands on `fighter`'s side of a low window, `w` wide, begins from
/// the left: his tag, or the count over him.
fn low_side(layout: &Layout, fighter: usize, w: f32) -> f32 {
    let across = LOW_TAGS_ACROSS.min(layout.width - 2.0 * MARGIN);
    let left = (layout.width - across) * 0.5;
    if fighter == LEFT {
        left
    } else {
        left + across - w
    }
}

/// The top of `fighter`'s head in the world: its skull's highest end, out
/// by the skull's radius.
fn head_top(world: &rp::World, fighter: usize) -> Option<rp::Vec2> {
    let skull = world.bones().iter().find(|bone| {
        bone.part == rp::BonePart::Skull && bone.body as usize == fighter && !bone.splinter
    })?;
    let top = if skull.a.y < skull.b.y {
        skull.a
    } else {
        skull.b
    };
    Some(rp::Vec2 {
        x: top.x,
        y: top.y - skull.radius,
    })
}

/// What a fighter's button says: its name, shorter on a narrow window, the
/// left fighter's key for it, and, for a step, whether it goes toward the
/// other fighter.
fn fighter_label(button: Button, narrow: bool) -> (&'static str, &'static str, Option<bool>) {
    match button {
        Button::Act(_, Act::Jab) => ("JAB", "J", None),
        Button::Act(_, Act::Cross) => ("CROSS", "K", None),
        Button::Act(_, Act::StepIn) => (if narrow { "IN" } else { "STEP IN" }, "D", Some(true)),
        Button::Act(_, Act::StepOut) => {
            (if narrow { "BACK" } else { "STEP BACK" }, "A", Some(false))
        }
        _ => ("", "", None),
    }
}

/// The button of a game controller of `kind` that makes a fighter's move:
/// the D-pad's way for a step (toward the other fighter is right for the
/// left fighter), the left trigger for a jab, and the right one for a cross.
fn fighter_glyph(button: Button, kind: PadKind) -> Option<Glyph> {
    let toward = |fighter: usize| {
        if fighter == LEFT {
            Way::Right
        } else {
            Way::Left
        }
    };
    let away = |fighter: usize| {
        if fighter == LEFT {
            Way::Left
        } else {
            Way::Right
        }
    };
    Some(match button {
        Button::Act(fighter, Act::StepIn) => Glyph::DPad(toward(fighter)),
        Button::Act(fighter, Act::StepOut) => Glyph::DPad(away(fighter)),
        Button::Act(_, Act::Jab) => Glyph::Named(kind.jab_name()),
        Button::Act(_, Act::Cross) => Glyph::Named(kind.cross_name()),
        _ => return None,
    })
}

fn draw_button(
    game: &Game,
    layout: &Layout,
    button: Button,
    rect: Rect,
    held: bool,
    palette: &Palette,
) {
    let (fighter, accent) = match button {
        Button::Act(fighter, Act::Jab | Act::Cross) => (fighter, FIGHTERS[fighter]),
        Button::Act(fighter, _) => (fighter, palette.hud_border),
        _ => {
            let label = top_label(
                button,
                layout.narrow,
                layout.touch,
                game.muted,
                !game.running,
                game.level(),
                layout.prompts.left,
            );
            // Once the fight is over, restart is what to press next.
            let accent = if button == Button::Restart && game.outcome().is_some() {
                palette.tool_accent
            } else {
                palette.hud_border
            };
            draw_chip(rect.x, rect.y, rect.w, &label, accent, palette, 15.0);
            if held {
                draw_rectangle(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    with_alpha(palette.hud_text, 0.15),
                );
            }
            return;
        }
    };
    if layout.low {
        draw_round_button(layout, button, rect, held, accent, palette);
        return;
    }
    let (title, key, toward) = fighter_label(button, layout.narrow);
    // Held down, a button lights up in its own colour.
    let fill = if held {
        with_alpha(accent, 0.5)
    } else {
        palette.hud_back
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.5, accent);
    let size = if layout.narrow { 14.0 } else { 16.0 };
    let measure = measure_text(title, None, size as u16, 1.0);
    let arrow = if toward.is_some() { size * 0.55 } else { 0.0 };
    let gap = if toward.is_some() { 6.0 } else { 0.0 };
    // Under the name, the controller's button that makes the move while the
    // player uses one, else the key, except on a touch screen.
    let glyph = layout
        .prompts
        .left
        .and_then(|kind| fighter_glyph(button, kind));
    let show_keys = glyph.is_none() && !layout.touch;
    let middle = rect.y
        + (rect.h
            - if show_keys || glyph.is_some() {
                24.0
            } else {
                0.0
            })
            * 0.5;
    let width = measure.width + gap + arrow;
    let left = rect.x + (rect.w - width) * 0.5;
    // A step's arrow points the way the fighter goes, on that side of its
    // name: toward the other fighter is to the right for the left fighter.
    let right = toward.is_some_and(|toward| toward == (fighter == LEFT));
    let (text_x, arrow_x) = if right || toward.is_none() {
        (left, left + measure.width + gap)
    } else {
        (left + arrow + gap, left)
    };
    draw_text(title, text_x, middle + size * 0.32, size, palette.hud_text);
    if toward.is_some() {
        draw_arrow(arrow_x, middle, arrow, right, palette.hud_text);
    }
    if let Some(glyph) = glyph {
        // Where the key cap's middle would be.
        glyph.draw(
            rect.x + rect.w * 0.5,
            rect.y + rect.h - 14.0,
            glyphs::SIZE,
            palette,
        );
    }
    if show_keys {
        // The key that makes the move, on a key cap of its own, so a
        // player at a keyboard reads the keys before the names.
        let small = 16.0;
        let measure = measure_text(key, None, small as u16, 1.0);
        let (cap_w, cap_h) = (measure.width + 14.0, 18.0);
        let (cap_x, cap_y) = (
            rect.x + (rect.w - cap_w) * 0.5,
            rect.y + rect.h - cap_h - 5.0,
        );
        draw_rectangle(
            cap_x,
            cap_y,
            cap_w,
            cap_h,
            with_alpha(palette.hud_text, 0.12),
        );
        draw_rectangle_lines(cap_x, cap_y, cap_w, cap_h, 1.0, palette.hud_muted);
        draw_text(
            key,
            cap_x + 7.0,
            cap_y + cap_h * 0.5 + small * 0.30,
            small,
            palette.hud_text,
        );
    }
}

/// One of a low window's round buttons, in the middle of the `rect` that takes
/// its finger. From the top down it shows, for a step, an arrow the way the
/// fighter goes, the move's name, and the controller's button that makes it
/// while the player uses one, else the key, except on a touch screen.
fn draw_round_button(
    layout: &Layout,
    button: Button,
    rect: Rect,
    held: bool,
    accent: Color,
    palette: &Palette,
) {
    /// Straight edges round it: smooth at a phone's three pixels to one.
    const SIDES: u8 = 48;
    const SIZE: f32 = 14.0;
    const ARROW: f32 = 11.0;
    const KEY_ROOM: f32 = 20.0;
    let (title, key, toward) = fighter_label(button, true);
    let radius = 0.5 * round_across(layout.width, layout.height);
    let at = rect.center();
    let back = if held {
        with_alpha(accent, 0.5)
    } else {
        with_alpha(palette.hud_back, ROUND_BACK)
    };
    draw_poly(at.x, at.y, SIDES, radius, 0.0, back);
    let rim = with_alpha(accent, ROUND_RIM);
    draw_poly_lines(at.x, at.y, SIDES, radius - 2.0, 0.0, 2.0, rim);
    let glyph = layout
        .prompts
        .left
        .and_then(|kind| fighter_glyph(button, kind));
    let shows_key = glyph.is_none() && !layout.touch;
    let arrow_room = if toward.is_some() { ARROW + 5.0 } else { 0.0 };
    let key_room = if glyph.is_some() || shows_key {
        KEY_ROOM
    } else {
        0.0
    };
    let mut y = at.y - 0.5 * (arrow_room + SIZE + key_room);
    if let Some(toward) = toward {
        // Only the left fighter has buttons: toward the other is to the right.
        let x = at.x - 0.5 * ARROW;
        draw_arrow(x, y + 0.5 * ARROW, ARROW, toward, palette.hud_text);
    }
    y += arrow_room;
    let measure = |text: &str| measure_text(text, None, SIZE as u16, 1.0).width;
    let x = at.x - 0.5 * measure(title);
    draw_text(title, x, y + 0.82 * SIZE, SIZE, palette.hud_text);
    y += SIZE;
    if let Some(glyph) = glyph {
        glyph.draw(at.x, y + 0.6 * KEY_ROOM, glyphs::SIZE, palette);
    } else if shows_key {
        let wide = measure(key) + 12.0;
        let cap = Rect::new(at.x - 0.5 * wide, y + 4.0, wide, KEY_ROOM - 4.0);
        draw_rectangle_lines(cap.x, cap.y, cap.w, cap.h, 1.0, palette.hud_muted);
        let baseline = cap.center().y + 0.3 * SIZE;
        draw_text(key, cap.x + 6.0, baseline, SIZE, palette.hud_text);
    }
}

/// The second player's keys, written between the left fighter's two groups
/// of buttons where there is room: a friend takes the right fighter by
/// pressing them.
fn draw_second_players_keys(layout: &Layout, palette: &Palette) {
    let rect_of = |wanted: Button| {
        layout
            .buttons
            .iter()
            .find(|(button, _)| *button == wanted)
            .map(|&(_, rect)| rect)
    };
    let (Some(step_in), Some(jab)) = (
        rect_of(Button::Act(LEFT, Act::StepIn)),
        rect_of(Button::Act(LEFT, Act::Jab)),
    ) else {
        return;
    };
    let (from, to) = (step_in.x + step_in.w, jab.x);
    let switch;
    let mut lines = vec![
        "PLAYER 2 PLAYS THE RIGHT FIGHTER",
        "ARROWS  step",
        ",  jab     .  cross",
    ];
    // With a game controller connected, a second one plays it too.
    if let Some(kind) = layout.prompts.connected {
        switch = format!("{}  switches a controller's fighter", kind.switch_name());
        lines.extend(["or a second controller", switch.as_str()]);
    }
    let size = 13.0;
    let widest = lines
        .iter()
        .map(|line| measure_text(line, None, size as u16, 1.0).width)
        .fold(0.0, f32::max);
    if to - from < widest + 24.0 {
        return;
    }
    let top = jab.y + (jab.h - lines.len() as f32 * (size + 5.0)) * 0.5;
    for (row, line) in lines.iter().enumerate() {
        let measure = measure_text(line, None, size as u16, 1.0);
        draw_text(
            line,
            (from + to - measure.width) * 0.5,
            top + (row as f32 + 0.8) * (size + 5.0),
            size,
            palette.hud_muted,
        );
    }
}

/// A solid arrowhead `size` wide from `x`, about the height `y`, pointing
/// right or left.
fn draw_arrow(x: f32, y: f32, size: f32, right: bool, color: Color) {
    let (back, tip) = if right { (x, x + size) } else { (x + size, x) };
    draw_triangle(
        vec2(back, y - size * 0.6),
        vec2(back, y + size * 0.6),
        vec2(tip, y),
        color,
    );
}

/// The label of a button along the top: its key and what it does, what it
/// does alone on a touch screen, which has no keys, or on a narrow window, a
/// short sign. While the player uses a game controller (`pad`), pausing
/// names the controller's button for it, and the rest say only what they
/// do. The game's font has no arrows. The level's button says the
/// opponent's level, and a press goes on to the next.
fn top_label(
    button: Button,
    narrow: bool,
    touch: bool,
    muted: bool,
    paused: bool,
    level: Level,
    pad: Option<PadKind>,
) -> String {
    if button == Button::Level {
        return if narrow {
            level.name().to_string()
        } else {
            format!("level  {}", level.name())
        };
    }
    if let (Some(kind), false) = (pad, narrow) {
        return match button {
            Button::Pause if paused => format!("{}  go on", kind.pause_name()),
            Button::Pause => format!("{}  pause", kind.pause_name()),
            _ => top_label(button, narrow, true, muted, paused, level, None),
        };
    }
    let (short, keyed, plain) = match button {
        Button::Pause if paused => (">", "Space  go on", "go on"),
        Button::Pause => ("II", "Space  pause", "pause"),
        Button::Restart => ("R", "R  restart", "restart"),
        Button::Sound if muted => ("M off", "M  sound off", "sound off"),
        Button::Sound => ("M", "M  sound", "sound"),
        Button::Sandbox => ("<", "< Sandbox", "< Sandbox"),
        Button::Level | Button::Again | Button::KeepFighting | Button::Act(..) => ("", "", ""),
    };
    if narrow {
        short
    } else if touch {
        plain
    } else {
        keyed
    }
    .to_string()
}

/// How wide a chip is round `label` in 15 px text.
fn chip_width(label: &str) -> f32 {
    chip_width_at(label, 15.0)
}

fn chip_width_at(label: &str, size: f32) -> f32 {
    measure_text(label, None, size as u16, 1.0).width + 18.0
}

fn draw_chip(x: f32, y: f32, w: f32, label: &str, accent: Color, palette: &Palette, size: f32) {
    draw_rectangle(x, y, w, CHIP_HEIGHT, palette.hud_back);
    draw_rectangle_lines(x, y, w, CHIP_HEIGHT, 1.0, palette.hud_border);
    draw_rectangle(x, y, 3.0, CHIP_HEIGHT, accent);
    draw_text(
        label,
        x + 9.0,
        y + CHIP_HEIGHT * 0.5 + size * 0.32,
        size,
        palette.hud_text,
    );
}

/// The fight stands still. A free fight has no end, so for a player with a
/// controller, which has no button for restarting, its pause also shows the
/// button that starts the next fight.
fn draw_paused(game: &Game, layout: &Layout, palette: &Palette) {
    let text = "PAUSED";
    let size = 34.0;
    let measure = measure_text(text, None, size as u16, 1.0);
    let (x, y) = (
        (layout.width - measure.width) * 0.5,
        layout.top + (layout.bottom - layout.top) * 0.35,
    );
    draw_rectangle(
        x - 18.0,
        y - size,
        measure.width + 36.0,
        size + 18.0,
        with_alpha(palette.hud_back, 0.9),
    );
    draw_text(text, x, y, size, palette.hud_text);
    if let (Some(kind), true) = (layout.prompts.left, game.bout.free()) {
        let (text, size) = ("starts a new fight", 16.0);
        let glyph = Glyph::Face(kind, Face::Bottom);
        let wide = glyph.width(glyphs::SIZE) + 8.0;
        let left = (layout.width - wide - measure_text(text, None, size as u16, 1.0).width) * 0.5;
        let y = y + 44.0;
        draw_rectangle(
            left - 12.0,
            y - 20.0,
            layout.width - 2.0 * (left - 12.0),
            32.0,
            with_alpha(palette.hud_back, 0.9),
        );
        glyph.draw(
            left + glyph.width(glyphs::SIZE) * 0.5,
            y - 4.0,
            glyphs::SIZE,
            palette,
        );
        draw_text(text, left + wide, y + 1.0, size, palette.hud_text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{LEAST_HALF, MOST_HALF};

    /// A camera at the ring's middle that shows `half` each side of it, as
    /// `near` as that.
    fn camera(half: f64, near: f64) -> Camera {
        Camera {
            half,
            near,
            ..Camera::default()
        }
    }

    const WINDOWS: [(f32, f32, bool); 9] = [
        (1280.0, 720.0, false),
        (800.0, 600.0, false),
        (390.0, 844.0, true),
        (844.0, 390.0, true),
        LOW[0],
        LOW[1],
        LOW[2],
        LOW[3],
        LOW[4],
    ];
    /// Phones held sideways with their browser's bars on: the smallest iPhones,
    /// a small Android one, the iPhone SE, a common Android one, and the iPhone
    /// mini.
    const LOW: [(f32, f32, bool); 5] = [
        (568.0, 232.0, true),
        (640.0, 280.0, true),
        (667.0, 331.0, true),
        (800.0, 290.0, true),
        (812.0, 325.0, true),
    ];

    /// On a phone held sideways too narrow for the wide buttons, the fighters
    /// get at least three quarters of the window's height, standing, and nearly
    /// all of it near; their heads and fists stand clear over the buttons,
    /// which are large enough for a finger, the circle that is drawn too. The
    /// same before its first touch, and with the browser's bars gone. Until
    /// v0.27 the fighters got 6 to 34 hundredths of the height.
    #[test]
    fn a_low_window_gives_the_fighters_its_height() {
        let bars_gone = LOW.map(|(width, height, touch)| (width, height + 50.0, touch));
        let before_a_touch = LOW.map(|(width, height, _)| (width, height, false));
        for (width, height, touch) in [LOW, bars_gone, before_a_touch].concat() {
            let at = format!("{width}x{height}, touch {touch}");
            let layout = Layout::without_buttons(width, height, touch);
            assert!(layout.low, "{at} is not low");
            let share = |half: f64, near: f64| {
                layout.fighters_frame(&camera(half, near)).height / f64::from(height)
            };
            let apart = share(MOST_HALF, 0.0);
            assert!(apart >= 0.75, "{at}: {apart:.2} of it, far apart");
            let trading = share(LEAST_HALF, 1.0);
            assert!(trading >= 0.95, "{at}: {trading:.2} of it, trading");
            // Head, chest, and a guard's elbows end above two fifths of a
            // fighter.
            let near = layout.fighters_frame(&camera(LEAST_HALF, 1.0));
            let elbows = near.origin.y + 0.4 * near.height;
            let across = round_across(width, height);
            for &(button, rect) in &layout.buttons {
                assert!(
                    across >= 44.0 && rect.w >= across && rect.h >= across,
                    "{at}: {button:?} is small, {across} across in {rect:?}"
                );
                assert!(
                    f64::from(rect.y) > elbows,
                    "{at}: {button:?} at {rect:?} lies over a guard down to {elbows:.0}"
                );
            }
        }
    }

    /// A window with room for the fighters keeps the layout it had before low
    /// ones got their own: the same boxes in the same places, the fighters on
    /// the same line. Where the fighters stand and the height they get, then
    /// the first button's place and size.
    #[test]
    fn a_window_with_room_keeps_its_layout() {
        for (width, height, touch, floor, top, first) in [
            (
                844.0,
                390.0,
                true,
                376.35,
                84.0,
                (10.0, 266.0, 118.0, 114.0),
            ),
            (
                932.0,
                330.0,
                true,
                318.45,
                84.0,
                (10.0, 206.0, 118.0, 114.0),
            ),
            (390.0, 844.0, true, 710.0, 84.0, (10.0, 720.0, 85.5, 114.0)),
            (
                800.0,
                600.0,
                false,
                474.0,
                84.0,
                (10.0, 484.0, 118.0, 106.0),
            ),
            (
                1280.0,
                720.0,
                false,
                694.8,
                84.0,
                (10.0, 604.0, 118.0, 106.0),
            ),
            (
                1920.0,
                945.0,
                false,
                911.925,
                84.0,
                (10.0, 829.0, 118.0, 106.0),
            ),
        ] {
            let layout = Layout::without_buttons(width, height, touch);
            let (button, rect) = layout.buttons[0];
            let (x, y, w, h) = first;
            let close = |a: f32, b: f32| (a - b).abs() < 0.01;
            assert!(
                !layout.low
                    && close(layout.floor, floor)
                    && close(layout.top, top)
                    && button == Button::Act(LEFT, Act::StepOut)
                    && close(rect.x, x)
                    && close(rect.y, y)
                    && close(rect.w, w)
                    && close(rect.h, h),
                "{width}x{height}: {layout:?}"
            );
        }
    }

    /// However low a window is, the fighters keep half of its height or as much
    /// as its width allows, so that nothing behind them is drawn without end
    /// (`arena.rs`).
    #[test]
    fn no_window_leaves_the_fighters_no_height() {
        for touch in [false, true] {
            for width in [320.0, 419.0, 568.0, 812.0, 844.0, 1280.0, 3840.0] {
                for height in 1..=1200 {
                    let layout = Layout::without_buttons(width, height as f32, touch);
                    let camera = Camera::default();
                    let frame = layout.fighters_frame(&camera);
                    let room = f64::from(width) - 2.0 * FIGHTER_SIDE_MARGIN;
                    let fits = (0.5 * f64::from(height)).min(room / (2.0 * camera.half));
                    assert!(
                        frame.height >= fits - 1.0e-6,
                        "{width}x{height}, touch {touch}: {:.1} of {fits:.1}",
                        frame.height
                    );
                }
            }
        }
    }

    /// The title gives way to the round's chip: first the engine's version
    /// goes, then the game's, and the name always stays.
    #[test]
    fn the_title_leaves_the_round_its_place() {
        // Where the title ends with both versions, with the game's, and as
        // the name alone, and the width of the round's chip.
        let (ends, round) = ([289.0, 192.0, 134.0], 188.0);
        for (buttons, form, window) in [
            (900.0, 0, "a PC's window"),
            (464.0, 1, "a phone held sideways"),
            (350.0, 2, "a narrower window"),
            (200.0, 1, "a phone held upright, the round in its own row"),
            (164.0, 2, "a small phone held upright"),
            (100.0, 2, "a window with no room at all"),
        ] {
            assert_eq!(fullest_title(ends, round, buttons), form, "{window}");
        }
    }

    /// The left fighter has a button for each of its four moves, all on the
    /// screen under the fighters, none over another, at every size.
    #[test]
    fn every_move_has_a_button_of_its_own() {
        for (width, height, touch) in WINDOWS {
            let layout = Layout::without_buttons(width, height, touch);
            let mut wanted: Vec<Button> = Act::ALL
                .into_iter()
                .map(|act| Button::Act(LEFT, act))
                .collect();
            for (index, &(button, rect)) in layout.buttons.iter().enumerate() {
                wanted.retain(|&other| other != button);
                assert!(
                    rect.x >= 0.0
                        && rect.right() <= width
                        && rect.y >= layout.bottom
                        && rect.bottom() <= height,
                    "{width}x{height}: {button:?} at {rect:?} is off its place"
                );
                for &(other, other_rect) in &layout.buttons[index + 1..] {
                    assert!(
                        !rect.overlaps(&other_rect),
                        "{width}x{height}: {button:?} lies over {other:?}"
                    );
                }
                assert_eq!(layout.button_at(rect.center()), Some(button));
            }
            assert!(
                wanted.is_empty(),
                "{width}x{height}: no button for {wanted:?}"
            );
        }
    }

    /// Once a fight is over, its card's two buttons stand side by side in the
    /// card, on the screen and clear of every other button at every size, so
    /// that a finger on one presses nothing else, large enough for one; and
    /// the card stands clear of the round's chip, in the top row or in a row
    /// of its own under it. After a decision it leaves the fighters' faces
    /// free, as near as the camera comes: under them on a wide window, over
    /// them on a phone held upright.
    #[test]
    fn the_ending_cards_two_buttons_are_easy_to_press() {
        let chip_rows = [1.0, 2.0].map(|rows| MARGIN + rows * (CHIP_HEIGHT + 6.0));
        let endings = [
            Outcome::Decision { winner: None },
            Outcome::KnockedOut {
                down: LEFT,
                round: 1,
            },
        ];
        // A small phone held upright, and two halves of a screen shared by two
        // apps, where the card lies over the inner buttons.
        let narrow = [
            (320.0, 568.0, true),
            (480.0, 300.0, true),
            (400.0, 330.0, true),
        ];
        for (width, height, touch) in WINDOWS.into_iter().chain(narrow) {
            let rows = chip_rows
                .into_iter()
                .flat_map(|under| endings.map(|outcome| (under, outcome)));
            for (under, outcome) in rows {
                let layout = Layout::without_buttons(width, height, touch)
                    .with_choices_under(under, outcome);
                let (card, choices) = layout.ending(under, outcome);
                if outcome == endings[0] && layout.open_between().is_some() {
                    // The faces end about a fifth of the way down a fighter.
                    let near = layout.fighters_frame(&camera(LEAST_HALF, 1.0));
                    let chins = near.origin.y + 0.2 * near.height;
                    assert!(
                        card.y as f64 > chins,
                        "{width}x{height}: {card:?} hides a face"
                    );
                }
                assert!(card.x >= 0.0 && card.right() <= width && card.y >= under);
                assert!(card.bottom() <= height);
                for (button, rect) in choices {
                    let at = format!("{width}x{height}: {button:?} at {rect:?}");
                    assert!(rect.w >= 100.0 && rect.h >= 44.0, "{at} is small");
                    assert!(
                        card.contains(rect.point()) && card.contains(rect.point() + rect.size()),
                        "{at} leaves its card {card:?}"
                    );
                    for &(other, other_rect) in &layout.buttons {
                        assert!(
                            other == button || !rect.overlaps(&other_rect),
                            "{at} lies over {other:?}"
                        );
                    }
                    assert_eq!(layout.button_at(rect.center()), Some(button));
                }
            }
        }
    }

    /// In a low window the count stands at the side of the fighter it is over:
    /// clear of the buttons, and of the fight, which takes the middle of the
    /// window up to 0.65 body heights to each side but for a moment now and
    /// then.
    #[test]
    fn a_low_windows_count_leaves_the_fight_free() {
        let widest = LOW_COUNT_WIDTH - 2.0 * CARD_PAD.y;
        for (width, height, touch) in LOW {
            let layout = Layout::without_buttons(width, height, touch);
            let body = layout.fighters_frame(&Camera::default()).height as f32;
            for down in [LEFT, RIGHT] {
                let side = Spot::Side(down);
                let card = card_place(&layout, widest, &LOW_COUNT_TEXT, SECOND_ROW, side);
                let at = format!("{width}x{height}, {down} down: {card:?}");
                let free = if down == LEFT {
                    width * 0.5 - card.right()
                } else {
                    card.x - width * 0.5
                };
                assert!(free >= 0.65 * body, "{at} leaves {:.2} free", free / body);
                assert!(card.x >= MARGIN && card.right() <= width - MARGIN, "{at}");
                assert!(
                    layout.buttons.iter().all(|(_, rect)| !rect.overlaps(&card)),
                    "{at} lies over a button"
                );
            }
        }
    }

    /// The place the camera looks at is drawn at the window's middle, with all
    /// the room it asks for each side of there on the screen, and the
    /// fighters' heads under the top row, at every size. Drawn back, the
    /// camera shows them from head to foot, standing on the floor's line.
    #[test]
    fn the_camera_gets_the_room_it_asks_for() {
        let world = rp::world_frame();
        for (width, height, touch) in WINDOWS {
            let layout = Layout::without_buttons(width, height, touch);
            assert!(layout.floor >= layout.bottom && layout.floor < height);
            for middle in [-0.5, 0.0, 0.3] {
                for (half, near) in [(LEAST_HALF, 0.0), (LEAST_HALF, 1.0), (MOST_HALF, 0.0)] {
                    let camera = Camera {
                        middle,
                        ..camera(half, near)
                    };
                    let frame = layout.fighters_frame(&camera);
                    assert!(frame.origin.y >= layout.top as f64 - 1.0e-9);
                    if near == 0.0 {
                        let feet = frame.origin.y + frame.height;
                        assert!((feet - layout.floor as f64).abs() < 1.0e-9);
                    }
                    let view = layout.view(&camera);
                    let at = |across: f64| {
                        let x = SCENARIO_WIDTH * 0.5 + across * world.height;
                        view.to_screen(rp::Vec2 { x, y: 0.0 }).x
                    };
                    let edge = FIGHTER_SIDE_MARGIN - 1.0e-6;
                    assert!((at(middle) - width as f64 * 0.5).abs() < 1.0e-6);
                    assert!(at(middle - half) >= edge);
                    assert!(at(middle + half) <= width as f64 - edge);
                }
            }
        }
    }

    /// Pushed in on a hard hit, the camera holds the struck head in the
    /// window's middle, and draws the fight larger the farther it has pushed;
    /// where it has not, the view is the calm one.
    #[test]
    fn the_push_holds_the_struck_head_in_the_middle() {
        let on = rp::Vec2 { x: 700.0, y: 120.0 };
        for (width, height, touch) in WINDOWS {
            let layout = Layout::without_buttons(width, height, touch);
            let pushed = |push: f64| {
                let camera = Camera {
                    push,
                    on,
                    ..camera(0.5, 1.0)
                };
                layout.view(&camera)
            };
            let head = pushed(1.0).to_screen(on);
            assert!((head.x - width as f64 * 0.5).abs() < 1.0e-6);
            assert!((head.y - height as f64 * PUSHED_DOWN).abs() < 1.0e-3);
            let scales: Vec<f64> = (0..=10).map(|k| pushed(k as f64 / 10.0).scale).collect();
            assert!(
                scales.windows(2).all(|pair| pair[1] > pair[0]),
                "{scales:?}"
            );
            let largest = scales[10] / scales[0];
            assert!(largest <= PUSHED + 1.0e-9 && largest > 1.2, "{largest}");
            // The struck head stays on the screen with the room round it.
            let half = 0.5 * width as f64 / (scales[10] * rp::world_frame().height);
            assert!(half >= PUSHED_HALF - 1.0e-9, "{width}x{height}: {half}");
        }
    }

    /// A capture leaves out the parts it names, every part for `all`, and
    /// refuses a name it does not know.
    #[test]
    fn a_capture_hides_the_parts_it_names() {
        let mut parts = Parts::ALL;
        assert!(parts.hide("buttons") && parts.hide("chips"));
        assert_eq!(
            parts,
            Parts {
                buttons: false,
                chips: false,
                ..Parts::ALL
            }
        );
        assert!(!parts.hide("keys"));
        for name in Parts::NAMES {
            let mut alone = Parts::ALL;
            assert!(alone.hide(name), "`{name}` is not a part");
            assert_ne!(alone, Parts::ALL);
        }
        assert!(parts.hide("all"));
        assert!(!(parts.title || parts.chips || parts.round || parts.tags));
        assert!(!(parts.buttons || parts.cards));
    }

    /// On a wide screen the fighters are as tall as fits whatever room the
    /// camera asks for, and larger as it comes near; on a phone held upright
    /// they are drawn smaller to make the room.
    #[test]
    fn room_across_shrinks_the_fight_only_where_it_must() {
        let (close, far) = (camera(LEAST_HALF, 0.0), camera(MOST_HALF, 0.0));
        let wide = Layout::without_buttons(1920.0, 945.0, false);
        assert_eq!(wide.fighters_frame(&far), wide.fighters_frame(&close));
        let near = wide.fighters_frame(&camera(LEAST_HALF, 1.0)).height;
        assert!((near / wide.fighters_frame(&close).height - NEAREST).abs() < 1.0e-9);
        let tall = Layout::without_buttons(390.0, 844.0, true);
        assert!(tall.fighters_frame(&far).height < tall.fighters_frame(&close).height);
    }
}
