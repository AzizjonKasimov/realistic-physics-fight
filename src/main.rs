//! Fight: two fighters on the realistic_physics engine, seen from the side
//! and facing each other, each driven by a player's moves (a jab, a cross,
//! steps in and back, and, held, a block, a duck, and a lean back), or the
//! right one by a computer opponent while nobody plays it, over three
//! rounds. The engine does the bodies, how they move, their injuries, the
//! drawing of them, and their sound; this game adds the players' controls,
//! the opponent, the rounds, and the screen around the fight. The browser
//! version sits on the engine's website, under the sandbox
//! (`web/index.html`).

use macroquad::prelude::*;
use realistic_physics as rp;

mod bout;
mod camera;
#[cfg(not(target_arch = "wasm32"))]
mod capture;
mod controls;
mod game;
mod glyphs;
mod hud;
mod opponent;
mod pacing;
mod pads;
mod page;
#[cfg(test)]
mod trial;

use controls::{Act, Button, Controls, Hold, Intents};
use game::{Game, LEFT, RIGHT};
use hud::{Layout, Prompts};
use page::Moment;

fn window_conf() -> Conf {
    #[cfg(not(target_arch = "wasm32"))]
    let (window_width, window_height) = capture::window_size().unwrap_or((1280, 720));
    #[cfg(target_arch = "wasm32")]
    let (window_width, window_height) = (1280, 720);
    Conf {
        window_title: "Realistic Physics: Fight".to_owned(),
        window_width,
        window_height,
        high_dpi: true,
        sample_count: 4,
        ..Conf::default()
    }
}

fn main() {
    // `--version` prints the version the game shows and exits before the
    // window opens.
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::args().skip(1).any(|arg| arg == "--version") {
        println!("{}", game::version_label());
        return;
    }
    // `RP_AIS=FOLDER` has the fighters the AI moves moved by a training
    // run's AIs (its `ais` folder) in place of those built into the engine
    // (`rp::use_ais_from`): for films and checks of AIs not built in yet.
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(folder) = std::env::var("RP_AIS") {
        if let Err(error) = rp::use_ais_from(std::path::Path::new(&folder)) {
            eprintln!("RP_AIS: {error}");
            std::process::exit(2);
        }
    }
    // A capture plays by itself and exits, so nobody needs to see its window.
    #[cfg(not(target_arch = "wasm32"))]
    rp::window::open_quietly(std::env::args().skip(1).any(|arg| arg == "--capture"));
    // What `#[macroquad::main(window_conf)]` would write.
    macroquad::Window::from_config(window_conf(), run());
}

async fn run() {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(request) = capture::request() {
        capture::run(request).await;
        return;
    }
    // A different opponent every visit: what it does follows from the moment
    // the game starts. Its level is the one chosen on the page's start card.
    let seed = (macroquad::miniquad::date::now() * 1000.0) as u64;
    let mut game = Game::chosen(seed, page::chosen_level(), page::chosen_ai_moves());
    let mut controls = Controls::default();
    let mut sound = rp::sound::Player::start();
    let mut shown: Option<Layout> = None;
    let mut pads_shown = None;
    loop {
        // A game that a work session opened behind the other windows has no
        // player yet: the fight stands still, unheard, until somebody picks
        // its window.
        let dt = if rp::window::waits_behind() {
            0.0
        } else {
            get_frame_time().min(0.05) as f64
        };
        let prompts = Prompts {
            left: controls.prompts,
            connected: controls.connected_kind(),
        };
        let mut layout = Layout::new(
            screen_width(),
            screen_height(),
            controls.touch,
            page::has_sandbox(),
            prompts,
        );
        if game.ai_moves() {
            layout = layout.without_holds();
        }
        if game.outcome().is_some() {
            layout = layout.with_choices();
        }
        // A phone's own block, duck, and lean back too (`pads.rs`).
        controls.pads.phone_holds_left_out = game.ai_moves();
        if shown.as_ref() != Some(&layout) {
            page::show_buttons(&layout.buttons);
            shown = Some(layout.clone());
        }
        let intents = controls.read(&layout, &page::pads());
        // Phones that joined from the page's QR code play under the names
        // their players typed.
        let mut names: [Option<String>; 2] = [None, None];
        for (slot, fighter) in controls.pads.phones() {
            if names[fighter].is_none() {
                names[fighter] = Some(page::pad_name(slot).unwrap_or_else(|| "PHONE".to_string()));
            }
        }
        game.set_phones(names);
        if intents.clicked || chosen(&game, &intents).is_some() {
            sound.click();
        }
        if intents.controller {
            page::tell(Moment::Controller);
        }
        let pads_now = (controls.pads.connected(), controls.prompts);
        if pads_shown.as_ref() != Some(&pads_now) {
            page::show_pads(&pads_now.0, pads_now.1);
            pads_shown = Some(pads_now);
        }
        apply(&mut game, &intents);
        let began = page::now_ms();
        let steps = game.advance(dt, |world| sound.hear(world));
        let stepped = page::now_ms();
        page::show_stands(game.stands(LEFT), game.stands(RIGHT));
        rumble(&mut game, &controls);
        sound.play(dt as f32, game.muted, game.running);
        game.blend();
        hud::draw(&game, &layout, controls.held());
        game.restore();
        let drawn = page::now_ms();
        game.worked((drawn - began) / 1000.0);
        page::frame_spent(steps, stepped - began, drawn - stepped);
        next_frame().await;
    }
}

/// Rumbles the controllers of the players who felt something since the last
/// frame: those that play the fighter, the right one only while a second
/// player plays it rather than the computer.
fn rumble(game: &mut Game, controls: &Controls) {
    for feel in game.take_feels() {
        let fighter = feel.fighter();
        if fighter == RIGHT && !game.second_player_plays() {
            continue;
        }
        let (strong, weak, ms) = pads::rumble_for(feel);
        for slot in controls.pads.playing(fighter) {
            page::rumble(slot, strong, weak, ms);
        }
    }
}

/// Which of the two choices of the card that ends a fight the players made
/// this frame, if either: the next fight, or more of this one. A free fight
/// has no end and no such card, and a controller no button for restarting,
/// so while one is paused its button for the next fight starts it too.
fn chosen(game: &Game, intents: &Intents) -> Option<Button> {
    let over = game.outcome().is_some();
    if intents.again && (over || (game.bout.free() && !game.running)) {
        Some(Button::Again)
    } else if intents.keep && over {
        Some(Button::KeepFighting)
    } else {
        None
    }
}

/// Does what the players asked for this frame.
fn apply(game: &mut Game, intents: &Intents) {
    match chosen(game, intents) {
        Some(Button::KeepFighting) => game.keep_fighting(),
        Some(_) => game.restart(),
        None if intents.restart => game.restart(),
        None => {}
    }
    if intents.level {
        game.restart_at(game.level().next());
    }
    if intents.pause {
        game.running = !game.running;
    }
    if intents.mute {
        game.muted = !game.muted;
    }
    if intents.sandbox {
        page::back_to_sandbox();
    }
    for fighter in [LEFT, RIGHT] {
        for act in Act::ALL {
            if intents.acts[fighter][act.index()] {
                game.press(fighter, act);
            }
        }
        // While nobody plays the right fighter, each step gives it what the
        // computer opponent holds instead (`Game::step`).
        for hold in Hold::ALL {
            game.hold(fighter, hold, intents.holds[fighter][hold.index()]);
        }
        let [toward, away] = intents.walks[fighter];
        game.walk(fighter, toward, away);
    }
}
