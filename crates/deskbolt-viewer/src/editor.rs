use crate::session::QuickEditBuffer;
use egui::{Color32, FontId, TextFormat, Ui, text::LayoutJob};

#[derive(Debug, Clone, Default)]
pub(crate) struct State {
    original: String,
    find: String,
    replace: String,
    preview: Option<Vec<Row>>,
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
        self.preview = None;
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

type Row = (Option<usize>, Option<usize>);

// Use unique unchanged lines as anchors. A full edit-distance table would
// consume quadratic memory on large generated configuration files.
fn align(a: &[&str], b: &[&str]) -> Vec<Row> {
    fn positions<'a>(lines: &[&'a str]) -> std::collections::HashMap<&'a str, usize> {
        let mut map = std::collections::HashMap::new();
        for (i, line) in lines.iter().enumerate() {
            map.entry(*line)
                .and_modify(|p| *p = usize::MAX)
                .or_insert(i);
        }
        map
    }
    let left = positions(a);
    let right = positions(b);
    let mut chain = Vec::new();
    let mut tails: Vec<(usize, usize)> = Vec::new();
    for (i, line) in a.iter().enumerate() {
        let Some(&j) = right.get(line) else { continue };
        if left[line] != i || j == usize::MAX {
            continue;
        }
        let k = tails.partition_point(|&(y, _)| y < j);
        let prev = k.checked_sub(1).map(|p| tails[p].1);
        let next = (j, chain.len());
        chain.push((i, j, prev));
        if k == tails.len() {
            tails.push(next);
        } else {
            tails[k] = next;
        }
    }
    let mut anchors = vec![(a.len(), b.len())];
    let mut cursor = tails.last().map(|t| t.1);
    while let Some(n) = cursor {
        let (i, j, prev) = chain[n];
        anchors.push((i, j));
        cursor = prev;
    }
    let mut rows = Vec::with_capacity(a.len().max(b.len()));
    let (mut x, mut y) = (0, 0);
    for (i, j) in anchors.into_iter().rev() {
        while x < i && y < j && a[x] == b[y] {
            rows.push((Some(x), Some(y)));
            x += 1;
            y += 1;
        }
        let suffix = a[x..i]
            .iter()
            .rev()
            .zip(b[y..j].iter().rev())
            .take_while(|(l, r)| l == r)
            .count();
        let (n, m) = (i - x - suffix, j - y - suffix);
        for k in 0..n.max(m) {
            rows.push(((k < n).then_some(x + k), (k < m).then_some(y + k)));
        }
        for k in (0..=suffix).rev() {
            if i - k < a.len() {
                rows.push((Some(i - k), Some(j - k)));
            }
        }
        (x, y) = (i + 1, j + 1);
    }
    rows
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
            if state.preview.is_some() {
                if ui.button("Back to editor").clicked() {
                    state.preview = None;
                }
                upload = ui.button("Confirm upload").clicked();
            } else {
                let save = ui
                    .add_enabled(qe.dirty, egui::Button::new("Review changes (Ctrl+S)"))
                    .clicked()
                    || (qe.dirty
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S)));
                if save {
                    state.preview = Some(align(
                        &state.original.split('\n').collect::<Vec<_>>(),
                        &qe.content.split('\n').collect::<Vec<_>>(),
                    ));
                }
            }
        });
        if let Some(rows) = &state.preview {
            let before = state.original.split('\n').collect::<Vec<_>>();
            let after = qe.content.split('\n').collect::<Vec<_>>();
            ui.columns(2, |cols| {
                cols[0].strong("Original");
                cols[1].strong("Edited");
            });
            egui::ScrollArea::both().show_rows(ui, 18., rows.len(), |ui, range| {
                for i in range {
                    let (l, r) = rows[i];
                    let a = l.map(|n| before[n]);
                    let b = r.map(|n| after[n]);
                    ui.columns(2, |cols| {
                        for (col, (idx, side)) in [(l, a), (r, b)].into_iter().enumerate() {
                            let (Some(n), Some(line)) = (idx, side) else {
                                continue;
                            };
                            let color = if a == b {
                                cols[col].visuals().text_color()
                            } else if col == 0 {
                                Color32::LIGHT_RED
                            } else {
                                Color32::from_rgb(60, 170, 100)
                            };
                            cols[col]
                                .add(
                                    egui::Label::new(
                                        egui::RichText::new(format!("{}  {}", n + 1, line))
                                            .monospace()
                                            .color(color),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(line);
                        }
                    });
                }
            });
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
                        if ui.button("Previous").clicked() {
                            state.selected = (state.selected + count - 1) % count;
                        }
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
    fn review_aligns_insertions_deletions_and_repeated_context() {
        let a = ["header", "", "a", "", "b", "", "c"];
        let b = ["header", "", "extra", "a", "", "b", ""];
        let rows = align(&a, &b);
        assert_eq!(rows[2], (None, Some(2)));
        assert_eq!(rows[3], (Some(2), Some(3)));
        assert_eq!(rows.last(), Some(&(Some(6), None)));
        for (l, r) in [
            (&a[..], &b[..]),
            (&b[..], &a[..]),
            (&a[..], &[][..]),
            (&["x", "y", "z"][..], &["z", "y", "x"][..]),
            (&["", ""][..], &["", "new", ""][..]),
        ] {
            let rows = align(l, r);
            assert!(rows.iter().filter_map(|p| p.0).eq(0..l.len()));
            assert!(rows.iter().filter_map(|p| p.1).eq(0..r.len()));
        }
    }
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
