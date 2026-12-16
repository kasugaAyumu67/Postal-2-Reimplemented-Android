//! Touch input for Android, with no on-screen buttons. A finger inside the movement stick zone
//! (bottom-left, from `p2touch`'s layout) drives WASD. Any other finger is a mouse: it moves the
//! cursor and the look, and a short tap is a left click. Keys are the desktop names, so the game's
//! own bindings decide what each one does. Runs after the desktop keyboard/mouse reader in `input.rs`.

use std::collections::HashMap;

use bevy::app::{App, Plugin, Update};
use bevy::ecs::prelude::{Res, ResMut, Resource, Single};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::input::touch::Touches;
use bevy::math::Vec2;
use bevy::state::prelude::in_state;
use bevy::window::Window;
use p2_engine::play::{PlayerInput, PlaySystems};
use p2touch::Layout;

use crate::input::read_player_input;
use crate::launcher::GameState;

/// Look sensitivity: pixels of finger travel to raw mouse pixels.
const LOOK_SCALE: f32 = 1.5;
/// Stick deflection needed before a direction key is sent.
const STICK_THRESHOLD: f32 = 0.3;
/// Finger travel (logical px) above which a touch is a drag, not a tap.
const TAP_SLOP: f32 = 12.0;

#[derive(Clone, Copy)]
enum Finger {
    Stick,
    Mouse { start: Vec2, moved: bool },
}

#[derive(Resource, Default)]
pub struct TouchState {
    layout: Layout,
    fingers: HashMap<u64, Finger>,
    held_keys: Vec<&'static str>,
}

pub struct TouchControlsPlugin;

impl Plugin for TouchControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchState>().add_systems(
            Update,
            touch_input.after(read_player_input).in_set(PlaySystems::Input).run_if(in_state(GameState::Playing)),
        );
    }
}

fn touch_input(touches: Res<Touches>, mut window: Single<&mut Window>, mut state: ResMut<TouchState>, mut input: ResMut<PlayerInput>) {
    let (w, h) = (window.width(), window.height());
    let min_side = w.min(h);
    let stick_center = (state.layout.stick.x * w, state.layout.stick.y * h);
    let stick_radius = state.layout.stick.size * min_side * 0.5;

    // A finger that lifts without travelling is a tap: one left click.
    for touch in touches.iter_just_released() {
        if let Some(Finger::Mouse { moved: false, .. }) = state.fingers.remove(&touch.id()) {
            input.key_events.push(("LeftMouse", true));
            input.key_events.push(("LeftMouse", false));
        }
    }

    for touch in touches.iter_just_pressed() {
        let p = touch.position();
        let finger = if dist((p.x, p.y), stick_center) <= stick_radius * 1.3 {
            Finger::Stick
        } else {
            Finger::Mouse { start: p, moved: false }
        };
        state.fingers.insert(touch.id(), finger);
    }

    let mut held: Vec<&'static str> = Vec::new();
    let mut axes = (0.0, 0.0);
    let mut look = (0.0, 0.0);
    let mut cursor = None;
    for touch in touches.iter() {
        let Some(finger) = state.fingers.get_mut(&touch.id()) else { continue };
        let p = touch.position();
        match finger {
            Finger::Stick => axes = Layout::stick_axes(stick_center, (p.x, p.y), stick_radius),
            Finger::Mouse { start, moved } => {
                if !*moved && p.distance(*start) > TAP_SLOP {
                    *moved = true;
                }
                let prev = touch.previous_position();
                look.0 += (p.x - prev.x) * LOOK_SCALE;
                look.1 += (p.y - prev.y) * LOOK_SCALE;
                // The cursor follows the finger, so menus and the pointer track it.
                cursor = Some(p);
            }
        }
    }
    if let Some(position) = cursor {
        window.set_cursor_position(Some(position));
    }

    let (ax, ay) = axes;
    if ay < -STICK_THRESHOLD {
        held.push("W");
    }
    if ay > STICK_THRESHOLD {
        held.push("S");
    }
    if ax < -STICK_THRESHOLD {
        held.push("A");
    }
    if ax > STICK_THRESHOLD {
        held.push("D");
    }

    // Edge events for held keys, so the VM sees presses and releases.
    for &key in &held {
        if !state.held_keys.contains(&key) {
            input.key_events.push((key, true));
        }
    }
    for &key in &state.held_keys {
        if !held.contains(&key) {
            input.key_events.push((key, false));
        }
    }
    input.held.extend(held.iter().copied());
    state.held_keys = held;

    // Look drag: same axis convention as the desktop mouse (y is flipped).
    input.mouse[0] += look.0;
    input.mouse[1] -= look.1;
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}
