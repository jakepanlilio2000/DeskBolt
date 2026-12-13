use crate::config::{ServerConfig, default_data_dir, load_or_generate_identity};
use eframe::egui::{self, Color32, RichText, ViewportCommand};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread::JoinHandle,
    time::Duration,
};
use tokio::sync::watch;
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{SW_HIDE, SW_RESTORE, SetForegroundWindow, ShowWindowAsync},
};

static LISTENERS: AtomicUsize = AtomicUsize::new(0);
static VIEWERS: AtomicUsize = AtomicUsize::new(0);
pub(crate) struct Activity(&'static AtomicUsize);
impl Activity {
    fn acquire(counter: &'static AtomicUsize) -> Self {
        counter.fetch_add(1, Ordering::Relaxed);
        Self(counter)
    }
    pub fn listener() -> Self {
        Self::acquire(&LISTENERS)
    }
    pub fn viewer() -> Self {
        Self::acquire(&VIEWERS)
    }
}
impl Drop for Activity {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub(crate) enum Action {
    Open,
    Settings,
    Disconnect,
    Stop,
    Exit,
}
pub(crate) struct WindowLink {
    hwnd: isize,
    ready: Arc<AtomicBool>,
    tx: mpsc::Sender<Action>,
    ctx: egui::Context,
}
impl WindowLink {
    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::Release);
        if !ready {
            self.send(Action::Open);
        }
    }
    pub fn send(&self, action: Action) {
        let show = matches!(action, Action::Open | Action::Settings);
        if self.tx.send(action).is_err() {
            return;
        }
        // Restore directly from the tray thread, including when redraws are suspended.
        if show {
            unsafe {
                let hwnd = HWND(self.hwnd as *mut _);
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        self.ctx.request_repaint();
    }
}
struct Worker {
    stop: watch::Sender<bool>,
    handle: JoinHandle<Result<(), String>>,
}
struct Dashboard {
    worker: Option<Worker>,
    tray: Option<JoinHandle<()>>,
    stop_tray: watch::Sender<bool>,
    ready: Arc<AtomicBool>,
    hwnd: isize,
    actions: mpsc::Receiver<Action>,
    address: String,
    fingerprint: String,
    message: String,
    settings: Option<std::process::Child>,
}
impl Dashboard {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, actions) = mpsc::channel();
        let (stop_tray, rx) = watch::channel(false);
        let ready = Arc::new(AtomicBool::new(false));
        let hwnd = match cc.window_handle().map(|w| w.as_raw()) {
            Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
            _ => 0,
        };
        let mut app = Self {
            worker: None,
            tray: None,
            stop_tray,
            ready,
            hwnd,
            actions,
            address: String::new(),
            fingerprint: String::new(),
            message: String::new(),
            settings: None,
        };
        if let Ok(cfg) = app.reload()
            && cfg.show_tray_icon
            && hwnd != 0
        {
            let link = WindowLink {
                hwnd,
                ready: app.ready.clone(),
                tx,
                ctx: cc.egui_ctx.clone(),
            };
            app.tray =
                crate::platform::windows::start_host_tray(rx, app.stop_tray.clone(), Some(link));
        }
        app
    }
    fn reload(&mut self) -> Result<ServerConfig, String> {
        match ServerConfig::load_or_default(&default_data_dir()) {
            Ok(cfg) => {
                self.address = format!("{}:{}", cfg.bind_addr, cfg.port);
                self.message = if cfg.users.is_empty() && cfg.password_hash.is_none() {
                    "Set a password in Settings before starting.".into()
                } else {
                    "Start sharing when you are ready to accept connections.".into()
                };
                Ok(cfg)
            }
            Err(error) => {
                self.message = error.clone();
                Err(error)
            }
        }
    }
    fn start(&mut self) -> Result<(), String> {
        if self.worker.is_some() {
            return Ok(());
        }
        let cfg = self.reload()?;
        if cfg.users.is_empty() {
            cfg.load_credential()?;
        }
        let identity = load_or_generate_identity(&cfg, false)?;
        self.fingerprint = deskbolt_proto::format_fingerprint(&identity.fingerprint);
        let (stop, rx) = watch::channel(false);
        let controls = (stop.clone(), rx);
        let handle = std::thread::spawn(move || crate::run_managed(None, Some(controls)));
        self.worker = Some(Worker { stop, handle });
        self.message =
            "Connections require authentication. Verify the fingerprint with your viewer.".into();
        Ok(())
    }
    fn stop(&mut self) {
        if let Some(worker) = &self.worker {
            let _ = worker.stop.send(true);
        }
    }
    fn settings(&mut self) {
        if self.settings.is_some() {
            self.message = "Settings are already open.".into();
            return;
        }
        match std::env::current_exe()
            .and_then(|exe| std::process::Command::new(exe).arg("--settings").spawn())
        {
            Ok(child) => self.settings = Some(child),
            Err(e) => self.message = e.to_string(),
        }
    }
    fn disconnect(&mut self) {
        crate::platform::disconnect_signal().send_modify(|v| *v = v.wrapping_add(1));
        self.message = "Disconnected the current viewers.".into();
    }
    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(action) = self.actions.try_recv() {
            match action {
                Action::Open => ctx.send_viewport_cmd(ViewportCommand::Focus),
                Action::Settings => self.settings(),
                Action::Disconnect => self.disconnect(),
                Action::Stop => self.stop(),
                Action::Exit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        if self
            .settings
            .as_mut()
            .is_some_and(|p| !matches!(p.try_wait(), Ok(None)))
        {
            self.settings = None;
            if self.worker.is_none() {
                let _ = self.reload();
            } else {
                self.message = "Stop and restart sharing to apply saved changes.".into();
            }
        }
        if self.worker.as_ref().is_some_and(|w| w.handle.is_finished())
            && let Some(w) = self.worker.take()
        {
            self.message = match w.handle.join() {
                Ok(Ok(())) => "Sharing stopped.".into(),
                Ok(Err(e)) => e,
                Err(_) => "The host stopped unexpectedly.".into(),
            };
        }
    }
    fn minimize(&self) {
        if self.ready.load(Ordering::Acquire) {
            unsafe {
                let _ = ShowWindowAsync(HWND(self.hwnd as *mut _), SW_HIDE);
            }
        }
    }
}
impl Drop for Dashboard {
    fn drop(&mut self) {
        self.stop();
        let _ = self.stop_tray.send(true);
        if let Some(tray) = self.tray.take() {
            let _ = tray.join();
        }
        if let Some(w) = self.worker.take() {
            let _ = w.handle.join();
        }
    }
}
impl eframe::App for Dashboard {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        ctx.request_repaint_after(Duration::from_millis(500));
        let can_hide = self.ready.load(Ordering::Acquire);
        if can_hide && ctx.input(|i| i.viewport().minimized == Some(true)) {
            self.minimize();
        }
        let count = VIEWERS.load(Ordering::Relaxed);
        let live = LISTENERS.load(Ordering::Relaxed) > 0;
        let state = match &self.worker {
            None => "Sharing is off",
            Some(w) if *w.stop.borrow() => "Stopping…",
            Some(_) if live => "Ready for connections",
            Some(_) => "Starting…",
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(22.0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10., 12.);
                ui.horizontal(|ui| {
                    ui.heading("DeskBolt Host");
                    ui.weak(env!("CARGO_PKG_VERSION"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Settings…").clicked() {
                            self.settings();
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.colored_label(
                        if live {
                            Color32::from_rgb(45, 180, 127)
                        } else {
                            ui.visuals().weak_text_color()
                        },
                        "●",
                    );
                    ui.label(RichText::new(state).size(21.).strong());
                });
                egui::Grid::new("host_details")
                    .spacing([28., 12.])
                    .show(ui, |ui| {
                        ui.weak("Listening address");
                        ui.monospace(&self.address);
                        ui.end_row();
                        ui.weak("Connected viewers");
                        ui.strong(count.to_string());
                        ui.end_row();
                        ui.weak("Security");
                        ui.label("TLS 1.3 · Authentication required");
                        ui.end_row();
                    });
                ui.horizontal_wrapped(|ui| {
                    if self.worker.is_none() {
                        if ui
                            .add_enabled(
                                self.settings.is_none(),
                                egui::Button::new("Start Sharing").min_size([140., 32.].into()),
                            )
                            .clicked()
                            && let Err(e) = self.start()
                        {
                            self.message = e;
                        }
                    } else if ui
                        .add_sized([140., 32.], egui::Button::new("Stop Sharing"))
                        .clicked()
                    {
                        self.stop();
                    }
                    if ui
                        .add_enabled(count > 0, egui::Button::new("Disconnect All"))
                        .clicked()
                    {
                        self.disconnect();
                    }
                    if can_hide && ui.button("Minimize to Tray").clicked() {
                        self.minimize();
                    }
                });
                if live {
                    ui.horizontal(|ui| {
                        ui.strong("Certificate fingerprint");
                        if ui.small_button("Copy").clicked() {
                            ctx.copy_text(self.fingerprint.clone());
                        }
                    });
                    ui.add(egui::Label::new(RichText::new(&self.fingerprint).monospace()).wrap());
                }
                ui.separator();
                ui.label(&self.message);
                ui.weak(if can_hide {
                    "Double-click the tray icon to return. Closing this window stops sharing."
                } else {
                    "Closing this window stops sharing."
                });
            });
    }
}
pub fn run() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DeskBolt Host")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!(
                    "../../../assets/icons/deskbolt-256.png"
                ))
                .expect("Embedded application icon"),
            )
            .with_inner_size([650., 430.])
            .with_min_inner_size([560., 420.]),
        ..Default::default()
    };
    eframe::run_native(
        "DeskBolt Host",
        options,
        Box::new(|cc| Ok(Box::new(Dashboard::new(cc)))),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_released_on_every_exit() {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let first = Activity::acquire(&COUNT);
        {
            let _second = Activity::acquire(&COUNT);
            assert_eq!(COUNT.load(Ordering::Relaxed), 2);
        }
        drop(first);
        assert_eq!(COUNT.load(Ordering::Relaxed), 0);
    }
}
