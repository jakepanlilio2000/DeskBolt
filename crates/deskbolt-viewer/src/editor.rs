use crate::session::QuickEditBuffer;
use egui::{Color32, FontId, TextFormat, Ui, text::LayoutJob};

#[derive(Debug, Clone, Default)]
pub(crate) struct State {
    original: String,
    find: String,
    replace: String,
    preview: bool,
    blocked: bool,
    selected: usize,
}
impl State {
    pub fn new(original: &str, blocked: bool) -> Self {
        Self {
            original: original.into(),
            blocked,
            ..Default::default()
        }
    }
    pub fn saved(&mut self, text: &str) {
        self.original = text.into();
        self.preview = false;
    }
}

pub fn decode(data: Vec<u8>, error: Option<String>, partial: bool) -> (String, Option<String>) {
    if let Some(e) = error {
        return (String::new(), Some(e));
    }
    if partial {
        return (
            String::new(),
            Some("File too large to edit safely. Download it first.".into()),
        );
    }
    match String::from_utf8(data) {
        Ok(s) if !s.contains('\0') => (s, None),
        _ => (
            String::new(),
            Some("Only UTF-8 text files can be edited.".into()),
        ),
    }
}
fn endings(text: &str) -> &'static str {
    if !text.contains("\r\n") {
        "LF"
    } else if text.matches('\n').count() == text.matches("\r\n").count() {
        "CRLF"
    } else {
        "Mixed"
    }
}
fn layout(text: &str, path: &str, normal: Color32, find: &str, selected: usize) -> LayoutJob {
    let mut job = LayoutJob::default();
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let config = matches!(
        ext.as_str(),
        "toml" | "ini" | "yaml" | "yml" | "sh" | "ps1" | "conf"
    );
    let mut rest = text;
    let mut hits = text
        .match_indices(find)
        .take(if find.is_empty() { 0 } else { usize::MAX })
        .enumerate()
        .peekable();
    while !rest.is_empty() {
        let first = rest.chars().next().unwrap();
        let (len, color) = if (config && first == '#')
            || (ext == "rs" && rest.starts_with("//"))
            || (ext == "ini" && first == ';')
        {
            (
                rest.find('\n').unwrap_or(rest.len()),
                Color32::from_rgb(95, 160, 105),
            )
        } else if matches!(first, '\'' | '"') {
            let mut escaped = false;
            let mut end = 1;
            for ch in rest[1..].chars() {
                if ch == '\n' {
                    break;
                }
                end += ch.len_utf8();
                if !escaped && ch == first {
                    break;
                }
                escaped = !escaped && ch == '\\';
            }
            (end, Color32::from_rgb(205, 134, 69))
        } else if first.is_alphanumeric() || first == '_' {
            let n = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let keyword = matches!(
                &rest[..n],
                "true"
                    | "false"
                    | "null"
                    | "fn"
                    | "let"
                    | "if"
                    | "else"
                    | "return"
                    | "function"
                    | "pub"
                    | "use"
                    | "then"
                    | "fi"
                    | "for"
                    | "in"
                    | "mut"
            ) || rest[n..].starts_with([':', '='])
                || first.is_ascii_digit();
            (
                n,
                if keyword {
                    Color32::from_rgb(78, 150, 224)
                } else {
                    normal
                },
            )
        } else {
            (
                first.len_utf8(),
                if "<>[]{}:=$".contains(first) {
                    Color32::from_rgb(165, 108, 216)
                } else {
                    normal
                },
            )
        };
        let chunk = &rest[..len];
        let fmt = TextFormat {
            font_id: FontId::monospace(14.),
            color,
            ..Default::default()
        };
        let mut pos = 0;
        while pos < chunk.len() {
            let at = text.len() - rest.len() + pos;
            let Some(&(hit, (start, m))) = hits.peek() else {
                job.append(&chunk[pos..], 0., fmt.clone());
                break;
            };
            if at < start {
                let end = (pos + start - at).min(chunk.len());
                job.append(&chunk[pos..end], 0., fmt.clone());
                pos = end;
            } else {
                let end = (pos + start + m.len() - at).min(chunk.len());
                job.append(
                    &chunk[pos..end],
                    0.,
                    TextFormat {
                        background: if hit == selected {
                            Color32::GOLD
                        } else {
                            Color32::LIGHT_YELLOW
                        },
                        color: Color32::BLACK,
                        ..fmt.clone()
                    },
                );
                if at + end - pos == start + m.len() {
                    hits.next();
                }
                pos = end;
            }
        }
        rest = &rest[len..];
    }
    job
}

pub fn show(ui: &mut Ui, qe: &mut QuickEditBuffer) -> bool {
    if let Some(msg) = &qe.status {
        ui.label(msg);
    }
    let state = &mut qe.editor;
    if state.blocked {
        return false;
    }
    let mut upload = false;
    ui.add_enabled_ui(!qe.saving, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("UTF-8 / {}", endings(&qe.content)));
            if state.preview {
                if ui.button("Back to editor").clicked() {
                    state.preview = false;
                }
                upload = ui.button("Confirm upload").clicked();
            } else {
                let save = ui
                    .add_enabled(qe.dirty, egui::Button::new("Review changes (Ctrl+S)"))
                    .clicked()
                    || (qe.dirty
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S)));
                if save {
                    state.preview = true;
                }
            }
        });
        if state.preview {
            let before = state.original.split('\n').collect::<Vec<_>>();
            let after = qe.content.split('\n').collect::<Vec<_>>();
            ui.columns(2, |cols| {
                cols[0].strong("Original");
                cols[1].strong("Edited");
            });
            egui::ScrollArea::both().show_rows(
                ui,
                18.,
                before.len().max(after.len()),
                |ui, range| {
                    for i in range {
                        let a = before.get(i);
                        let b = after.get(i);
                        ui.columns(2, |cols| {
                            for (col, side) in [a, b].iter().enumerate() {
                                let color = if a == b {
                                    cols[col].visuals().text_color()
                                } else if col == 0 {
                                    Color32::LIGHT_RED
                                } else {
                                    Color32::from_rgb(60, 170, 100)
                                };
                                cols[col].add(
                                    egui::Label::new(
                                        egui::RichText::new(format!(
                                            "{}  {}",
                                            i + 1,
                                            side.copied().unwrap_or("")
                                        ))
                                        .monospace()
                                        .color(color),
                                    )
                                    .truncate(),
                                );
                            }
                        });
                    }
                },
            );
        } else {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut state.find)
                            .desired_width(130.)
                            .hint_text("Find"),
                    )
                    .changed()
                {
                    state.selected = 0;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut state.replace)
                        .desired_width(130.)
                        .hint_text("Replace with"),
                );
                if !state.find.is_empty() {
                    let count = qe.content.matches(&state.find).count();
                    ui.label(format!("{count} matches"));
                    if count > 0 {
                        state.selected %= count;
                        if ui.button("Next").clicked() {
                            state.selected = (state.selected + 1) % count;
                        }
                        if ui.button("Replace").clicked()
                            && let Some((i, m)) =
                                qe.content.match_indices(&state.find).nth(state.selected)
                        {
                            qe.content.replace_range(i..i + m.len(), &state.replace);
                        }
                        if ui.button("Replace all").clicked()
                            && count.saturating_mul(state.replace.len()) <= 1024 * 1024
                        {
                            qe.content = qe.content.replace(&state.find, &state.replace);
                        }
                    }
                }
            });
            egui::ScrollArea::both().show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let numbers = (1..=qe.content.split('\n').count())
                        .map(|i| i.to_string())
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.label(
                        egui::RichText::new(numbers)
                            .font(FontId::monospace(14.))
                            .weak(),
                    );
                    let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, _: f32| {
                        let job = layout(
                            buf.as_str(),
                            &qe.remote_path,
                            ui.visuals().text_color(),
                            &state.find,
                            state.selected,
                        );
                        ui.fonts_mut(|fonts| fonts.layout_job(job))
                    };
                    let crlf = endings(&state.original) == "CRLF";
                    if ui
                        .add(
                            egui::TextEdit::multiline(&mut qe.content)
                                .code_editor()
                                .desired_width(f32::INFINITY)
                                .layouter(&mut layouter),
                        )
                        .changed()
                        && crlf
                    {
                        qe.content = qe.content.replace("\r\n", "\n").replace('\n', "\r\n");
                    }
                });
            });
            qe.dirty = qe.content != state.original;
        }
    });
    upload
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protects_partial_and_invalid_files() {
        assert!(decode(vec![255], None, false).1.is_some());
        assert!(decode(vec![65], None, true).1.is_some());
        assert_eq!(endings("a\r\nb\r\n"), "CRLF");
        assert_eq!(endings("a\r\nb\n"), "Mixed");
    }
    #[test]
    fn highlight_preserves_utf8_bytes() {
        let content = "let city = \"M\u{fc}nchen\"; // note\r\n";
        for ext in ["toml", "json", "ini", "yaml", "xml", "sh", "ps1", "rs"] {
            let job = layout(content, ext, Color32::WHITE, "city =", 0);
            assert_eq!(
                job.sections
                    .iter()
                    .filter(|s| s.format.background == Color32::GOLD)
                    .map(|s| s.byte_range.end.0 - s.byte_range.start.0)
                    .sum::<usize>(),
                6
            );
            assert_eq!(job.text, content);
            assert!(job.sections.len() > 1);
        }
    }
}
