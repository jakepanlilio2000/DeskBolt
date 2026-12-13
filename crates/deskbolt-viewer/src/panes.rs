use crate::{session::SessionCommand, ui::DeskBoltViewerApp};
use deskbolt_proto::{InputMsg, SessionMode};
use egui::{ColorImage, Panel, TextureOptions, Ui};
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Content {
    #[default]
    Single,
    Terminal,
    Log,
    Desktop(u64),
}
#[derive(Default)]
pub(crate) struct Panes {
    stack: bool,
    content: Content,
    secondary_focus: bool,
}
impl Panes {
    pub fn terminal(&self, id: u64, active: Option<u64>) -> bool {
        active == Some(id) && self.content == Content::Terminal
    }
    pub fn log(&self, id: u64, active: Option<u64>) -> bool {
        active == Some(id) && self.content == Content::Log
    }
    pub fn choose(
        &mut self,
        ui: &mut Ui,
        tabs: &[(u64, String, SessionMode, bool)],
        active: Option<u64>,
    ) {
        ui.menu_button("Layout", |ui| {
            ui.selectable_value(&mut self.content, Content::Single, "Single");
            ui.separator();
            ui.selectable_value(&mut self.stack, false, "Side by side");
            ui.selectable_value(&mut self.stack, true, "Top and bottom");
            ui.separator();
            ui.label("Second pane");
            ui.selectable_value(&mut self.content, Content::Terminal, "Terminal");
            ui.selectable_value(&mut self.content, Content::Log, "Live log");
            for (id, title, _, _) in tabs {
                if Some(*id) != active {
                    ui.selectable_value(&mut self.content, Content::Desktop(*id), title.as_str());
                }
            }
        });
    }
    fn normalize(&mut self, active: u64, exists: impl FnOnce(u64) -> bool) {
        if let Content::Desktop(id) = self.content
            && (id == active || !exists(id))
        {
            self.content = Content::Single;
        }
        if self.content != Content::Terminal {
            self.secondary_focus = false;
        }
    }
}
impl DeskBoltViewerApp {
    pub(crate) fn show_split(&mut self, ui: &mut Ui, idx: usize, blocked: bool) -> bool {
        let id = self.sessions[idx].id;
        self.panes
            .normalize(id, |n| self.sessions.iter().any(|s| s.id == n));
        let content = self.panes.content;
        if content == Content::Single {
            return blocked;
        }
        let panel = if self.panes.stack {
            Panel::bottom("below").default_size(ui.available_height() * 0.46)
        } else {
            Panel::right("alongside").default_size(ui.available_width() * 0.46)
        };
        let panel = panel.resizable(true).show(ui, |ui| {
            if ui.small_button("Close pane").clicked() {
                self.panes.content = Content::Single;
            }
            match content {
                Content::Single => {}
                Content::Terminal => {
                    if !blocked {
                        self.session_terminal(ui, idx);
                    }
                }
                Content::Log => {
                    if let Some(tail) = self.sessions[idx].log_tail.as_mut() {
                        ui.label(&tail.remote_path);
                        ui.checkbox(&mut tail.following, "Follow");
                        egui::ScrollArea::both()
                            .stick_to_bottom(tail.following)
                            .show(ui, |ui| {
                                ui.monospace(&tail.text);
                            });
                    } else {
                        ui.label("Open a live log from the file browser.");
                    }
                }
                Content::Desktop(other) => {
                    let Some(s) = self.sessions.iter().find(|s| s.id == other) else {
                        return;
                    };
                    if ui.button(format!("Switch to {}", s.title)).clicked() {
                        self.active_tab_id = Some(other);
                        self.panes.content = Content::Desktop(id);
                        self.sessions[idx]
                            .send_cmd(SessionCommand::Input(InputMsg::ReleaseAllKeys));
                    }
                    let Some(frame) = s
                        .monitor_frames
                        .lock()
                        .unwrap()
                        .get(&s.active_monitor_id)
                        .cloned()
                    else {
                        ui.label("Waiting for display...");
                        return;
                    };
                    let opts = TextureOptions::LINEAR;
                    if self.textures.get(&other).is_none_or(|t| t.0 != frame.seq) {
                        let image = ColorImage::from_rgba_unmultiplied(
                            [frame.width as usize, frame.height as usize],
                            &frame.rgba,
                        );
                        if let Some((seq, filter, tex)) = self.textures.get_mut(&other) {
                            tex.set(image, opts);
                            *seq = frame.seq;
                            *filter = opts;
                        } else {
                            self.textures.insert(
                                other,
                                (
                                    frame.seq,
                                    opts,
                                    ui.ctx().load_texture(
                                        format!("remote_fb_{other}"),
                                        image,
                                        opts,
                                    ),
                                ),
                            );
                        }
                    }
                    let tex = &self.textures[&other].2;
                    ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(ui.available_size())
                            .maintain_aspect_ratio(true),
                    );
                }
            }
        });
        if content == Content::Terminal && ui.input(|i| i.pointer.any_pressed()) {
            let inside = ui.input(|i| {
                i.pointer
                    .interact_pos()
                    .is_some_and(|p| panel.response.rect.contains(p))
            });
            if inside && !self.panes.secondary_focus {
                self.sessions[idx].send_cmd(SessionCommand::Input(InputMsg::ReleaseAllKeys));
            }
            self.panes.secondary_focus = inside;
        }
        blocked || self.panes.secondary_focus
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drops_missing_or_duplicate_desktops() {
        let mut panes = Panes {
            content: Content::Desktop(1),
            ..Default::default()
        };
        panes.normalize(1, |_| true);
        assert!(panes.content == Content::Single);
        panes.content = Content::Desktop(2);
        panes.normalize(1, |_| false);
        assert!(panes.content == Content::Single);
    }
}
