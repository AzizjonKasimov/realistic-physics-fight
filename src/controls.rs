//! The players' keys and buttons, read once a frame into what they ask for.
//!
//! Each fighter has five moves (the user, 2027-01-01: "I hate when games have too
//! many buttons so maybe we can merge jab and cross buttons", "I actually meant
//! to have a button for blocking", "rename the step in and out buttons"). Two are
//! pressed: a punch, with the arm the AI that moves the fighter takes, and a kick. With down held the punch goes
//! to his body, and else to his head (the user, 2027-01-02: "I still want to be able to do body hits as well").
//! One is held: a block, which his arms hold until it is let go. Two are steps, to
//! the left of the screen and to its right, for the fighters may change sides: a
//! press takes one at once, and held, the fighter keeps stepping, a step at a
//! time, until it is let go, on a key, a button, or a controller alike.
//!
//! The left fighter's player steps with the left hand on A and D (left and right)
//! and has the right on J, K and L (punch, kick, block), and down is S. A second player takes the
//! right fighter with the arrows and comma, full stop and slash, or
//! 1, 2 and 3 on the number pad (punch, kick, block). On the screen the left
//! fighter's moves are buttons too, for a mouse or for fingers: its steps at the
//! bottom left, under a left thumb, and its punch, kick and block at the bottom
//! right, under a right thumb; every finger on the screen counts. Game controllers
//! drive either fighter alongside all of these (`pads.rs`).

use macroquad::prelude::*;

use crate::game::LEFT;
use crate::hud::Layout;
use crate::pads::{Pad, PadIntents, PadKind, Pads};

/// A move a fighter makes once each time its key or button is pressed; a
/// step's key or button held also keeps it stepping (`Intents::walks`), and the
/// block's keeps its arms up (`Intents::blocks`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// A punch at his head, with whichever arm the AI that moves him chooses.
    Punch,
    /// A kick, with whichever leg it chooses.
    Kick,
    /// His arms stop what comes at him, for as long as it is held.
    Block,
    /// A step to the left of the screen, and one to its right, whichever way he
    /// faces.
    Left,
    Right,
    /// A punch at his body: the punch's key with down held (`DOWN_KEYS`), or the lower half of its button.
    Body,
}

impl Act {
    pub const ALL: [Act; 6] = [
        Act::Punch,
        Act::Kick,
        Act::Block,
        Act::Left,
        Act::Right,
        Act::Body,
    ];
    pub const COUNT: usize = Act::ALL.len();
    /// The ones with a button and a key of their own, which the first five are.
    pub const BUTTONS: usize = 5;
    /// The ones that strike.
    #[cfg(test)]
    pub const STRIKES: [Act; 3] = [Act::Punch, Act::Body, Act::Kick];

    /// Its place in [`Act::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The name scripts and the page know it by.
    pub fn name(self) -> &'static str {
        match self {
            Act::Punch => "punch",
            Act::Kick => "kick",
            Act::Block => "block",
            Act::Left => "left",
            Act::Right => "right",
            Act::Body => "body",
        }
    }
}

/// A button on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// A fighter's move: 0 the left fighter's, 1 the right's.
    Act(usize, Act),
    Pause,
    Restart,
    Sound,
    /// Back to the sandbox's page, in the browser.
    Sandbox,
    /// The computer opponent's level: a press starts a fight against the
    /// next level.
    Level,
    /// The two buttons of the card that ends a fight: the next fight, and
    /// more of this one.
    Again,
    KeepFighting,
}

/// The keys for each fighter's moves, in [`Act::ALL`]'s order, the left
/// fighter's first.
pub const ACT_KEYS: [[&[KeyCode]; Act::COUNT]; 2] = [
    [
        &[KeyCode::J],
        &[KeyCode::K],
        &[KeyCode::L],
        &[KeyCode::A],
        &[KeyCode::D],
        &[],
    ],
    [
        &[KeyCode::Comma, KeyCode::Kp1],
        &[KeyCode::Period, KeyCode::Kp2],
        &[KeyCode::Slash, KeyCode::Kp3],
        &[KeyCode::Left],
        &[KeyCode::Right],
        &[],
    ],
];

/// Each fighter's key for down, the left one's first: held, his punch is at the other's body.
pub const DOWN_KEYS: [KeyCode; 2] = [KeyCode::S, KeyCode::Down];

/// What the players asked for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intents {
    /// The moves pressed for, by fighter, in [`Act::ALL`]'s order.
    pub acts: [[bool; Act::COUNT]; 2],
    /// A step held to the left, and one to the right, by fighter, on its key,
    /// its button, or a controller: the fighter keeps stepping while it is
    /// held.
    pub walks: [[bool; 2]; 2],
    /// The block held, by fighter: his arms stay up until it is let go.
    pub blocks: [bool; 2],
    pub pause: bool,
    pub restart: bool,
    /// The next fight, once this one is over: the card's button for it, or a
    /// controller's bottom face button.
    pub again: bool,
    /// More of this fight, once it is over: the card's button for it, its
    /// key, or a controller's right face button.
    pub keep: bool,
    pub mute: bool,
    pub sandbox: bool,
    /// A fight against the opponent's next level.
    pub level: bool,
    /// One of the game's own buttons or keys was pressed, which clicks.
    pub clicked: bool,
    /// A game controller pressed something for a fighter.
    pub controller: bool,
}

/// The players' keys, buttons, and controllers from one frame to the next.
#[derive(Debug, Default)]
pub struct Controls {
    /// The buttons held down last frame: a button counts as pressed on the
    /// frame a finger or the mouse first comes down on it.
    held: Vec<Button>,
    /// The screen has been touched, so the buttons are sized for fingers
    /// and show no keys.
    pub touch: bool,
    /// The controllers connected, and the fighter each plays.
    pub pads: Pads,
    /// The kind of controller the left fighter's player last used, whose
    /// buttons the screen shows; none once a key of theirs is pressed.
    pub prompts: Option<PadKind>,
}

impl Controls {
    /// The buttons held down now, drawn pressed.
    pub fn held(&self) -> &[Button] {
        &self.held
    }

    /// Whose buttons the screen shows for a second player and in its texts:
    /// the controller the left fighter's player uses, else the first
    /// controller connected, if any is. A phone is never one: it has no
    /// buttons the screen could name.
    pub fn connected_kind(&self) -> Option<PadKind> {
        self.prompts.or_else(|| {
            self.pads
                .connected()
                .into_iter()
                .map(|(_, kind, _)| kind)
                .find(|&kind| kind != PadKind::Phone)
        })
    }

    /// Reads this frame's keys, the buttons under each finger, or under the
    /// mouse while its button is down, and the controllers connected now
    /// (`pads`).
    pub fn read(&mut self, layout: &Layout, pads: &[Pad]) -> Intents {
        let touches = touches();
        if !touches.is_empty() {
            self.touch = true;
        }
        let mut pointers: Vec<Vec2> = touches
            .iter()
            .filter(|touch| !matches!(touch.phase, TouchPhase::Ended | TouchPhase::Cancelled))
            // Touches come in the screen's own pixels, not the page's (the
            // mouse comes divided already): on a phone with three to a page
            // pixel, every finger missed its button.
            .map(|touch| touch.position / macroquad::miniquad::window::dpi_scale())
            .collect();
        if touches.is_empty() && is_mouse_button_down(MouseButton::Left) {
            pointers.push(mouse_position().into());
        }
        let held: Vec<Button> = pointers
            .iter()
            .filter_map(|&at| layout.button_at(at))
            .collect();
        let pressed: Vec<Button> = held
            .iter()
            .copied()
            .filter(|button| !self.held.contains(button))
            .collect();
        self.held = held;
        let keys = Keys {
            pressed: |key| is_key_pressed(key),
            down: |key| is_key_down(key),
        };
        let from_pads = self.pads.read(pads);
        self.prompts = prompts_after(self.prompts, left_keys_pressed(&keys), from_pads.used[LEFT]);
        intents_from(&self.held, &pressed, &keys, &from_pads)
    }
}

/// Whose buttons the screen shows for the left fighter after a frame:
/// a controller's once it is used for it, the keys once one of its keys is
/// pressed, the controller winning a frame with both.
pub fn prompts_after(
    was: Option<PadKind>,
    keys_pressed: bool,
    pad_used: Option<PadKind>,
) -> Option<PadKind> {
    match (pad_used, keys_pressed) {
        (Some(kind), _) => Some(kind),
        (None, true) => None,
        (None, false) => was,
    }
}

/// Whether one of the left fighter's own keys went down this frame.
pub fn left_keys_pressed<P: Fn(KeyCode) -> bool, D: Fn(KeyCode) -> bool>(
    keys: &Keys<P, D>,
) -> bool {
    ACT_KEYS[LEFT]
        .iter()
        .flat_map(|keys| keys.iter())
        .any(|&key| (keys.pressed)(key))
}

/// How the keyboard stands this frame.
pub struct Keys<P: Fn(KeyCode) -> bool, D: Fn(KeyCode) -> bool> {
    /// A key went down this frame.
    pub pressed: P,
    /// A key is down.
    pub down: D,
}

/// What the buttons `held` (`pressed` of them just now), the keys, and the
/// controllers (`pads`) ask for.
pub fn intents_from<P: Fn(KeyCode) -> bool, D: Fn(KeyCode) -> bool>(
    held: &[Button],
    pressed: &[Button],
    keys: &Keys<P, D>,
    pads: &PadIntents,
) -> Intents {
    let mut intents = Intents::default();
    for fighter in 0..2 {
        for act in Act::ALL {
            intents.acts[fighter][act.index()] = pressed.contains(&Button::Act(fighter, act))
                || ACT_KEYS[fighter][act.index()]
                    .iter()
                    .any(|&key| (keys.pressed)(key))
                || pads.acts[fighter][act.index()];
        }
        let acts = &mut intents.acts[fighter];
        if acts[Act::Punch.index()] && ((keys.down)(DOWN_KEYS[fighter]) || pads.down[fighter]) {
            (acts[Act::Punch.index()], acts[Act::Body.index()]) = (false, true);
        }
        let held = |act: Act| {
            held.contains(&Button::Act(fighter, act))
                || ACT_KEYS[fighter][act.index()]
                    .iter()
                    .any(|&key| (keys.down)(key))
        };
        // A step's key or button held keeps the fighter stepping, as a
        // controller's direction held does. Its press above takes the first
        // step even when the key comes back up before the fight's next step.
        let [left, right] = pads.walks[fighter];
        intents.walks[fighter] = [left || held(Act::Left), right || held(Act::Right)];
        intents.blocks[fighter] = pads.blocks[fighter] || held(Act::Block);
    }
    intents.pause = pressed.contains(&Button::Pause)
        || (keys.pressed)(KeyCode::Space)
        || (keys.pressed)(KeyCode::P)
        || pads.pause;
    intents.restart = pressed.contains(&Button::Restart) || (keys.pressed)(KeyCode::R);
    intents.again = pressed.contains(&Button::Again) || pads.again;
    intents.keep =
        pressed.contains(&Button::KeepFighting) || (keys.pressed)(KeyCode::F) || pads.keep;
    intents.mute = pressed.contains(&Button::Sound) || (keys.pressed)(KeyCode::M);
    intents.sandbox = pressed.contains(&Button::Sandbox) || (keys.pressed)(KeyCode::Escape);
    intents.level = pressed.contains(&Button::Level);
    intents.clicked = intents.pause || intents.restart || intents.mute || intents.level;
    intents.controller = pads.used.iter().any(Option::is_some);
    intents
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pads::tests::{pad, phone, pulled, STILL};
    use crate::pads::{standard, Pad};

    /// A phone never names the buttons the screen shows for a second
    /// player, having none: with only phones connected, the keys' texts
    /// stay, and a controller connected beside them names its own.
    #[test]
    fn a_phone_never_names_the_screens_buttons() {
        let mut controls = Controls::default();
        controls.pads.read(&[phone(32, LEFT, &[])]);
        assert_eq!(controls.connected_kind(), None);
        controls
            .pads
            .read(&[phone(32, LEFT, &[]), pad(0, PadKind::Xbox, &[], STILL)]);
        assert_eq!(controls.connected_kind(), Some(PadKind::Xbox));
    }

    /// What the buttons and the keys ask for, with no controller connected.
    fn intents_from<P: Fn(KeyCode) -> bool, D: Fn(KeyCode) -> bool>(
        held: &[Button],
        pressed: &[Button],
        keys: &Keys<P, D>,
    ) -> Intents {
        super::intents_from(held, pressed, keys, &PadIntents::default())
    }

    /// What the controllers connected now (`pads`) ask for, after the
    /// frames `seen` already read, with no key down: through the same path
    /// as the keys.
    fn from_pads(seen: &mut Pads, pads: &[Pad]) -> Intents {
        super::intents_from(&[], &[], &keys(&[], &[]), &seen.read(pads))
    }

    fn keys(
        pressed: &[KeyCode],
        down: &[KeyCode],
    ) -> Keys<impl Fn(KeyCode) -> bool, impl Fn(KeyCode) -> bool> {
        let (pressed, down) = (pressed.to_vec(), down.to_vec());
        Keys {
            pressed: move |key| pressed.contains(&key),
            down: move |key| down.contains(&key),
        }
    }

    /// The moves `intents` asks of `fighter`.
    fn asked(intents: &Intents, fighter: usize) -> Vec<Act> {
        Act::ALL
            .into_iter()
            .filter(|act| intents.acts[fighter][act.index()])
            .collect()
    }

    /// The left fighter steps on A and D, punches on J, kicks on K and blocks
    /// on L, and none of its keys move the right fighter.
    #[test]
    fn the_left_fighter_answers_a_d_j_k_and_l() {
        for (key, act) in [
            (KeyCode::J, Act::Punch),
            (KeyCode::K, Act::Kick),
            (KeyCode::L, Act::Block),
            (KeyCode::A, Act::Left),
            (KeyCode::D, Act::Right),
        ] {
            let intents = intents_from(&[], &[], &keys(&[key], &[]));
            assert_eq!(asked(&intents, 0), [act], "{key:?}");
            assert_eq!(asked(&intents, 1), [], "{key:?}");
        }
    }

    /// The right fighter steps on the arrows, the way each points, and punches,
    /// kicks and blocks on comma, full stop and slash, or the number pad's 1, 2
    /// and 3.
    #[test]
    fn the_right_fighter_answers_the_arrows_and_its_three_keys() {
        for (key, act) in [
            (KeyCode::Comma, Act::Punch),
            (KeyCode::Kp1, Act::Punch),
            (KeyCode::Period, Act::Kick),
            (KeyCode::Kp2, Act::Kick),
            (KeyCode::Slash, Act::Block),
            (KeyCode::Kp3, Act::Block),
            (KeyCode::Left, Act::Left),
            (KeyCode::Right, Act::Right),
        ] {
            let intents = intents_from(&[], &[], &keys(&[key], &[]));
            assert_eq!(asked(&intents, 1), [act], "{key:?}");
            assert_eq!(asked(&intents, 0), [], "{key:?}");
        }
    }

    /// With down held, on either half of the keyboard, a controller's stick or D-pad, or a phone, a punch is at the other's
    /// body, and in place of the one at his head; down alone asks for nothing.
    #[test]
    fn a_punch_with_down_held_is_at_the_body() {
        for (fighter, punch, down) in [
            (0, KeyCode::J, KeyCode::S),
            (1, KeyCode::Comma, KeyCode::Down),
            (1, KeyCode::Kp1, KeyCode::Down),
        ] {
            let intents = intents_from(&[], &[], &keys(&[punch], &[punch, down]));
            assert_eq!(asked(&intents, fighter), [Act::Body], "{punch:?}");
            assert_eq!(asked(&intents, 1 - fighter), [], "{punch:?}");
            let intents = intents_from(&[], &[], &keys(&[down], &[down]));
            assert_eq!(asked(&intents, fighter), [], "{down:?}");
        }
        let xbox =
            |buttons: &[u32], down: f32| pad(0, PadKind::Xbox, buttons, [0.0, down, 0.0, 0.0]);
        for (still, held) in [
            (
                xbox(&[], 0.0),
                xbox(&[standard::LEFT, standard::PAD_DOWN], 0.0),
            ),
            (xbox(&[], 0.9), xbox(&[standard::LEFT], 0.9)),
            (
                phone(32, LEFT, &[]),
                phone(32, LEFT, &[standard::LEFT, standard::PAD_DOWN]),
            ),
        ] {
            let mut seen = Pads::default();
            assert_eq!(asked(&from_pads(&mut seen, &[still]), 0), []);
            assert_eq!(
                asked(&from_pads(&mut seen, &[held]), 0),
                [Act::Body],
                "{held:?}"
            );
        }
    }

    /// A strike's button makes it once, as it is pressed.
    #[test]
    fn a_strikes_button_makes_it_once() {
        for act in Act::STRIKES {
            let held = [Button::Act(0, act)];
            let pressed = intents_from(&held, &held, &keys(&[], &[]));
            assert_eq!(asked(&pressed, 0), [act]);
            let still_held = intents_from(&held, &[], &keys(&[], &[]));
            assert_eq!(asked(&still_held, 0), []);
        }
    }

    /// A step's key or button held asks to keep stepping, as a controller's
    /// direction held does, its press taking the first step at once; the
    /// friend's arrows walk the right fighter, and a step let go walks no
    /// more.
    #[test]
    fn a_step_key_or_button_held_keeps_stepping() {
        let down = intents_from(&[], &[], &keys(&[KeyCode::D], &[KeyCode::D]));
        assert_eq!(asked(&down, 0), [Act::Right]);
        assert_eq!(down.walks, [[false, true], [false, false]]);
        let held = intents_from(&[], &[], &keys(&[], &[KeyCode::D]));
        assert_eq!(asked(&held, 0), [], "a key held presses once");
        assert_eq!(held.walks, [[false, true], [false, false]]);
        for (key, walks) in [
            (KeyCode::A, [[true, false], [false, false]]),
            (KeyCode::Left, [[false, false], [true, false]]),
            (KeyCode::Right, [[false, false], [false, true]]),
        ] {
            let intents = intents_from(&[], &[], &keys(&[], &[key]));
            assert_eq!(intents.walks, walks, "{key:?}");
        }
        let left = [Button::Act(0, Act::Left)];
        let touched = intents_from(&left, &left, &keys(&[], &[]));
        assert_eq!(asked(&touched, 0), [Act::Left]);
        assert_eq!(touched.walks[0], [true, false]);
        let still = intents_from(&left, &[], &keys(&[], &[]));
        assert_eq!(asked(&still, 0), [], "a button held presses once");
        assert_eq!(still.walks[0], [true, false]);
        let right = [Button::Act(0, Act::Right)];
        assert_eq!(
            intents_from(&right, &[], &keys(&[], &[])).walks[0],
            [false, true]
        );
        let let_go = intents_from(&[], &[], &keys(&[], &[]));
        assert_eq!(let_go.walks, [[false; 2]; 2]);
    }

    /// The block is up for as long as it is held, on its key, its button, or a
    /// controller, for the fighter it is held for, and down once it is let go.
    #[test]
    fn a_block_is_up_for_as_long_as_it_is_held() {
        for (key, blocks) in [
            (KeyCode::L, [true, false]),
            (KeyCode::Slash, [false, true]),
            (KeyCode::Kp3, [false, true]),
        ] {
            let held = intents_from(&[], &[], &keys(&[], &[key]));
            assert_eq!(held.blocks, blocks, "{key:?}");
            assert_eq!(held.walks, [[false; 2]; 2], "{key:?}");
        }
        let button = [Button::Act(0, Act::Block)];
        let held = intents_from(&button, &[], &keys(&[], &[]));
        assert_eq!(held.blocks, [true, false]);
        let mut seen = Pads::default();
        let l1 = pad(0, PadKind::PlayStation, &[standard::L1], STILL);
        for _ in 0..3 {
            assert_eq!(from_pads(&mut seen, &[l1]).blocks, [true, false]);
        }
        let still = pad(0, PadKind::PlayStation, &[], STILL);
        assert_eq!(from_pads(&mut seen, &[still]).blocks, [false; 2]);
        let let_go = intents_from(&[], &[], &keys(&[], &[]));
        assert_eq!(let_go.blocks, [false; 2]);
    }

    /// Once a fight is over, the card's two buttons ask for the next fight
    /// and for more of this one, once a press, as F and a controller's right
    /// face button ask for more; none of them moves a fighter.
    #[test]
    fn the_cards_two_buttons_ask_for_the_next_fight_or_more_of_this_one() {
        let asks = |intents: &Intents| (intents.again, intents.keep);
        let pressed = |button: Button| intents_from(&[button], &[button], &keys(&[], &[]));
        assert_eq!(asks(&pressed(Button::Again)), (true, false));
        assert_eq!(asks(&pressed(Button::KeepFighting)), (false, true));
        let held = intents_from(&[Button::KeepFighting], &[], &keys(&[], &[]));
        assert_eq!(asks(&held), (false, false), "held, it asked again");
        let key = intents_from(&[], &[], &keys(&[KeyCode::F], &[KeyCode::F]));
        assert_eq!(asks(&key), (false, true));
        let mut seen = Pads::default();
        from_pads(&mut seen, &[pad(0, PadKind::Xbox, &[], STILL)]);
        let right = from_pads(
            &mut seen,
            &[pad(0, PadKind::Xbox, &[standard::RIGHT], STILL)],
        );
        assert_eq!(asks(&right), (false, true));
        for intents in [key, right] {
            assert_eq!(asked(&intents, 0), []);
            assert_eq!(asked(&intents, 1), []);
        }
    }

    /// The game's own keys pause, restart, mute, and go back.
    #[test]
    fn the_game_keys_do_what_they_say() {
        let intents = intents_from(
            &[],
            &[],
            &keys(
                &[KeyCode::Space, KeyCode::R, KeyCode::M, KeyCode::Escape],
                &[],
            ),
        );
        assert!(
            intents.pause && intents.restart && intents.mute && intents.sandbox && intents.clicked
        );
        let none = intents_from(&[], &[], &keys(&[], &[]));
        assert_eq!(none, Intents::default());
    }

    /// A controller's two triggers punch, once a pull, as its left face button
    /// does, the button over the right trigger and the top face button kick, and
    /// the button over the left trigger blocks: for the fighter it plays, the left
    /// for the first controller, as the keys do.
    #[test]
    fn a_controller_plays_its_fighter_as_the_keys_do() {
        let still = pad(0, PadKind::PlayStation, &[], STILL);
        for (down, act) in [
            (pulled(still, [1.0, 0.0]), Act::Punch),
            (pulled(still, [0.0, 1.0]), Act::Punch),
            (
                pad(0, PadKind::PlayStation, &[standard::LEFT], STILL),
                Act::Punch,
            ),
            (
                pad(0, PadKind::PlayStation, &[standard::TOP], STILL),
                Act::Kick,
            ),
            (
                pad(0, PadKind::PlayStation, &[standard::R1], STILL),
                Act::Kick,
            ),
            (
                pad(0, PadKind::PlayStation, &[standard::L1], STILL),
                Act::Block,
            ),
        ] {
            let mut seen = Pads::default();
            from_pads(&mut seen, &[still]);
            let intents = from_pads(&mut seen, &[down]);
            assert_eq!(asked(&intents, 0), [act], "{down:?}");
            assert_eq!(asked(&intents, 1), [], "{down:?}");
            let held = from_pads(&mut seen, &[down]);
            assert_eq!(asked(&held, 0), [], "{down:?} held");
        }
    }

    /// A controller steps the way its D-pad or its stick is pushed, whichever
    /// fighter it plays; a step held asks to keep stepping.
    #[test]
    fn a_controller_steps_the_way_it_is_pushed() {
        let mut seen = Pads::default();
        let across = |x: f32| [x, 0.0, 0.0, 0.0];
        let nearer = from_pads(
            &mut seen,
            &[
                pad(0, PadKind::PlayStation, &[standard::PAD_RIGHT], STILL),
                pad(1, PadKind::Xbox, &[], across(-0.8)),
            ],
        );
        assert_eq!(nearer.walks, [[false, true], [true, false]]);
        assert_eq!(
            nearer.acts,
            [[false; Act::COUNT]; 2],
            "a step is walked, not pressed"
        );
        let apart = from_pads(
            &mut seen,
            &[
                pad(0, PadKind::PlayStation, &[standard::PAD_LEFT], STILL),
                pad(1, PadKind::Xbox, &[], across(0.8)),
            ],
        );
        assert_eq!(apart.walks, [[true, false], [false, true]]);
    }

    /// The keyboard plays the left fighter while a controller switched to
    /// the right fighter plays that one: each moves only its own.
    #[test]
    fn the_keyboard_and_a_controller_fight_each_other() {
        let mut seen = Pads::default();
        seen.read(&[pad(0, PadKind::PlayStation, &[], STILL)]);
        seen.read(&[pad(0, PadKind::PlayStation, &[standard::SELECT], STILL)]);
        let pads = seen.read(&[pad(
            0,
            PadKind::PlayStation,
            &[standard::LEFT, standard::PAD_LEFT],
            STILL,
        )]);
        let intents = super::intents_from(&[], &[], &keys(&[KeyCode::K], &[KeyCode::A]), &pads);
        assert_eq!(asked(&intents, 0), [Act::Kick]);
        assert_eq!(asked(&intents, 1), [Act::Punch]);
        assert_eq!(intents.walks, [[true, false], [true, false]]);
    }

    /// A controller's start button pauses as Space does, and its bottom
    /// face button asks for the next fight.
    #[test]
    fn a_controllers_start_pauses_and_its_bottom_button_fights_again() {
        let mut seen = Pads::default();
        from_pads(&mut seen, &[pad(0, PadKind::Other, &[], STILL)]);
        let start = from_pads(
            &mut seen,
            &[pad(0, PadKind::Other, &[standard::START], STILL)],
        );
        assert!(start.pause && start.clicked && !start.again);
        let bottom = from_pads(
            &mut seen,
            &[pad(0, PadKind::Other, &[standard::BOTTOM], STILL)],
        );
        assert!(bottom.again && !bottom.keep && !bottom.pause);
        assert_eq!(asked(&bottom, 0), []);
    }

    /// A Sony controller whose buttons come in its own order (as Firefox
    /// gave a DualSense's before its bug 1849039) punches on square, kicks on
    /// triangle and R1, and blocks on L1 all the same.
    #[test]
    fn a_sony_controller_in_its_own_order_plays_the_same() {
        let mut seen = Pads::default();
        let own_order = |buttons: &[u32]| Pad {
            standard: false,
            ..pad(0, PadKind::PlayStation, buttons, STILL)
        };
        from_pads(&mut seen, &[own_order(&[])]);
        let square = from_pads(&mut seen, &[own_order(&[0])]);
        assert_eq!(asked(&square, 0), [Act::Punch]);
        let triangle = from_pads(&mut seen, &[own_order(&[3])]);
        assert_eq!(asked(&triangle, 0), [Act::Kick]);
        let r1 = from_pads(&mut seen, &[own_order(&[5])]);
        assert_eq!(asked(&r1, 0), [Act::Kick]);
        let l1 = from_pads(&mut seen, &[own_order(&[4])]);
        assert_eq!(l1.blocks, [true, false]);
    }

    /// The screen shows a controller's buttons once it is used for the left
    /// fighter, and the keys again once one of the left fighter's keys is
    /// pressed; the right fighter's keys change nothing.
    #[test]
    fn the_screen_shows_the_buttons_last_used() {
        let xbox = Some(PadKind::Xbox);
        assert_eq!(prompts_after(None, false, xbox), xbox);
        assert_eq!(prompts_after(xbox, false, None), xbox);
        assert_eq!(prompts_after(xbox, true, None), None);
        assert_eq!(prompts_after(None, true, xbox), xbox);
        assert!(left_keys_pressed(&keys(&[KeyCode::J], &[])));
        assert!(!left_keys_pressed(&keys(&[KeyCode::Comma], &[])));
        let mut seen = Pads::default();
        seen.read(&[pad(0, PadKind::Xbox, &[], STILL)]);
        let used = seen.read(&[pad(0, PadKind::Xbox, &[], [0.9, 0.0, 0.0, 0.0])]);
        assert_eq!(used.used, [xbox, None]);
    }
}
