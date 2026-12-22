//! The screen around the fighters: the game's name and version and its few
//! buttons along the top, the opponent's level among them, the round and its
//! clock with each fighter's clean punches between them, a tag over each
//! fighter saying who plays it, and the left fighter's moves as buttons
//! along the bottom, sized for fingers on a touch screen: its steps, its
//! lean back, and its duck at the left, under a left thumb, and its jab, its
//! cross, and its block at the right, under a right thumb. Each button shows
//! the key that makes its move, or once the player uses a game controller
//! the controller's own button (`glyphs.rs`). A second player's keys are
//! written between them. Between rounds a card gives the score, and once
//! the fight is over a card says how it ended and who won, with a button to
//! fight again and one to keep fighting. The fighters are drawn by the
//! engine (`rp::draw`), as large as fits between the two rows with the room
//! the camera leaves them (`camera.rs`).

use std::sync::atomic::{AtomicU32, Ordering};

use macroquad::prelude::*;
use realistic_physics as rp;
use rp::draw::{with_alpha, Palette};
use rp::scenarios::SCENARIO_WIDTH;

use crate::bout::{self, Count, Outcome, Stage};
use crate::camera::Camera;
use crate::controls::{Act, Button, Hold};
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
/// The height of one row of the fighter's buttons, for a mouse and for
/// fingers; the buttons stand in two rows.
const ROW_HEIGHT: [f32; 2] = [50.0, 54.0];
/// The room between two of the fighter's buttons.
const BUTTON_GAP: f32 = 6.0;
/// The least room left beside the fighters at each side of the window.
const FIGHTER_SIDE_MARGIN: f64 = 12.0;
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
const CHOICE_HEIGHT: f32 = 44.0;
const CHOICE_GAP: f32 = 12.0;
/// The ink of the words on a button filled with the accent colour.
const ON_ACCENT: Color = Color::new(0.10, 0.07, 0.02, 1.0);
/// Every size the HUD writes text at.
const TEXT_SIZES: [f32; 9] = [13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 20.0, 28.0, 34.0];

/// The two lines the fighters are drawn between in a window `height` tall:
/// under the top row of buttons, and over the fighter's buttons.
fn fighters_between(height: f32, touch: bool) -> (f32, f32) {
    let rows = 2.0 * ROW_HEIGHT[usize::from(touch)] + BUTTON_GAP;
    (
        MARGIN + CHIP_HEIGHT + MARGIN + 34.0,
        height - MARGIN - rows - MARGIN,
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
    /// The fighters are drawn between these two lines.
    pub top: f32,
    pub bottom: f32,
    /// Each button and where it is.
    pub buttons: Vec<(Button, Rect)>,
    /// The buttons are sized for fingers and show no keys.
    pub touch: bool,
    /// The window is too narrow for the buttons' longer labels.
    pub narrow: bool,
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
        let (top, bottom) = fighters_between(height, touch);
        buttons.extend(fighter_buttons(width, bottom, touch));
        Layout {
            width,
            height,
            top,
            bottom,
            buttons,
            touch,
            narrow,
            prompts,
        }
    }

    /// The layout of a window without the buttons along its top, which need
    /// the window to measure their labels: for tests of where the fighters
    /// and their buttons stand.
    #[cfg(test)]
    pub fn without_buttons(width: f32, height: f32, touch: bool) -> Layout {
        let (top, bottom) = fighters_between(height, touch);
        Layout {
            width,
            height,
            top,
            bottom,
            buttons: fighter_buttons(width, bottom, touch),
            touch,
            narrow: width < NARROW_WIDTH,
            prompts: Prompts::default(),
        }
    }

    /// The same layout without the buttons for a block, a duck, and a lean
    /// back: for fighters the engine's movement AI moves, which have none
    /// yet (`Game::ai_moves`).
    pub fn without_holds(mut self) -> Layout {
        self.buttons
            .retain(|(button, _)| !matches!(button, Button::Hold(..)));
        self
    }

    /// The same layout with the two buttons of the card that ends a fight,
    /// while it stands.
    pub fn with_choices(self) -> Layout {
        let under = under_the_round(&self);
        self.with_choices_under(under)
    }

    /// `with_choices` for a card that stands no higher than `under`.
    fn with_choices_under(mut self, under: f32) -> Layout {
        let (_, choices) = self.ending(under);
        self.buttons.extend(choices);
        self
    }

    /// Where the card that ends a fight stands, no higher than `under`, and
    /// its two buttons. It stands in one place however the camera follows
    /// the fighters meanwhile: a button that moved would be missed.
    fn ending(&self, under: f32) -> (Rect, [(Button, Rect); 2]) {
        let wide = ENDING_WIDTH.min(self.width - 2.0 * MARGIN);
        let tall = 2.0 * CARD_PAD.y + lines_tall(&ENDING_TEXT) + CHOICE_GAP + CHOICE_HEIGHT;
        let card = card_place(self, &Camera::default(), wide, tall, under);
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

    /// Where the scenarios' body frame is drawn: the fighters as large as
    /// fits between the top row and the fighter's buttons, with the room
    /// `camera` leaves them each side of the ring's middle, which is drawn
    /// at the window's middle, standing just above the buttons.
    pub fn fighters_frame(&self, camera: &Camera) -> rp::BodyFrame {
        let between =
            rp::body_frame_between(self.width as f64, self.top as f64, self.bottom as f64);
        let world = rp::world_frame();
        let width = self.width as f64;
        let room = (width - 2.0 * FIGHTER_SIDE_MARGIN).max(1.0);
        let across = 2.0 * camera.half * world.height;
        let scale = (between.height / world.height).min(room / across);
        rp::BodyFrame {
            origin: rp::Vec2 {
                x: width * 0.5 + (world.origin.x - SCENARIO_WIDTH * 0.5) * scale,
                y: self.bottom as f64 - world.height * scale,
            },
            height: world.height * scale,
        }
    }

    /// How the world is drawn in this window, with the room `camera` leaves
    /// the fighters.
    pub fn view(&self, camera: &Camera) -> rp::View {
        rp::View::fitting(rp::world_frame(), self.fighters_frame(camera))
    }
}

/// The left fighter's buttons in a window `width` wide, under the line
/// `bottom` the fighters stand on: at the left its lean back over its step
/// back, its duck, and its step in, laid out as W over A S D; at the right
/// its jab, its cross, and its block, each as tall as both rows.
fn fighter_buttons(width: f32, bottom: f32, touch: bool) -> Vec<(Button, Rect)> {
    let tall = ROW_HEIGHT[usize::from(touch)];
    let each = ((width * 0.5 - MARGIN - 2.0 * BUTTON_GAP - 8.0) / 3.0).clamp(48.0, 118.0);
    let (upper, lower) = (bottom + MARGIN, bottom + MARGIN + tall + BUTTON_GAP);
    let from_left = |column: f32| MARGIN + column * (each + BUTTON_GAP);
    let from_right = |column: f32| width - MARGIN - each - column * (each + BUTTON_GAP);
    let both_rows = 2.0 * tall + BUTTON_GAP;
    vec![
        (
            Button::Hold(LEFT, Hold::Lean),
            Rect::new(from_left(1.0), upper, each, tall),
        ),
        (
            Button::Act(LEFT, Act::StepOut),
            Rect::new(from_left(0.0), lower, each, tall),
        ),
        (
            Button::Hold(LEFT, Hold::Duck),
            Rect::new(from_left(1.0), lower, each, tall),
        ),
        (
            Button::Act(LEFT, Act::StepIn),
            Rect::new(from_left(2.0), lower, each, tall),
        ),
        (
            Button::Act(LEFT, Act::Jab),
            Rect::new(from_right(2.0), upper, each, both_rows),
        ),
        (
            Button::Act(LEFT, Act::Cross),
            Rect::new(from_right(1.0), upper, each, both_rows),
        ),
        (
            Button::Hold(LEFT, Hold::Block),
            Rect::new(from_right(0.0), upper, each, both_rows),
        ),
    ]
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
    let floor_y = rp::draw::ground_on_screen(&game.world, view, layout.height);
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
    rp::draw::draw_background(&scene);
    set_camera(&rp::draw::WorldCamera::of(view));
    rp::draw::draw_body_layers(&scene);
    rp::draw::draw_effects(&scene);
    set_default_camera();
    // A card between rounds, during a count, or at the end stands where the
    // tags are.
    let carded = parts.cards
        && (matches!(game.bout.stage(), Stage::Break(_))
            || game.bout.count().is_some()
            || game.outcome().is_some());
    if parts.tags && !carded {
        draw_tags(game, view, &palette);
    }
    if parts.title {
        draw_title(layout, &palette);
    }
    if parts.round {
        draw_round(game, layout, &palette);
    }
    for &(button, rect) in &layout.buttons {
        let shown = match button {
            Button::Act(..) | Button::Hold(..) => parts.buttons,
            // Drawn with their card (`draw_ending`).
            Button::Again | Button::KeepFighting => false,
            _ => parts.chips,
        };
        if shown {
            draw_button(game, layout, button, rect, held.contains(&button), &palette);
        }
    }
    if !layout.touch && parts.buttons {
        draw_second_players_keys(layout, &palette);
    }
    if !parts.cards {
        return;
    }
    if let Stage::Break(round) = game.bout.stage() {
        draw_break(game, layout, round, &palette);
    }
    if let Some(count) = game.bout.count() {
        draw_count(game, layout, count, &palette);
    }
    if let Some((outcome, since)) = game.outcome() {
        draw_ending(game, layout, outcome, since, held, &palette);
    }
    if !game.running {
        draw_paused(game, layout, &palette);
    }
}

/// How long the card that ends a fight takes to show, in seconds.
const ENDING_FADE_SECONDS: f64 = 0.25;

/// Who plays the right fighter, as the screen names it: a phone's player by
/// the name typed on the phone.
fn right_fighter(game: &Game) -> String {
    if let Some(name) = game.phone_name(RIGHT) {
        name.to_string()
    } else if game.second_player_plays() {
        "PLAYER 2".to_string()
    } else {
        "THE OPPONENT".to_string()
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
    let [title_size, result_size, detail_size] = ENDING_TEXT;
    let lines = [
        (title, title_size, palette.tool_accent),
        (result.as_str(), result_size, palette.hud_text),
        (detail.as_str(), detail_size, palette.hud_text),
    ];
    let (card, choices) = layout.ending(under_the_round(layout));
    draw_card_at(card, &lines, shown, 0.92, palette);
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
    let who = if count.down == LEFT {
        game.phone_name(LEFT).map_or_else(
            || "YOU ARE DOWN".to_string(),
            |name| format!("{name} IS DOWN"),
        )
    } else {
        format!("{} IS DOWN", right_fighter(game))
    };
    let knockdowns = game.bout.knockdowns()[count.down];
    let which = format!(
        "knockdown {knockdowns} of {}{}",
        bout::KNOCKDOWNS_STOP_IT,
        if count.up {
            ", up: the count goes to eight"
        } else {
            ""
        }
    );
    let lines = [
        (number.as_str(), 34.0, palette.tool_accent),
        (who.as_str(), 18.0, palette.hud_text),
        (which.as_str(), 15.0, palette.hud_muted),
    ];
    draw_card(game, layout, &lines, palette);
}

/// The card between two rounds: the round that ended, each fighter's clean
/// punches in it, and when the next begins.
fn draw_break(game: &Game, layout: &Layout, round: u32, palette: &Palette) {
    let [yours, theirs] = game.bout.clean_in(round);
    let you = game.phone_name(LEFT).unwrap_or("YOU");
    let opponent = if let Some(name) = game.phone_name(RIGHT) {
        name
    } else if game.second_player_plays() {
        "PLAYER 2"
    } else {
        "OPPONENT"
    };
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
    draw_card(game, layout, &lines, palette);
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

/// Where a card `wide` by `tall` stands: in the room above the fighters where
/// there is room for it, as on a phone held upright, and otherwise under the
/// line `under`, over the top of the fight, clear of a fighter lying on the
/// floor.
fn card_place(layout: &Layout, camera: &Camera, wide: f32, tall: f32, under: f32) -> Rect {
    let above = layout.fighters_frame(camera).origin.y as f32 - layout.top;
    let y = if above >= tall + 2.0 * MARGIN {
        layout.top + (above - tall) * 0.5
    } else {
        under
    };
    Rect::new((layout.width - wide) * 0.5, y, wide, tall)
}

/// A card of `lines`, each a text, its size, and its colour, as large as they
/// need.
fn draw_card(game: &Game, layout: &Layout, lines: &[(&str, f32, Color)], palette: &Palette) {
    let widest = lines
        .iter()
        .map(|&(text, size, _)| measure_text(text, None, size as u16, 1.0).width)
        .fold(0.0, f32::max);
    let sizes: Vec<f32> = lines.iter().map(|&(_, size, _)| size).collect();
    let place = card_place(
        layout,
        &game.camera,
        widest + 2.0 * CARD_PAD.x,
        lines_tall(&sizes) + 2.0 * CARD_PAD.y,
        under_the_round(layout),
    );
    draw_card_at(place, lines, 1.0, 0.85, palette);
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

/// The game's name and version, and the engine's beside it where there is
/// room before the buttons along the top.
fn draw_title(layout: &Layout, palette: &Palette) {
    let (title, engine) = title_texts();
    let w = chip_width_at(&title, 17.0);
    draw_chip(
        MARGIN,
        MARGIN,
        w,
        &title,
        palette.tool_accent,
        palette,
        17.0,
    );
    if title_end(layout) > MARGIN + w {
        draw_chip(
            MARGIN + w + 6.0,
            MARGIN,
            chip_width_at(&engine, 14.0),
            &engine,
            with_alpha(palette.hud_border, 0.0),
            palette,
            14.0,
        );
    }
}

/// The game's title chip's text and the engine's.
fn title_texts() -> (String, String) {
    (
        format!("FIGHT {}", version_label()),
        format!("engine {}", rp::version_label()),
    )
}

/// Where the title chips end along the top: after the engine's where it
/// fits before the buttons, else after the game's.
fn title_end(layout: &Layout) -> f32 {
    let (title, engine) = title_texts();
    let after_title = MARGIN + chip_width_at(&title, 17.0);
    let after_engine = after_title + 6.0 + chip_width_at(&engine, 14.0);
    if after_engine + 6.0 <= top_buttons_start(layout) {
        after_engine
    } else {
        after_title
    }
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

/// Where the round's chip stands: in the top row between the title and the
/// buttons where it fits, else in a row of its own under it, as on a phone
/// held upright. It is as wide as its longest text needs, so that it stays
/// put as the clock and the counts change.
fn round_chip(layout: &Layout) -> Rect {
    let measure = |text: &str, size: f32| measure_text(text, None, size as u16, 1.0).width;
    let w = measure("ROUND 3/3  0:59", ROUND_TEXT) + 2.0 * measure("88", COUNT_TEXT) + 48.0;
    let (from, to) = (title_end(layout) + 8.0, top_buttons_start(layout) - 8.0);
    if to - from >= w {
        let x = ((layout.width - w) * 0.5).clamp(from, to - w);
        Rect::new(x, MARGIN, w, CHIP_HEIGHT)
    } else {
        let x = (layout.width - w) * 0.5;
        Rect::new(x, MARGIN + CHIP_HEIGHT + 6.0, w, CHIP_HEIGHT)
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
        FIGHTERS[RIGHT],
    );
}

/// The height of the tag over each fighter's head, and the least room
/// between two tags.
const TAG_HEIGHT: f32 = 24.0;
const TAG_GAP: f32 = 6.0;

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
    let text = match fighter {
        LEFT => "YOU",
        _ if game.second_player_plays() => "PLAYER 2",
        _ if game.level() == Level::Dummy => "DUMMY",
        _ => "OPPONENT",
    };
    game.phone_name(fighter).unwrap_or(text)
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
fn draw_tags(game: &Game, view: rp::View, palette: &Palette) {
    let size = 16.0;
    let w = [LEFT, RIGHT]
        .map(|fighter| measure_text(tag_name(game, fighter), None, size as u16, 1.0).width)
        .into_iter()
        .fold(0.0, f32::max)
        + 18.0;
    let mut tags: Vec<Tag> = Vec::new();
    for fighter in [LEFT, RIGHT] {
        let Some(top) = head_top(&game.world, fighter) else {
            continue;
        };
        let at = view.to_screen(top);
        let stamina = game
            .world
            .fighter_stamina(fighter)
            .map_or(1.0, |stamina| stamina.both()) as f32;
        tags.push(Tag {
            text: tag_name(game, fighter).to_string(),
            accent: FIGHTERS[fighter],
            x: at.x as f32 - w * 0.5,
            y: at.y as f32 - TAG_HEIGHT - STAMINA_GAP - STAMINA_HEIGHT - 10.0,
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
        Button::Hold(_, Hold::Block) => ("BLOCK", "L", None),
        Button::Hold(_, Hold::Duck) => ("DUCK", "S", None),
        Button::Hold(_, Hold::Lean) => (if narrow { "LEAN" } else { "LEAN BACK" }, "W", None),
        _ => ("", "", None),
    }
}

/// The button of a game controller of `kind` that makes a fighter's move:
/// the D-pad's way for a step (toward the other fighter is right for the
/// left fighter), a lean back (up), or a duck (down); the left trigger for a
/// jab, the right one for a cross, and the right shoulder for a block.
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
        Button::Hold(_, Hold::Lean) => Glyph::DPad(Way::Up),
        Button::Hold(_, Hold::Duck) => Glyph::DPad(Way::Down),
        Button::Act(_, Act::Jab) => Glyph::Named(kind.jab_name()),
        Button::Act(_, Act::Cross) => Glyph::Named(kind.cross_name()),
        Button::Hold(_, Hold::Block) => Glyph::Named(kind.block_name()),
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
        Button::Hold(fighter, Hold::Block) => (fighter, palette.tool_accent),
        Button::Act(fighter, _) | Button::Hold(fighter, _) => (fighter, palette.hud_border),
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
    let mut lines = vec!["PLAYER 2 PLAYS THE RIGHT FIGHTER"];
    // A fighter the AI moves has no block, duck, or lean back, so its layout
    // has no button for them.
    if rect_of(Button::Hold(LEFT, Hold::Block)).is_some() {
        lines.extend([
            "ARROWS  step, lean back, duck",
            ",  jab     .  cross     /  block",
        ]);
    } else {
        lines.extend(["ARROWS  step", ",  jab     .  cross"]);
    }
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
        Button::Level
        | Button::Again
        | Button::KeepFighting
        | Button::Act(..)
        | Button::Hold(..) => ("", "", ""),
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

    const WINDOWS: [(f32, f32, bool); 4] = [
        (1280.0, 720.0, false),
        (800.0, 600.0, false),
        (390.0, 844.0, true),
        (844.0, 390.0, true),
    ];

    /// The left fighter has a button for each of its seven moves, all on
    /// the screen under the fighters, none over another, at every size.
    #[test]
    fn every_move_has_a_button_of_its_own() {
        for (width, height, touch) in WINDOWS {
            let layout = Layout::without_buttons(width, height, touch);
            let mut wanted: Vec<Button> = Act::ALL
                .into_iter()
                .map(|act| Button::Act(LEFT, act))
                .chain(Hold::ALL.into_iter().map(|hold| Button::Hold(LEFT, hold)))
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
    /// of its own under it.
    #[test]
    fn the_ending_cards_two_buttons_are_easy_to_press() {
        let chip_rows = [1.0, 2.0].map(|rows| MARGIN + rows * (CHIP_HEIGHT + 6.0));
        for (width, height, touch) in WINDOWS.into_iter().chain([(320.0, 568.0, true)]) {
            for under in chip_rows {
                let layout =
                    Layout::without_buttons(width, height, touch).with_choices_under(under);
                let (card, choices) = layout.ending(under);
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

    /// The fighters stand on the line above their buttons, the ring's
    /// middle at the window's middle, with all the room the camera asks
    /// for on the screen, at every size.
    #[test]
    fn the_ring_is_drawn_in_the_middle_with_the_cameras_room() {
        let world = rp::world_frame();
        for (width, height, touch) in WINDOWS {
            let layout = Layout::without_buttons(width, height, touch);
            for half in [LEAST_HALF, MOST_HALF] {
                let camera = Camera { half };
                let frame = layout.fighters_frame(&camera);
                assert!((frame.origin.y + frame.height - layout.bottom as f64).abs() < 1.0e-9);
                assert!(frame.height <= (layout.bottom - layout.top) as f64 + 1.0e-9);
                let view = layout.view(&camera);
                let at = |x: f64| view.to_screen(rp::Vec2 { x, y: 0.0 }).x;
                let middle = SCENARIO_WIDTH * 0.5;
                assert!((at(middle) - width as f64 * 0.5).abs() < 1.0e-6);
                assert!(at(middle - half * world.height) >= FIGHTER_SIDE_MARGIN - 1.0e-6);
                assert!(
                    at(middle + half * world.height) <= width as f64 - FIGHTER_SIDE_MARGIN + 1.0e-6
                );
            }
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
    /// camera asks for; on a phone held upright they are drawn smaller to
    /// make it.
    #[test]
    fn room_across_shrinks_the_fight_only_where_it_must() {
        let (near, far) = (Camera { half: LEAST_HALF }, Camera { half: MOST_HALF });
        let wide = Layout::without_buttons(1280.0, 720.0, false);
        assert_eq!(wide.fighters_frame(&far), wide.fighters_frame(&near));
        let tall = Layout::without_buttons(390.0, 844.0, true);
        assert!(tall.fighters_frame(&far).height < tall.fighters_frame(&near).height);
    }
}
