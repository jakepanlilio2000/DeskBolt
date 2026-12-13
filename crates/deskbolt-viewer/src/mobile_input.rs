use crate::{
    hook::egui_key_to_key_event,
    session::{ConnectionPhase, SessionCommand, ViewerSession},
    ui::pointer_to_normalized,
};
use deskbolt_proto::{
    ControlMsg, InputMsg, KeyEvent, MouseBtn, PointerEvent, SessionMode, SpecialAction,
};
use egui::{Key, Modifiers, Pos2, Rect, TouchPhase};
#[derive(Debug)]
pub(crate) struct Controls {
    pub trackpad: bool,
    pub two_finger: Option<(Pos2, f64, f32)>,
    pub position: (f32, f32),
    modifiers: [bool; 3],
    finger: Option<Pos2>,
    drag: bool,
    moved: bool,
    last_tap: f64,
    held: [bool; 4],
    pressed: Vec<KeyEvent>,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            trackpad: false,
            two_finger: None,
            position: (0.5, 0.5),
            modifiers: [false; 3],
            finger: None,
            drag: false,
            moved: false,
            last_tap: -1.,
            held: [false; 4],
            pressed: Vec::new(),
        }
    }
}
fn keycode(vk: u16) -> u16 {
    match vk {
        0x1b => 1,
        0x09 => 15,
        0x0d => 28,
        0x08 => 14,
        0x20 => 57,
        0x70..=0x79 => vk - 0x70 + 59,
        0x7a => 87,
        0x7b => 88,
        0x21 => 73,
        0x22 => 81,
        0x23 => 79,
        0x24 => 71,
        0x25 => 75,
        0x26 => 72,
        0x27 => 77,
        0x28 => 80,
        0x2d => 82,
        0x2e => 83,
        _ => {
            let ch = match vk {
                0xba => ';',
                0xbb => '=',
                0xbc => ',',
                0xbd => '-',
                0xbe => '.',
                0xbf => '/',
                0xc0 => '\x60',
                0xdb => '[',
                0xdc => '\\',
                0xdd => ']',
                0xde => '\'',
                _ => char::from(vk as u8).to_ascii_lowercase(),
            };
            match crate::typing::character_events(ch).first() {
                Some(InputMsg::Key(k)) => k.scan_code,
                _ => 0,
            }
        }
    }
}
fn modifiers(s: &mut ViewerSession, next: [bool; 4]) {
    for (i, (vk_code, scan_code)) in [(17, 29), (18, 56), (91, 91), (16, 42)]
        .into_iter()
        .enumerate()
    {
        if s.mobile.held[i] != next[i] {
            s.send_cmd(SessionCommand::Input(InputMsg::Key(KeyEvent {
                vk_code,
                scan_code,
                extended: i == 2,
                down: next[i],
            })));
            s.mobile.held[i] = next[i];
        }
    }
}
impl Controls {
    fn track(&mut self, key: KeyEvent) -> bool {
        let index = self.pressed.iter().position(|k| k.vk_code == key.vk_code);
        match (key.down, index) {
            (true, None) => self.pressed.push(key),
            (true, Some(_)) => {} // A repeat still forwards the press.
            (false, Some(i)) => {
                self.pressed.remove(i);
            }
            (false, None) => return false,
        }
        true
    }
    fn release_keys(&mut self) -> impl Iterator<Item = KeyEvent> + '_ {
        self.pressed
            .drain(..)
            .rev()
            .map(|k| KeyEvent { down: false, ..k })
    }
}
pub fn cancel(s: &mut ViewerSession) {
    if matches!(s.phase, ConnectionPhase::Connected) && s.mode == SessionMode::FullControl {
        let releases: Vec<_> = s.mobile.release_keys().collect();
        for key in releases {
            s.send_cmd(SessionCommand::Input(InputMsg::Key(key)));
        }
        modifiers(s, [false; 4]);
        if s.mobile.drag {
            button(s, false);
        }
    }
    s.mobile = Controls {
        trackpad: s.mobile.trackpad,
        position: s.mobile.position,
        ..Default::default()
    };
}
pub fn forward_key(s: &mut ViewerSession, mut key: KeyEvent, m: Modifiers) {
    key.scan_code = keycode(key.vk_code);
    if key.scan_code == 0 || !s.mobile.track(key) {
        return;
    }
    let [ctrl, alt, meta] = s.mobile.modifiers;
    if key.down {
        modifiers(
            s,
            [ctrl || m.ctrl, alt || m.alt, meta || m.mac_cmd, m.shift],
        );
    }
    s.send_cmd(SessionCommand::Input(InputMsg::Key(key)));
    if !key.down && s.mobile.pressed.is_empty() {
        modifiers(s, [false; 4]);
        s.mobile.modifiers = [false; 3];
    }
}
pub fn bar(ctx: &egui::Context, s: &mut ViewerSession) {
    if s.mode != SessionMode::FullControl || !matches!(s.phase, ConnectionPhase::Connected) {
        return;
    }
    egui::Area::new(egui::Id::unique(("mobile_controls", s.id)))
        .anchor(egui::Align2::CENTER_BOTTOM, [0., -38.])
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width((ctx.content_rect().width() - 32.).min(440.));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(if s.mobile.trackpad {
                            "Virtual Trackpad"
                        } else {
                            "Direct Touch"
                        })
                        .clicked()
                    {
                        cancel(s);
                        s.mobile.trackpad = !s.mobile.trackpad;
                    }
                    for (idx, label) in ["Ctrl", "Alt", "Win"].into_iter().enumerate() {
                        ui.toggle_value(&mut s.mobile.modifiers[idx], label);
                    }
                    let mut key = None;
                    if ui.button("Tab").clicked() {
                        key = Some(Key::Tab);
                    }
                    if ui.button("Esc").clicked() {
                        key = Some(Key::Escape);
                    }
                    ui.menu_button("F1–F12", |ui| {
                        for k in [
                            Key::F1,
                            Key::F2,
                            Key::F3,
                            Key::F4,
                            Key::F5,
                            Key::F6,
                            Key::F7,
                            Key::F8,
                            Key::F9,
                            Key::F10,
                            Key::F11,
                            Key::F12,
                        ] {
                            if ui.button(format!("{k:?}")).clicked() {
                                key = Some(k);
                                ui.close();
                            }
                        }
                    });
                    if let Some(k) = key {
                        for down in [true, false] {
                            if let Some(ke) = egui_key_to_key_event(k, down) {
                                forward_key(s, ke, Modifiers::NONE);
                            }
                        }
                    }
                    if ui.button("Ctrl+Alt+Del").clicked() {
                        s.send_cmd(SessionCommand::Control(ControlMsg::SpecialAction(
                            SpecialAction::SendCtrlAltDel,
                        )));
                    }
                });
            });
        });
}
fn delta(pos: (f32, f32), d: egui::Vec2, r: Rect) -> (f32, f32) {
    (
        (pos.0 + d.x / r.width()).clamp(0., 1.),
        (pos.1 + d.y / r.height()).clamp(0., 1.),
    )
}
fn button(s: &ViewerSession, down: bool) {
    let (norm_x, norm_y) = s.mobile.position;
    s.send_cmd(SessionCommand::Input(InputMsg::Pointer(
        PointerEvent::Button {
            button: MouseBtn::Left,
            down,
            norm_x,
            norm_y,
        },
    )));
}
pub fn touch(s: &mut ViewerSession, ui: &egui::Ui, r: Rect) -> bool {
    let mut consumed = s.mobile.finger.is_some();
    let now = ui.input(|i| i.time);
    if ui.input(|i| i.multi_touch().is_some()) {
        if s.mobile.drag {
            button(s, false);
        }
        s.mobile.drag = false;
        s.mobile.finger = None;
        s.mobile.last_tap = -1.;
        return true;
    }
    let over = ui.ui_contains_pointer();
    ui.input(|input| {
        for ev in &input.events {
            let egui::Event::Touch { pos, phase, .. } = *ev else {
                continue;
            };
            consumed = true;
            match phase {
                TouchPhase::Start => {
                    if !ui.clip_rect().contains(pos) || !over {
                        continue;
                    }
                    let Some(direct) = pointer_to_normalized(pos, r) else {
                        continue;
                    };
                    s.mobile.finger = Some(pos);
                    s.mobile.moved = false;
                    if !s.mobile.trackpad {
                        s.mobile.position = direct;
                    }
                    s.mobile.drag = now - s.mobile.last_tap < 0.35;
                    if s.mobile.drag {
                        button(s, true);
                    }
                }
                TouchPhase::Move => {
                    if let Some(prev) = s.mobile.finger {
                        if !s.mobile.moved && pos.distance(prev) < 4. {
                            continue;
                        }
                        s.mobile.moved = true;
                        s.mobile.finger = Some(pos);
                        if !s.mobile.trackpad && !s.mobile.drag {
                            button(s, true);
                            s.mobile.drag = true;
                        }
                        s.mobile.position = if s.mobile.trackpad {
                            delta(s.mobile.position, pos - prev, r)
                        } else {
                            pointer_to_normalized(r.clamp(pos), r).unwrap_or(s.mobile.position)
                        };
                        let (norm_x, norm_y) = s.mobile.position;
                        s.send_cmd(SessionCommand::Input(InputMsg::Pointer(
                            PointerEvent::MoveAbs { norm_x, norm_y },
                        )));
                    }
                }
                TouchPhase::End | TouchPhase::Cancel => {
                    if s.mobile.finger.take().is_some() {
                        if s.mobile.drag {
                            button(s, false);
                        } else if !s.mobile.moved && phase == TouchPhase::End {
                            button(s, true);
                            button(s, false);
                            s.mobile.last_tap = now;
                        }
                        s.mobile.drag = false;
                    }
                }
            }
        }
    });
    consumed
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trackpad_clamps_relative_motion() {
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(100., 100.));
        assert_eq!(delta((0.5, 0.5), egui::vec2(25., -90.), r), (0.75, 0.));
    }
    #[test]
    fn repeated_keys_and_chords_release_once_on_focus_loss() {
        let mut controls = Controls::default();
        let a = egui_key_to_key_event(Key::A, true).unwrap();
        let b = egui_key_to_key_event(Key::B, true).unwrap();
        assert!(controls.track(a));
        assert!(controls.track(a));
        assert!(controls.track(b));
        assert_eq!(controls.pressed.len(), 2);
        assert!(controls.track(KeyEvent { down: false, ..a }));
        assert_eq!(controls.pressed, [b]);
        let up = KeyEvent { down: false, ..b };
        assert_eq!(controls.release_keys().collect::<Vec<_>>(), [up]);
        assert!(!controls.track(up));
        assert_eq!(controls.release_keys().count(), 0);
    }
    #[test]
    fn physical_key_scans() {
        assert_eq!(keycode(65), 30);
        assert_eq!(keycode(0x7b), 88);
        assert_eq!(keycode(0x09), 15);
    }
}
