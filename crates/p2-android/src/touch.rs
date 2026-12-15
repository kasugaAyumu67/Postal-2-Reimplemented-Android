//! Touch controls for Android. Fingers are mapped onto the same key names the desktop input
//! uses, so the game's own bindings decide what each control does. Layout and hit testing come
//! from `p2touch`. Runs after the desktop keyboard/mouse reader in `input.rs`.

use std::collections::HashMap;

use bevy::app::{App, Plugin, Update};
use bevy::ecs::error::Result;
use bevy::ecs::prelude::{Res, ResMut, Resource, Single};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::input::touch::Touches;
use bevy::state::prelude::in_state;
use bevy::window::Window;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use p2_engine::play::{PlayerInput, PlaySystems};
use p2touch::{Action, Layout};

use crate::input::read_player_input;
use crate::launcher::GameState;

/// Keys sent for each control. Assumes the default bindings of POSTAL 2 (W/A/S/D move, Space jump).
/// TODO: read the live bindings with the VM's BINDING2KEYSTR instead of hard-coding them.
fn key_for(action: Action) -> &'static str {
    match action {
        Action::Fire => "LeftMouse",
        Action::AltFire => "RightMouse",
        Action::Reload => "R",
        Action::Jump => "Space",
        Action::Crouch => "C",
        Action::Use => "E",
        Action::Pause => "Escape",
        Action::Holster => "H",
        Action::Kick => "F",
        Action::NextWeapon => "MouseWheelDown",
        Action::PrevWeapon => "MouseWheelUp",
    }
}

/// Buttons that are held while the finger is down. The rest fire once on press.
fn is_hold(action: Action) -> bool {
    matches!(action, Action::Fire | Action::AltFire | Action::Jump | Action::Crouch | Action::Kick)
}

fn label_for(action: Action) -> &'static str {
    match action {
        Action::Fire => "Fuego",
        Action::AltFire => "Alt",
        Action::Reload => "Recargar",
        Action::Jump => "Saltar",
        Action::Crouch => "Agachar",
        Action::Use => "Usar",
        Action::Pause => "II",
        Action::Holster => "Guardar",
        Action::Kick => "Patear",
        Action::NextWeapon => ">",
        Action::PrevWeapon => "<",
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Stick,
    Look,
    Button(Action),
}

#[derive(Resource, Default)]
pub struct TouchState {
    layout: Layout,
    fingers: HashMap<u64, Role>,
    held_keys: Vec<&'static str>,
}

/// Look sensitivity: pixels of finger travel to raw mouse pixels.
const LOOK_SCALE: f32 = 1.5;
/// Stick deflection needed before a direction key is sent.
const STICK_THRESHOLD: f32 = 0.3;

pub struct TouchControlsPlugin;

impl Plugin for TouchControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchState>()
            .add_systems(Update, touch_input.after(read_player_input).in_set(PlaySystems::Input).run_if(in_state(GameState::Playing)))
            .add_systems(EguiPrimaryContextPass, draw_overlay.run_if(in_state(GameState::Playing)));
    }
}

fn touch_input(touches: Res<Touches>, window: Single<&Window>, mut state: ResMut<TouchState>, mut input: ResMut<PlayerInput>) {
    let (w, h) = (window.width(), window.height());
    let min_side = w.min(h);
    let stick_center = (state.layout.stick.x * w, state.layout.stick.y * h);
    let stick_radius = state.layout.stick.size * min_side * 0.5;

    for touch in touches.iter_just_released() {
        state.fingers.remove(&touch.id());
    }

    for touch in touches.iter_just_pressed() {
        let p = touch.position();
        let role = if dist((p.x, p.y), stick_center) <= stick_radius * 1.3 {
            Role::Stick
        } else if let Some(action) = state.layout.hit(p.x, p.y, w, h) {
            if is_hold(action) {
                Role::Button(action)
            } else {
                // One press, one release, same frame: the game sees a tap.
                let key = key_for(action);
                input.key_events.push((key, true));
                input.key_events.push((key, false));
                continue;
            }
        } else if p.x > w * 0.5 {
            Role::Look
        } else {
            continue;
        };
        state.fingers.insert(touch.id(), role);
    }

    let mut held: Vec<&'static str> = Vec::new();
    let mut axes = (0.0, 0.0);
    let mut look = (0.0, 0.0);
    for touch in touches.iter() {
        let Some(&role) = state.fingers.get(&touch.id()) else { continue };
        let p = touch.position();
        match role {
            Role::Stick => axes = Layout::stick_axes(stick_center, (p.x, p.y), stick_radius),
            Role::Look => {
                let prev = touch.previous_position();
                look.0 += (p.x - prev.x) * LOOK_SCALE;
                look.1 += (p.y - prev.y) * LOOK_SCALE;
            }
            Role::Button(action) => held.push(key_for(action)),
        }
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

fn draw_overlay(mut contexts: EguiContexts, state: Res<TouchState>) -> Result {
    let ctx = contexts.ctx_mut()?;
    let rect = ctx.viewport_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("p2_touch_overlay")));
    let (w, h) = (rect.width(), rect.height());
    let min_side = w.min(h);
    let origin = rect.min;

    let stick = &state.layout.stick;
    if stick.visible {
        let center = origin + egui::vec2(stick.x * w, stick.y * h);
        let alpha = (stick.opacity * 255.0) as u8;
        painter.circle_stroke(center, stick.size * min_side * 0.5, egui::Stroke::new(2.0, egui::Color32::from_white_alpha(alpha)));
    }
    for button in state.layout.buttons.iter().filter(|b| b.visible) {
        let center = origin + egui::vec2(button.x * w, button.y * h);
        let radius = button.size * min_side * 0.5;
        let alpha = (button.opacity * 255.0) as u8;
        painter.circle_filled(center, radius, egui::Color32::from_white_alpha(alpha / 4));
        painter.circle_stroke(center, radius, egui::Stroke::new(2.0, egui::Color32::from_white_alpha(alpha)));
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            label_for(button.action),
            egui::FontId::proportional((radius * 0.5).max(10.0)),
            egui::Color32::from_white_alpha(alpha),
        );
    }
    Ok(())
}
