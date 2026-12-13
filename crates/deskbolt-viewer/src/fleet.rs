use crate::{
    db::{HostProtocol, HostRow},
    net_tools::HostLatencyStats,
    session::{ConnectionPhase, DecodedFrame, SessionCommand, ViewerSession},
};
use deskbolt_proto::{SessionMode, SysAdminMsg};
use egui::{Align2, Color32, ColorImage, FontId, Pos2, Rect, Sense, TextureHandle, Ui, Vec2};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(crate) struct Wall(HashMap<u64, Preview>);

#[derive(Default)]
struct Preview {
    texture: Option<TextureHandle>,
    seq: Option<u64>,
    sampled: Option<Instant>,
    requested: Option<Instant>,
}

fn thumbnail(frame: &DecodedFrame) -> Option<ColorImage> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if w == 0 || h == 0 || w.checked_mul(h)?.checked_mul(4)? != frame.rgba.len() {
        return None;
    }
    let scale = (256.0 / w as f64).min(144.0 / h as f64).min(1.0);
    let width = ((w as f64 * scale).round() as usize).max(1);
    let height = ((h as f64 * scale).round() as usize).max(1);
    let mut data = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let row = (y * h / height) * w;
        for x in 0..width {
            let start = (row + x * w / width) * 4;
            data.extend_from_slice(&frame.rgba[start..start + 4]);
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([width, height], &data))
}

impl Preview {
    fn update(&mut self, ui: &Ui, session: &ViewerSession) {
        if session.mode == SessionMode::FullControl
            && self
                .requested
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(5))
        {
            session.send_cmd(SessionCommand::SysAdmin(SysAdminMsg::HealthReq));
            self.requested = Some(Instant::now());
        }
        if self
            .sampled
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        self.sampled = Some(Instant::now());
        let frame = session.latest_frame.lock().ok().and_then(|v| v.clone());
        if let Some(frame) = frame
            && self.seq != Some(frame.seq)
            && let Some(image) = thumbnail(&frame)
        {
            self.texture = Some(ui.ctx().load_texture(
                format!("preview-{}", session.id),
                image,
                Default::default(),
            ));
            self.seq = Some(frame.seq);
        }
    }
}

fn percent(used: u64, total: u64) -> Option<f32> {
    (total != 0).then(|| 100.0 * used.min(total) as f32 / total as f32)
}

impl Wall {
    pub fn show<'a>(
        &mut self,
        ui: &mut Ui,
        hosts: &'a [HostRow],
        sessions: &[ViewerSession],
        latencies: &HashMap<i64, HostLatencyStats>,
    ) -> Option<(&'a HostRow, Option<u64>)> {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let gap = ui.spacing().item_spacing.x;
        let columns = ((ui.available_width() + gap) / (230.0 + gap))
            .floor()
            .max(1.0) as usize;
        let width = ((ui.available_width() + gap) / columns as f32 - gap).max(1.0);
        let mut active = HashMap::new();
        let mut clicked = None;
        let desktops: Vec<_> = hosts
            .iter()
            .filter(|h| h.protocol_type == HostProtocol::DeskBolt)
            .collect();
        if desktops.is_empty() {
            ui.label("No remote desktops in this folder.");
        }
        for row in desktops.chunks(columns) {
            ui.horizontal(|ui| {
                for &host in row {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, 231.0), Sense::click());
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let session = sessions
                        .iter()
                        .filter(|s| {
                            s.phase == ConnectionPhase::Connected
                                && s.host_id == Some(host.id)
                                && s.host == host.host
                                && s.port == host.port
                                && s.mode != SessionMode::FileTransfer
                                && !s.headless_admin
                        })
                        .max_by_key(|s| s.mode == SessionMode::FullControl);
                    let full = session.filter(|s| s.mode == SessionMode::FullControl);
                    if response.clicked() {
                        clicked = Some((host, full.map(|s| s.id)));
                    }
                    let p = ui.painter_at(rect);
                    let style = ui.style().interact(&response);
                    p.rect_filled(rect, 6.0, style.bg_fill);
                    let color = style.fg_stroke.color;
                    let origin = rect.min + Vec2::splat(9.0);
                    p.text(
                        origin,
                        Align2::LEFT_TOP,
                        &host.name,
                        FontId::proportional(15.0),
                        color,
                    );
                    let ping = latencies.get(&host.id).filter(|p| p.sent > 0);
                    let (label, tint) = if session.is_some() || ping.is_some_and(|p| p.online) {
                        ("Online", Color32::from_rgb(45, 170, 108))
                    } else if ping.is_some() {
                        ("Offline", Color32::from_rgb(206, 96, 82))
                    } else {
                        ("Unknown", color)
                    };
                    let rtt = session
                        .and_then(|s| s.last_rtt_ms.map(|n| n as f64))
                        .or_else(|| ping.filter(|p| p.online).and_then(|p| p.last_rtt_ms));
                    let status =
                        rtt.map_or_else(|| label.to_owned(), |ms| format!("{label}   {ms:.0} ms"));
                    p.text(
                        origin + Vec2::new(0., 20.),
                        Align2::LEFT_TOP,
                        status,
                        FontId::proportional(13.),
                        tint,
                    );
                    let area = Rect::from_min_size(
                        origin + Vec2::new(0., 40.),
                        Vec2::new((width - 18.).max(1.), 112.),
                    );
                    p.rect_filled(area, 3.0, Color32::from_gray(23));
                    let texture = session.and_then(|s| {
                        let preview = active
                            .entry(s.id)
                            .or_insert_with(|| self.0.remove(&s.id).unwrap_or_default());
                        preview.update(ui, s);
                        preview.texture.as_ref()
                    });
                    if let Some(tex) = texture {
                        let size = tex.size_vec2();
                        let scale = (area.width() / size.x).min(area.height() / size.y);
                        p.image(
                            tex.id(),
                            Rect::from_center_size(area.center(), size * scale),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                            Color32::WHITE,
                        );
                    } else {
                        p.text(
                            area.center(),
                            Align2::CENTER_CENTER,
                            if session.is_some() {
                                "Waiting for video"
                            } else {
                                "Open Full Control"
                            },
                            FontId::proportional(13.),
                            Color32::LIGHT_GRAY,
                        );
                    }
                    let stats = full
                        .and_then(|s| s.health.as_ref())
                        .filter(|(t, _)| t.elapsed() < Duration::from_secs(15))
                        .map(|(_, h)| h);
                    let values = [
                        ("CPU", stats.map(|h| h.cpu_usage_pct)),
                        (
                            "RAM",
                            stats.and_then(|h| percent(h.used_mem_bytes, h.total_mem_bytes)),
                        ),
                        (
                            "Disk",
                            stats.and_then(|h| percent(h.used_disk_bytes, h.total_disk_bytes)),
                        ),
                    ];
                    for (index, (name, value)) in values.into_iter().enumerate() {
                        let pos = origin + Vec2::new(0., 158. + index as f32 * 18.);
                        let value = value.filter(|v| v.is_finite()).map(|v| v.clamp(0., 100.));
                        let text = value
                            .map_or_else(|| format!("{name}  --"), |v| format!("{name} {v:3.0}%"));
                        p.text(pos, Align2::LEFT_TOP, text, FontId::monospace(11.), color);
                        let bar = Rect::from_min_size(
                            pos + Vec2::new(70., 4.),
                            Vec2::new((width - 88.).max(1.), 6.),
                        );
                        p.rect_filled(bar, 2., Color32::from_gray(85));
                        if let Some(v) = value {
                            p.rect_filled(
                                Rect::from_min_size(bar.min, Vec2::new(bar.width() * v / 100., 6.)),
                                2.,
                                ui.visuals().selection.bg_fill,
                            );
                        }
                    }
                }
            });
        }
        self.0 = active;
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previews_are_bounded_and_keep_aspect_ratio() {
        let mut frame = DecodedFrame {
            seq: 1,
            width: 800,
            height: 600,
            rgba: vec![255; 800 * 600 * 4],
        };
        assert_eq!(thumbnail(&frame).unwrap().size, [192, 144]);
        frame.rgba.pop();
        assert!(thumbnail(&frame).is_none());
    }
    #[test]
    fn gauges_handle_missing_and_inconsistent_totals() {
        assert_eq!(percent(2, 0), None);
        assert_eq!(percent(2, 1), Some(100.));
        assert_eq!(percent(1, 4), Some(25.));
    }
}
