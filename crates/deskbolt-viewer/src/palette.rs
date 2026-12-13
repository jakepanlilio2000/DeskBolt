use crate::{
    comms_ui::{HostPropertiesModal, HostPropertiesTab, OptionsModalState},
    db::{HostRow, ScaleMode},
    ui::DeskBoltViewerApp,
};
use deskbolt_proto::SessionMode;
use egui::{Context, Key, Modifiers, ViewportId};
#[derive(Default)]
pub(crate) struct Palette {
    owner: Option<ViewportId>,
    query: String,
    row: usize,
    hosts: Vec<HostRow>,
}
impl Palette {
    pub fn open(&self) -> bool {
        self.owner.is_some()
    }
}
#[derive(Copy, Clone)]
enum Action {
    Connect(usize),
    Presets(usize),
    Copy(usize),
    Switch(u64),
    Scale(u64, ScaleMode),
    Quality(u64),
    Detach(u64),
    Options,
}
fn rank(text: &str, query: &str) -> Option<usize> {
    let text = text.to_lowercase();
    if let Some(i) = text.find(query) {
        return Some(i);
    }
    let mut chars = text.chars();
    let mut cost = text.len();
    for c in query.chars().filter(|c| !c.is_whitespace()) {
        cost += chars.position(|x| x == c)?;
    }
    Some(cost)
}
impl DeskBoltViewerApp {
    pub(crate) fn show_palette(&mut self, ctx: &Context) -> bool {
        let owner = ctx.viewport_id();
        let p = &mut self.palette;
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::K)) {
            if p.owner == Some(owner) {
                *p = Palette::default();
                return true;
            }
            *p = Palette {
                owner: Some(owner),
                hosts: self.db.list_hosts(None, "").unwrap_or_default(),
                ..Default::default()
            };
        }
        if owner == ViewportId::ROOT
            && p.owner
                .is_some_and(|id| id != owner && !ctx.input(|i| i.raw.viewports.contains_key(&id)))
        {
            *p = Palette::default();
        }
        if p.owner != Some(owner) {
            return p.open();
        }
        let mut chosen = None;
        let m = egui::Modal::new(egui::Id::unique("command_palette")).show(ctx, |ui| {
            ui.set_max_width(460.);
            ui.heading("Quick actions");
            let nav = ui.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::ArrowDown),
                    i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    i.consume_key(Modifiers::NONE, Key::Enter),
                )
            });
            let search = ui.add(
                egui::TextEdit::singleline(&mut p.query)
                    .hint_text("Find hosts, tags, shortcuts or actions")
                    .desired_width(450.),
            );
            search.request_focus();
            if search.changed() {
                p.row = 0
            }
            let q = p.query.trim().to_lowercase();
            let mut matches = Vec::new();
            let mut add = |label: String, keywords: &str, action| {
                if let Some(score) = rank(&format!("{label} {keywords}"), &q) {
                    matches.push((score, label, action))
                }
            };
            for s in &self.sessions {
                if s.mode == SessionMode::FileTransfer || s.headless_admin {
                    continue;
                }
                add(format!("Switch to {}", s.title), "", Action::Switch(s.id));
                for mode in ScaleMode::ALL {
                    add(
                        format!("{} · {}", mode.label(), s.title),
                        "zoom scale",
                        Action::Scale(s.id, mode),
                    );
                }
                let verb = if s.quality_hud { "Hide" } else { "Show" };
                add(
                    format!("{verb} Quality HUD · {}", s.title),
                    "latency bandwidth",
                    Action::Quality(s.id),
                );
                if !cfg!(target_os = "android") {
                    let label = if self.detached.contains(&s.id) {
                        "Return to tabs"
                    } else {
                        "Open in window"
                    };
                    add(
                        format!("{label} · {}", s.title),
                        "detach workspace",
                        Action::Detach(s.id),
                    );
                }
            }
            for (i, h) in p.hosts.iter().enumerate() {
                add(
                    format!("Connect · {} ({})", h.name, h.host),
                    h.notes.as_deref().unwrap_or(""),
                    Action::Connect(i),
                );
                if let Some(json) = h
                    .saved_tunnels_json
                    .as_deref()
                    .filter(|x| !x.trim().is_empty())
                {
                    add(
                        format!("Tunnel presets · {}", h.name),
                        json,
                        Action::Presets(i),
                    );
                }
            }
            for (i, s) in self.admin.snippets.iter().enumerate() {
                add(
                    format!("Copy snippet · {} ({})", s.name, s.category),
                    "",
                    Action::Copy(i),
                );
            }
            add("Options".into(), "settings", Action::Options);
            matches.sort_by_key(|m| m.0);
            let n = matches.len();
            if n == 0 {
                ui.label("No matches");
                return;
            }
            p.row = if nav.0 {
                (p.row + 1) % n
            } else if nav.1 {
                (p.row + n - 1) % n
            } else {
                p.row.min(n - 1)
            };
            egui::ScrollArea::vertical()
                .max_height(320.)
                .show(ui, |ui| {
                    for (i, (_, label, action)) in matches.into_iter().enumerate() {
                        let r = ui.selectable_label(p.row == i, label);
                        if r.clicked() || (nav.2 && i == p.row) {
                            chosen = Some(action);
                        }
                        if i == p.row && (nav.0 || nav.1 || search.changed()) {
                            r.scroll_to_me(None);
                        }
                    }
                });
        });
        if m.should_close() || chosen.is_some() {
            let old = std::mem::take(p);
            match chosen {
                Some(Action::Connect(i)) => self.launch_host_protocol(ctx, &old.hosts[i]),
                Some(Action::Presets(i)) => {
                    let mut props = HostPropertiesModal::from_host(None, Some(&old.hosts[i]));
                    props.tab = HostPropertiesTab::PortTunnels;
                    self.props_modal = Some(props);
                }
                Some(Action::Copy(i)) => ctx.copy_text(self.admin.snippets[i].command.clone()),
                Some(Action::Switch(id)) => {
                    self.detached.remove(&id);
                    self.active_tab_id = Some(id)
                }
                Some(Action::Scale(id, mode)) => {
                    if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
                        s.fit_scale = mode == ScaleMode::Fit;
                        self.session_scales.insert(id, mode);
                    }
                }
                Some(Action::Quality(id)) => {
                    if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
                        s.quality_hud = !s.quality_hud;
                    }
                }
                Some(Action::Detach(id)) => {
                    if self.detached.remove(&id) {
                        self.active_tab_id = Some(id);
                    } else {
                        self.detached.insert(id);
                        if self.active_tab_id == Some(id) {
                            self.active_tab_id = None;
                        }
                    }
                }
                Some(Action::Options) => {
                    self.options_modal = Some(OptionsModalState::open_from(&self.settings))
                }
                None => {}
            }
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_workspace_controls_with_sparse_queries() {
        assert!(rank("Open in window · Studio", "op win stu").is_some());
        assert!(rank("Show Quality HUD · Lab", "qhd lab").is_some());
        assert!(rank("Return to tabs", "returnz").is_none());
    }
    #[test]
    fn ranks_contiguous_and_ordered_matches() {
        assert!(rank("Test Lab", "tl").is_some());
        assert!(rank("Home #desk", "desk") < rank("Home #d-e-s-k", "desk"));
        assert_eq!(rank("Home", "emoh"), None);
    }
}
