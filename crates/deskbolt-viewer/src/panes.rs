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
    Files,
    DirectShell(u64),
    Sftp(u64),
}
#[derive(Default)]
pub(crate) struct Panes {
    stack: bool,
    content: Content,
    secondary_focus: bool,
    rendered: Option<(u64, Content)>,
    file_owner: Option<u64>,
}
impl Panes {
    pub fn begin_frame(&mut self) {
        self.rendered = None;
    }
    pub fn files_docked(&self, id: u64) -> bool {
        self.rendered == Some((id, Content::Files))
    }
    pub fn term_docked(&self, id: u64) -> bool {
        self.rendered
            .is_some_and(|(_, c)| c == Content::DirectShell(id))
    }
    pub fn sftp_docked(&self, id: u64) -> bool {
        self.rendered.is_some_and(|(_, c)| c == Content::Sftp(id))
    }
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
        admin: &crate::admin_ui::AdminUiState,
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
            ui.selectable_value(&mut self.content, Content::Files, "File Transfer");
            for tab in &admin.direct_terminals {
                ui.selectable_value(
                    &mut self.content,
                    Content::DirectShell(tab.id),
                    format!("Terminal · {}", tab.title),
                );
            }
            for sf in &admin.direct_sftps {
                ui.selectable_value(
                    &mut self.content,
                    Content::Sftp(sf.id),
                    format!("Files · {}", sf.title),
                );
            }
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
        if !matches!(
            self.content,
            Content::Terminal | Content::DirectShell(_) | Content::Sftp(_) | Content::Files
        ) {
            self.secondary_focus = false;
        }
    }
}
fn detach_button(ui: &mut Ui) -> bool {
    if cfg!(target_os = "android") {
        return false;
    }
    let tab = ui.add(egui::Button::new("Open in window").sense(egui::Sense::click_and_drag()));
    tab.clicked()
        || (tab.drag_stopped()
            && ui.input(|i| {
                i.pointer
                    .interact_pos()
                    .is_some_and(|p| !tab.rect.expand(12.).contains(p))
            }))
}

pub(crate) fn tool_window(
    ctx: &egui::Context,
    id: (&str, u64),
    title: &str,
    size: [f32; 2],
    detached: &mut bool,
    mut render: impl FnMut(&mut Ui),
) -> bool {
    let mut open = true;
    if *detached {
        let builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(size);
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(id), builder, |ui, _| {
            if ui.input(|i| i.viewport().close_requested()) {
                *detached = false;
                return;
            }
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Return to workspace").clicked() {
                        *detached = false;
                    }
                    if ui.button("Disconnect").clicked() {
                        open = false;
                    }
                });
                if open {
                    render(ui);
                }
            });
        });
    } else {
        egui::Window::new(title)
            .id(egui::Id::unique(id))
            .open(&mut open)
            .default_size(size)
            .show(ctx, |ui| {
                *detached = detach_button(ui);
                render(ui);
            });
    }
    open
}

impl DeskBoltViewerApp {
    pub(crate) fn show_split(&mut self, ui: &mut Ui, idx: usize, blocked: bool) -> bool {
        let id = self.sessions[idx].id;
        self.panes
            .normalize(id, |n| self.sessions.iter().any(|s| s.id == n));
        let terminal = |id| self.admin.direct_terminals.iter().position(|t| t.id == id);
        let files = |id| self.admin.direct_sftps.iter().position(|t| t.id == id);
        let direct = match self.panes.content {
            Content::DirectShell(id) => terminal(id),
            Content::Sftp(id) => files(id),
            _ => None,
        };
        if direct.is_none()
            && matches!(
                self.panes.content,
                Content::DirectShell(_) | Content::Sftp(_)
            )
        {
            self.panes.content = Content::Single;
        }
        let content = self.panes.content;
        if content != Content::Files {
            self.panes.file_owner = None;
        }
        self.panes.rendered = Some((id, content));
        if content == Content::Single {
            return blocked;
        }
        let panel = if self.panes.stack {
            Panel::bottom("below").default_size(ui.available_height() * 0.46)
        } else {
            Panel::right("alongside").default_size(ui.available_width() * 0.46)
        };
        let panel = panel.resizable(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.small_button("Close pane").clicked() {
                    self.panes.content = Content::Single;
                }
                if let Some(index) = direct {
                    let detached = match content {
                        Content::DirectShell(_) => &mut self.admin.direct_terminals[index].detached,
                        Content::Sftp(_) => &mut self.admin.direct_sftps[index].detached,
                        _ => unreachable!(),
                    };
                    *detached = detach_button(ui);
                    if *detached {
                        self.panes.content = Content::Single;
                    }
                }
            });
            match content {
                Content::Single => {}
                Content::Terminal => {
                    if !blocked {
                        self.session_terminal(ui, idx);
                    }
                }
                Content::DirectShell(_) => {
                    if let Some(index) = direct {
                        self.render_term_pane(ui, index);
                    }
                }
                Content::Sftp(_) => {
                    if let Some(index) = direct {
                        self.render_sftp_pane(ui, index);
                    }
                }
                Content::Files => {
                    if matches!(
                        self.sessions[idx].phase,
                        crate::session::ConnectionPhase::Connected
                    ) {
                        if self.panes.file_owner != Some(id) {
                            self.sessions[idx].send_cmd(SessionCommand::File(
                                deskbolt_proto::FileTransferMsg::ListRootsReq,
                            ));
                            self.panes.file_owner = Some(id);
                        }
                        self.render_file_transfer_inner(ui, idx);
                    } else {
                        self.panes.file_owner = None;
                        ui.label("Sign in to browse files.");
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
        if !matches!(content, Content::Log | Content::Desktop(_))
            && ui.input(|i| i.pointer.any_pressed())
        {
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
        blocked || self.panes.secondary_focus || ui.ctx().egui_wants_keyboard_input()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_suppress_a_window_while_its_pane_is_rendered() {
        let mut panes = Panes {
            rendered: Some((1, Content::DirectShell(3))),
            ..Default::default()
        };
        assert!(panes.term_docked(3));
        assert!(!panes.term_docked(1));
        assert!(!panes.sftp_docked(3));
        panes.rendered = Some((2, Content::Files));
        assert!(!panes.files_docked(1));
        assert!(panes.files_docked(2));
        panes.begin_frame();
        assert!(!panes.files_docked(2));
    }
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
