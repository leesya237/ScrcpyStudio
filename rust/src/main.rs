#![windows_subsystem = "windows"]

use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};
use zip::ZipArchive;

const SCRCPY_VERSION: &str = "5.1";
const SCRCPY_SHA256: &str = "c605b06a5875f54dcceecc499dcee0eca0e3102ecfacf738660c12dbcbdc78d4";
const SCRCPY_URL: &str = "https://github.com/Genymobile/scrcpy/releases/download/v5.1/scrcpy-win64-v5.1.zip";

#[derive(Clone)]
struct Device {
    model: String,
    target: String,
    mode: String,
    state: String,
    needs_connect: bool,
}

enum Message {
    Setup(Result<PathBuf, String>),
    Scan(Result<Vec<Device>, String>),
}

struct StudioApp {
    tx: Sender<Message>,
    rx: Receiver<Message>,
    runtime: Option<PathBuf>,
    setup_busy: bool,
    scan_busy: bool,
    devices: Vec<Device>,
    status: String,
    page: usize,
    bitrate: usize,
    fps: usize,
    resolution: usize,
    codec: usize,
    turn_screen_off: bool,
    stay_awake: bool,
    no_audio: bool,
    auto_refresh: bool,
    refresh_seconds: f32,
    last_refresh: f64,
    mirror: Option<Child>,
    dark_mode: bool,
    connect_target: String,
    pairing_target: String,
    pairing_code: String,
    install_prompt: bool,
}

impl StudioApp {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let runtime = find_existing_runtime();
        let ready = runtime.is_some();
        let mut app = Self {
            tx, rx, runtime, setup_busy: false, scan_busy: false,
            devices: Vec::new(),
            status: if ready { "Runtime verified · checking ADB…".into() } else { "Required scrcpy/ADB components need setup.".into() },
            page: 0, bitrate: 1, fps: 1, resolution: 0, codec: 0,
            turn_screen_off: false, stay_awake: true, no_audio: false,
            auto_refresh: true, refresh_seconds: 10.0, last_refresh: 0.0, mirror: None,
            dark_mode: true, connect_target: String::new(),
            pairing_target: String::new(), pairing_code: String::new(),
            install_prompt: !ready,
        };
        if ready { app.refresh(); }
        app
    }

    fn start_setup(&mut self) {
        self.install_prompt = false;
        self.setup_busy = true;
        self.status = "Installing verified scrcpy runtime and ADB…".into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = ensure_runtime().map_err(|e| e.to_string());
            let _ = tx.send(Message::Setup(result));
        });
    }

    fn refresh(&mut self) {
        let Some(runtime) = self.runtime.clone() else { return; };
        if self.scan_busy { return; }
        self.scan_busy = true;
        self.status = "Scanning for Android devices…".into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = scan_devices(&runtime);
            let _ = tx.send(Message::Scan(result));
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                Message::Setup(Ok(path)) => {
                    self.runtime = Some(path);
                    self.setup_busy = false;
                    self.status = "Ready · scrcpy runtime verified".into();
                    self.refresh();
                }
                Message::Setup(Err(err)) => {
                    self.setup_busy = false;
                    self.status = format!("Runtime setup failed: {err}");
                }
                Message::Scan(Ok(devices)) => {
                    self.devices = devices;
                    self.scan_busy = false;
                    self.last_refresh = ctx.input(|i| i.time);
                    self.status = if self.devices.is_empty() {
                        "No devices found · Connect a phone or enable Wireless debugging".into()
                    } else {
                        format!("{} device(s) detected · ADB ready", self.devices.len())
                    };
                }
                Message::Scan(Err(err)) => {
                    self.scan_busy = false;
                    self.status = format!("Device scan failed: {err}");
                }
            }
        }
    }

    fn start_mirror(&mut self, device: &Device) {
        let Some(dir) = self.runtime.as_ref() else { return; };
        if device.state == "unauthorized" || device.state == "offline" {
            self.status = format!("Device is {}. Check its debugging authorization prompt.", device.state);
            return;
        }
        if device.needs_connect {
            if let Err(err) = adb_connect(dir, &device.target) {
                self.status = format!("Wireless ADB connection failed: {err}");
                return;
            }
        }
        let mut cmd = hidden_command(dir.join("scrcpy.exe"));
        cmd.current_dir(dir).args(["-s", &device.target]);
        let bitrates = ["8M", "16M", "24M", "32M"];
        let rates = ["30", "60", "90", "120"];
        let sizes = ["", "1920", "1600", "1280", "1024"];
        cmd.arg(format!("--video-bit-rate={}", bitrates[self.bitrate]));
        cmd.arg(format!("--max-fps={}", rates[self.fps]));
        if !sizes[self.resolution].is_empty() {
            cmd.arg(format!("--max-size={}", sizes[self.resolution]));
        }
        if self.codec != 0 {
            cmd.arg(format!("--video-codec={}", if self.codec == 1 { "h264" } else { "h265" }));
        }
        if self.turn_screen_off { cmd.arg("--turn-screen-off"); }
        if self.stay_awake { cmd.arg("--stay-awake"); }
        if self.no_audio { cmd.arg("--no-audio"); }
        match cmd.spawn() {
            Ok(child) => {
                if let Some(mut old) = self.mirror.take() { let _ = old.kill(); let _ = old.wait(); }
                self.mirror = Some(child);
                self.status = format!("Mirroring {} · {}", device.model, device.target);
            }
            Err(e) => self.status = format!("Could not launch scrcpy: {e}"),
        }
    }
}

impl eframe::App for StudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        let mirror_exited = self.mirror.as_mut()
            .map(|child| matches!(child.try_wait(), Ok(Some(_))))
            .unwrap_or(false);
        if mirror_exited {
            self.mirror = None;
            self.status = "Mirroring session ended.".into();
        }
        let now = ctx.input(|i| i.time);
        if self.auto_refresh && !self.setup_busy && !self.scan_busy &&
            now - self.last_refresh >= self.refresh_seconds as f64 {
            self.refresh();
        }
        draw_ui(self, ctx);
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

impl Drop for StudioApp {
    fn drop(&mut self) {
        // Ensure the scrcpy child process does not outlive the GUI.
        if let Some(mut child) = self.mirror.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn draw_ui(app: &mut StudioApp, ctx: &egui::Context) {
    if app.install_prompt {
        egui::Window::new("Required components not found")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(390.0);
                ui.label("ScrcpyStudio needs the scrcpy runtime, ADB and scrcpy-server files to connect to Android devices.");
                ui.add_space(8.0);
                let adb_found = find_executable_on_path("adb.exe").is_some();
                let scrcpy_found = find_executable_on_path("scrcpy.exe").is_some();
                ui.label(format!("ADB in PATH: {}", if adb_found { "Detected" } else { "Not found" }));
                ui.label(format!("scrcpy in PATH: {}", if scrcpy_found { "Detected" } else { "Not found" }));
                ui.label("A complete compatible runtime was not found. Install the verified official scrcpy package now? It includes ADB.");
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("Install now").clicked() {
                        app.start_setup();
                    }
                    if ui.button("Not now").clicked() {
                        app.install_prompt = false;
                        app.status = "Setup skipped · install scrcpy runtime and ADB to use device features.".into();
                    }
                });
            });
    }
    // Fluent glass palette: translucent fills + subtle borders, with no blur,
    // shaders, or per-frame image effects. This keeps rendering inexpensive.
    let mut visuals = if app.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() };
    let accent = egui::Color32::from_rgb(0, 120, 212);
    let glass_fill = if app.dark_mode {
        egui::Color32::from_rgba_unmultiplied(38, 45, 58, 224)
    } else {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 224)
    };
    let glass_border = if app.dark_mode {
        egui::Color32::from_rgba_unmultiplied(180, 198, 220, 42)
    } else {
        egui::Color32::from_rgba_unmultiplied(80, 105, 130, 42)
    };
    visuals.selection.bg_fill = egui::Color32::from_rgb(0, 103, 192);
    visuals.window_fill = if app.dark_mode {
        egui::Color32::from_rgb(20, 24, 32)
    } else {
        egui::Color32::from_rgb(238, 243, 249)
    };
    visuals.panel_fill = if app.dark_mode {
        egui::Color32::from_rgb(24, 29, 39)
    } else {
        egui::Color32::from_rgb(232, 239, 247)
    };
    visuals.widgets.noninteractive.bg_fill = glass_fill;
    visuals.widgets.inactive.bg_fill = if app.dark_mode {
        egui::Color32::from_rgba_unmultiplied(64, 74, 91, 190)
    } else {
        egui::Color32::from_rgba_unmultiplied(218, 229, 241, 210)
    };
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(55, 91, 125);
    visuals.widgets.active.bg_fill = accent;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, glass_border);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, glass_border);
    ctx.set_visuals(visuals);

    let card = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
        egui::Frame::none()
            .fill(glass_fill)
            .stroke(egui::Stroke::new(1.0, glass_border))
            .rounding(egui::Rounding::same(14.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| add(ui));
    };

    egui::SidePanel::left("sidebar")
        .frame(egui::Frame::none()
            .fill(if app.dark_mode {
                egui::Color32::from_rgba_unmultiplied(28, 34, 46, 242)
            } else {
                egui::Color32::from_rgba_unmultiplied(244, 248, 253, 242)
            })
            .stroke(egui::Stroke::new(1.0, glass_border)))
        .exact_width(226.0).resizable(false).show(ctx, |ui| {
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(egui::RichText::new("▣").color(egui::Color32::from_rgb(0, 120, 212)).size(29.0));
            ui.vertical(|ui| {
                ui.heading(egui::RichText::new("ScrcpyStudio").size(19.0));
                ui.label(egui::RichText::new("ANDROID DEVICE CONTROL").size(9.0).weak());
            });
        });
        ui.add_space(30.0);
        ui.label(egui::RichText::new("WORKSPACE").weak().size(10.0));
        ui.add_space(8.0);
        for (i, label) in ["Home", "Devices", "Settings", "About"].iter().enumerate() {
            let selected = app.page == i;
            let button = egui::Button::new(egui::RichText::new(format!("{}    {}", ["⌂", "▣", "⚙", "ⓘ"][i], label)).size(14.0))
                .fill(if selected { egui::Color32::from_rgb(0, 103, 192) } else { egui::Color32::TRANSPARENT })
                .min_size(egui::vec2(198.0, 42.0));
            if ui.add(button).clicked() { app.page = i; }
            ui.add_space(5.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.label(egui::RichText::new("ScrcpyStudio · v3.0").weak().size(10.0));
            ui.label(egui::RichText::new("● Runtime status").color(egui::Color32::from_rgb(65, 190, 120)).size(10.0));
            ui.add_space(14.0);
        });
    });

    egui::TopBottomPanel::bottom("status")
        .frame(egui::Frame::none()
            .fill(if app.dark_mode {
                egui::Color32::from_rgba_unmultiplied(30, 37, 49, 238)
            } else {
                egui::Color32::from_rgba_unmultiplied(246, 249, 253, 238)
            })
            .stroke(egui::Stroke::new(1.0, glass_border)))
        .exact_height(42.0).show(ctx, |ui| {
        ui.horizontal_centered(|ui| {
            ui.add_space(12.0);
            ui.label(egui::RichText::new("●").color(egui::Color32::from_rgb(65, 190, 120)));
            ui.label(&app.status);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.mirror.is_some() && ui.button("■  Stop mirroring").clicked() {
                    if let Some(mut child) = app.mirror.take() { let _ = child.kill(); let _ = child.wait(); }
                    app.status = "Mirroring stopped.".into();
                }
                ui.add_space(10.0);
            });
        });
    });

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(if app.dark_mode {
            egui::Color32::from_rgb(20, 24, 32)
        } else {
            egui::Color32::from_rgb(238, 243, 249)
        }))
        .show(ctx, |ui| {
        ui.add_space(14.0);
        let (title, subtitle) = match app.page {
            0 => ("ScrcpyStudio", "Your Android devices, connected and ready."),
            1 => ("Device manager", "Manage USB and wireless Android connections."),
            2 => ("Settings", "Configure mirroring quality and app preferences."),
            _ => ("About ScrcpyStudio", "A lightweight desktop interface powered by official scrcpy."),
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading(egui::RichText::new(title).size(26.0));
                ui.label(egui::RichText::new(subtitle).weak());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!app.setup_busy && !app.scan_busy, egui::Button::new("⟳  Refresh devices").min_size(egui::vec2(142.0, 36.0))).clicked() {
                    app.refresh();
                }
            });
        });
        ui.add_space(20.0);

        match app.page {
            0 => {
                card(ui, &mut |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(22.0);
                        ui.label(egui::RichText::new("▣").size(54.0).color(egui::Color32::from_rgb(0, 145, 230)));
                        ui.add_space(8.0);
                        if app.devices.is_empty() {
                            ui.heading(egui::RichText::new("No Device Connected").size(25.0));
                            ui.label(egui::RichText::new("Connect an Android phone using USB or Wireless debugging to get started.").weak());
                        } else {
                            ui.heading(egui::RichText::new(format!("{} device(s) connected", app.devices.len())).size(25.0));
                            ui.label(egui::RichText::new("Your Android device is ready to mirror.").weak());
                        }
                        ui.add_space(12.0);
                        if app.devices.is_empty() {
                            if ui.button("＋  Connect a device").clicked() { app.page = 1; }
                        } else {
                            let devices = app.devices.clone();
                            for device in devices {
                                if ui.button(format!("▶  Start mirroring · {}", device.model)).clicked() {
                                    app.start_mirror(&device);
                                }
                            }
                        }
                        ui.add_space(18.0);
                    });
                });
                ui.add_space(14.0);
                ui.columns(3, |columns| {
                    card(&mut columns[0], &mut |ui| {
                        ui.label(egui::RichText::new("START").weak().size(10.0));
                        ui.add_space(5.0);
                        ui.heading("Mirror device");
                        ui.label(egui::RichText::new("Launch the official scrcpy window.").weak().size(11.0));
                        if ui.add_enabled(!app.devices.is_empty(), egui::Button::new("Start mirroring")).clicked() {
                            if let Some(device) = app.devices.first().cloned() { app.start_mirror(&device); }
                        }
                    });
                    card(&mut columns[1], &mut |ui| {
                        ui.label(egui::RichText::new("PREFERENCES").weak().size(10.0));
                        ui.add_space(5.0);
                        ui.heading("Settings");
                        ui.label(egui::RichText::new("Video quality and app preferences.").weak().size(11.0));
                        if ui.button("Open settings").clicked() { app.page = 2; }
                    });
                    card(&mut columns[2], &mut |ui| {
                        ui.label(egui::RichText::new("ACTIVITY").weak().size(10.0));
                        ui.add_space(5.0);
                        ui.heading("Logs & status");
                        ui.label(egui::RichText::new("Latest runtime and device status.").weak().size(11.0));
                        ui.label(egui::RichText::new(&app.status).weak().size(10.0));
                    });
                });
                ui.add_space(14.0);
                card(ui, &mut |ui| {
                    ui.heading("Quick Actions");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("↻  Refresh devices").clicked() { app.refresh(); }
                        if ui.button("▣  Device manager").clicked() { app.page = 1; }
                        if ui.button("⚙  Settings").clicked() { app.page = 2; }
                        if app.mirror.is_some() && ui.button("■  Stop mirroring").clicked() {
                            if let Some(mut child) = app.mirror.take() { let _ = child.kill(); let _ = child.wait(); }
                            app.status = "Mirroring stopped.".into();
                        }
                    });
                });
            }
            1 => {
                card(ui, &mut |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Connected devices");
                        ui.label(egui::RichText::new(format!("{} devices", app.devices.len())).weak());
                    });
                    ui.label(egui::RichText::new("USB devices are detected automatically. For wireless debugging, enter the connection address shown by Android.").weak());
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut app.connect_target).hint_text("Connect address · 192.168.1.20:port").desired_width(330.0));
                        if ui.button("＋  Connect").clicked() {
                            let target = app.connect_target.trim().to_string();
                            if target.is_empty() {
                                app.status = "Enter the connect IP address and port from Android Wireless debugging.".into();
                            } else if let Some(dir) = app.runtime.clone() {
                                app.status = match adb_connect(&dir, &target) {
                                    Ok(message) => format!("ADB: {message}"),
                                    Err(err) => format!("ADB connection failed: {err}"),
                                };
                                app.refresh();
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.collapsing("Pair a new Android 11+ wireless device", |ui| {
                        ui.label(egui::RichText::new("Use the separate IP:PAIRING-PORT and 6-digit code shown by Developer options → Wireless debugging → Pair device with pairing code.").weak());
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut app.pairing_target).hint_text("Pairing address · 192.168.1.20:37123").desired_width(250.0));
                            ui.add(egui::TextEdit::singleline(&mut app.pairing_code).hint_text("Pairing code").desired_width(115.0));
                            if ui.button("Pair").clicked() {
                                let target = app.pairing_target.trim().to_string();
                                let code = app.pairing_code.trim().to_string();
                                if target.is_empty() || code.is_empty() {
                                    app.status = "Enter both the pairing address and pairing code.".into();
                                } else if let Some(dir) = app.runtime.clone() {
                                    app.status = match adb_pair(&dir, &target, &code) {
                                        Ok(message) => format!("Pairing successful: {message}. Now enter the separate connect address above."),
                                        Err(err) => format!("ADB pairing failed: {err}"),
                                    };
                                    app.pairing_code.clear();
                                    app.refresh();
                                }
                            }
                        });
                    });
                    ui.add_space(12.0);
                    if app.devices.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(22.0);
                            ui.heading("No devices found");
                            ui.label(egui::RichText::new("Check USB debugging or connect using a wireless address above.").weak());
                            ui.add_space(18.0);
                        });
                    } else {
                        let devices = app.devices.clone();
                        for device in devices {
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("▣").size(26.0).color(egui::Color32::from_rgb(0, 120, 212)));
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(&device.model).strong().size(15.0));
                                    ui.label(egui::RichText::new(format!("{} · {}", device.mode, device.target)).weak().size(11.0));
                                    ui.colored_label(if device.state == "device" { egui::Color32::from_rgb(65, 190, 120) } else { egui::Color32::YELLOW }, format!("●  {}", device.state));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add_enabled(device.state == "device" || device.needs_connect, egui::Button::new("▶  Mirror")).clicked() { app.start_mirror(&device); }
                                    if ui.button("Copy address").clicked() { ctx.copy_text(device.target.clone()); app.status = "Device address copied.".into(); }
                                });
                            });
                        }
                    }
                });
            }
            2 => {
                card(ui, &mut |ui| {
                    ui.heading("Video quality");
                    ui.label(egui::RichText::new("Choose the balance between clarity and performance.").weak());
                    ui.add_space(12.0);
                    egui::Grid::new("mirror_settings").num_columns(2).spacing([34.0, 16.0]).show(ui, |ui| {
                        ui.label("Video bitrate");
                        egui::ComboBox::from_id_salt("bitrate").selected_text(["8 Mbps", "16 Mbps", "24 Mbps", "32 Mbps"][app.bitrate]).show_ui(ui, |ui| {
                            for (i, value) in ["8 Mbps", "16 Mbps", "24 Mbps", "32 Mbps"].iter().enumerate() { ui.selectable_value(&mut app.bitrate, i, *value); }
                        }); ui.end_row();
                        ui.label("Frame rate");
                        egui::ComboBox::from_id_salt("fps").selected_text(["30 FPS", "60 FPS", "90 FPS", "120 FPS"][app.fps]).show_ui(ui, |ui| {
                            for (i, value) in ["30 FPS", "60 FPS", "90 FPS", "120 FPS"].iter().enumerate() { ui.selectable_value(&mut app.fps, i, *value); }
                        }); ui.end_row();
                        ui.label("Maximum resolution");
                        egui::ComboBox::from_id_salt("resolution").selected_text(["Native", "1920 px", "1600 px", "1280 px", "1024 px"][app.resolution]).show_ui(ui, |ui| {
                            for (i, value) in ["Native", "1920 px", "1600 px", "1280 px", "1024 px"].iter().enumerate() { ui.selectable_value(&mut app.resolution, i, *value); }
                        }); ui.end_row();
                        ui.label("Video codec");
                        egui::ComboBox::from_id_salt("codec").selected_text(["Auto", "H.264", "H.265"][app.codec]).show_ui(ui, |ui| {
                            for (i, value) in ["Auto", "H.264", "H.265"].iter().enumerate() { ui.selectable_value(&mut app.codec, i, *value); }
                        }); ui.end_row();
                    });
                    ui.separator();
                    ui.heading("Device behavior");
                    ui.checkbox(&mut app.stay_awake, "Keep device awake while mirroring");
                    ui.checkbox(&mut app.turn_screen_off, "Turn off the physical device screen");
                    ui.checkbox(&mut app.no_audio, "Disable audio forwarding");
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Select a device in the Devices page and press Mirror to start a session.").weak());
                    if ui.button("Open device manager").clicked() { app.page = 1; }
                });
                ui.add_space(12.0);
                card(ui, &mut |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Current session");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if app.mirror.is_some() {
                                if ui.button("■  Stop session").clicked() {
                                    if let Some(mut child) = app.mirror.take() { let _ = child.kill(); let _ = child.wait(); }
                                    app.status = "Mirroring stopped.".into();
                                }
                            } else { ui.label(egui::RichText::new("Not active").weak()); }
                        });
                    });
                });
            }
            _ => {
                card(ui, &mut |ui| {
                    ui.heading("Appearance");
                    ui.label(egui::RichText::new("Choose the look that feels right for your desktop.").weak());
                    ui.horizontal(|ui| {
                        if ui.selectable_label(app.dark_mode, "◐  Dark").clicked() { app.dark_mode = true; }
                        if ui.selectable_label(!app.dark_mode, "☀  Light").clicked() { app.dark_mode = false; }
                    });
                    ui.separator();
                    ui.heading("Device discovery");
                    ui.checkbox(&mut app.auto_refresh, "Automatically refresh device list");
                    ui.horizontal(|ui| {
                        ui.label("Refresh interval");
                        ui.add(egui::Slider::new(&mut app.refresh_seconds, 3.0..=30.0).suffix(" sec"));
                    });
                    ui.separator();
                    ui.heading("Runtime");
                    ui.label(format!("scrcpy version: {}", SCRCPY_VERSION));
                    ui.label(if app.runtime.is_some() { "Runtime status: verified and ready" } else { "Runtime status: preparing" });
                    ui.label(egui::RichText::new("Runtime files are downloaded separately and verified before use.").weak());
                    ui.label(egui::RichText::new("Sandboxie: runtime stays in sandboxed LocalAppData; first-run setup needs network and write access.").weak());
                    ui.separator();
                    ui.heading("About ScrcpyStudio");
                    ui.label("A lightweight Rust desktop interface for Android screen mirroring.");
                });
            }
        }
    });
}

fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

fn app_data_dir() -> Result<PathBuf, String> {
    // Sandboxie normally virtualizes LOCALAPPDATA. Prefer that location so
    // runtime downloads stay inside the active sandbox and are discarded with it.
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE")
            .map(|profile| PathBuf::from(profile).join("AppData").join("Local")))
        .ok_or_else(|| "Could not locate the Windows user AppData folder. Check the sandbox's environment settings.".to_string())?;
    Ok(base.join("ScrcpyStudio").join("runtime"))
}

fn find_tool_dir(root: &Path) -> Option<PathBuf> {
    if root.join("adb.exe").is_file() && root.join("scrcpy.exe").is_file() && root.join("scrcpy-server").is_file() {
        return Some(root.to_path_buf());
    }
    for entry in fs::read_dir(root).ok()? {
        let path = entry.ok()?.path();
        if path.is_dir() {
            if let Some(found) = find_tool_dir(&path) { return Some(found); }
        }
    }
    None
}

fn find_executable_on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for directory in std::env::split_paths(&paths) {
        let candidate = directory.join(name);
        if candidate.is_file() { return Some(candidate); }
    }
    None
}

fn find_existing_runtime() -> Option<PathBuf> {
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            if let Some(found) = find_tool_dir(&directory) { return Some(found); }
        }
    }
    app_data_dir().ok().and_then(|root| find_tool_dir(&root))
}

fn ensure_runtime() -> Result<PathBuf, Box<dyn std::error::Error + Send + Sync>> {
    let root = app_data_dir().map_err(|e| io::Error::new(io::ErrorKind::NotFound, e))?;
    fs::create_dir_all(&root).map_err(|e| io::Error::new(
        e.kind(),
        format!("Cannot create runtime folder '{}'. If running in Sandboxie, allow writes to the sandboxed LocalAppData folder. Details: {e}", root.display()),
    ))?;
    if let Some(dir) = find_tool_dir(&root) { return Ok(dir); }

    let archive_path = root.join(format!("scrcpy-{SCRCPY_VERSION}.zip"));
    let response = ureq::get(SCRCPY_URL).timeout(Duration::from_secs(90)).call()?;
    let mut reader = response.into_reader();
    let mut output = File::create(&archive_path)?;
    io::copy(&mut reader, &mut output)?;
    output.flush()?;

    let bytes = fs::read(&archive_path)?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != SCRCPY_SHA256 {
        let _ = fs::remove_file(&archive_path);
        return Err("scrcpy download failed SHA-256 verification".into());
    }

    let file = File::open(&archive_path)?;
    let mut archive = ZipArchive::new(file)?;
    for i in 0..archive.len() {
        let mut item = archive.by_index(i)?;
        let Some(relative) = item.enclosed_name().map(|p| p.to_owned()) else { continue; };
        let destination = root.join(relative);
        if item.is_dir() {
            fs::create_dir_all(&destination)?;
        } else {
            if let Some(parent) = destination.parent() { fs::create_dir_all(parent)?; }
            let mut out = File::create(destination)?;
            io::copy(&mut item, &mut out)?;
        }
    }
    let _ = fs::remove_file(&archive_path);
    find_tool_dir(&root).ok_or_else(|| "Verified archive did not contain the required scrcpy files".into())
}

fn adb_output(dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = hidden_command(dir.join("adb.exe"))
        .current_dir(dir)
        .args(args)
        .output()
        .map_err(|e| format!("Could not start bundled adb.exe: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = [stdout, stderr].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    if !output.status.success() {
        return Err(if combined.is_empty() {
            format!("adb {:?} exited with {}", args, output.status)
        } else { combined });
    }
    Ok(combined)
}

fn valid_adb_endpoint(target: &str) -> bool {
    let target = target.trim();
    if target.is_empty() || target.chars().any(char::is_whitespace) { return false; }

    // Accept IPv4/hostname endpoints and bracketed IPv6 endpoints.
    let (host, port) = if let Some(rest) = target.strip_prefix('[') {
        let Some((host, suffix)) = rest.split_once(']') else { return false; };
        let Some(port) = suffix.strip_prefix(':') else { return false; };
        if host.parse::<std::net::Ipv6Addr>().is_err() { return false; }
        (host, port)
    } else {
        let Some((host, port)) = target.rsplit_once(':') else { return false; };
        if host.is_empty() || host.contains(':') { return false; }
        (host, port)
    };

    !host.is_empty() && !host.starts_with('.') && !host.ends_with('.') &&
        port.parse::<u16>().map(|p| p != 0).unwrap_or(false)
}

fn adb_connect(dir: &Path, target: &str) -> Result<String, String> {
    let target = target.trim();
    if !valid_adb_endpoint(target) {
        return Err("Enter the connect address and port shown under Android → Developer options → Wireless debugging (for example 192.168.1.20:37123). Do not use the pairing port.".into());
    }
    let _ = adb_output(dir, &["start-server"])?;
    let message = adb_output(dir, &["connect", target])?;
    let lower = message.to_ascii_lowercase();
    if lower.contains("failed") || lower.contains("unable") || lower.contains("cannot connect") ||
        lower.contains("connection refused") || lower.contains("no route to host") ||
        lower.contains("timed out") || lower.contains("error:") {
        return Err(format!("ADB could not connect to {target}: {message}\nCheck that the phone and PC are on the same network, Wireless debugging is enabled, and you used the current connect port."));
    }
    if lower.contains("connected to") || lower.contains("already connected to") {
        return Ok(message);
    }
    Err(if message.is_empty() {
        format!("ADB returned no confirmation for {target}. Refresh the device list and check the ADB diagnostics.")
    } else {
        format!("ADB did not confirm the connection: {message}")
    })
}

fn adb_pair(dir: &Path, target: &str, code: &str) -> Result<String, String> {
    let target = target.trim();
    if !valid_adb_endpoint(target) {
        return Err("Enter the pairing IP address and pairing port shown in Android's 'Pair device with pairing code' screen. This is not the connect port.".into());
    }
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err("The Android pairing code must contain exactly 6 digits.".into());
    }
    let _ = adb_output(dir, &["start-server"])?;
    let message = adb_output(dir, &["pair", target, code])?;
    if !message.to_ascii_lowercase().contains("successfully paired") {
        return Err(if message.is_empty() {
            "ADB did not confirm pairing. The code may have expired, or the pairing port may have changed. Reopen 'Pair device with pairing code' on the phone and try again.".into()
        } else {
            format!("ADB pairing was not confirmed: {message}")
        });
    }
    Ok(message)
}

fn scan_devices(dir: &Path) -> Result<Vec<Device>, String> {
    let _ = adb_output(dir, &["start-server"])?;
    let output = hidden_command(dir.join("adb.exe"))
        .current_dir(dir)
        .args(["devices", "-l"])
        .output()
        .map_err(|e| format!("Could not run adb devices: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let details = [stdout.trim(), stderr.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        return Err(if details.is_empty() { format!("adb devices exited with {}", output.status) } else { details });
    }

    let mut devices = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 || parts[0].starts_with("List") || parts[0].starts_with('*') { continue; }
        let target = parts[0].to_string();
        let state = parts[1].to_string();
        let model = parts.iter().find(|p| p.starts_with("model:"))
            .map(|p| p.trim_start_matches("model:").replace('_', " "))
            .unwrap_or_else(|| "Android Device".into());
        let mode = if target.contains(':') { "Wi-Fi (ADB)" } else { "USB" };
        devices.push(Device { model, target, mode: mode.into(), state, needs_connect: false });
    }

    // mDNS discovery is best-effort: connected USB/Wi-Fi devices remain usable
    // even when multicast discovery is blocked by the host or a Sandboxie policy.
    if let Ok(mdns) = adb_output(dir, &["mdns", "services"]) {
        for line in mdns.lines() {
            if line.contains("_adb-tls-connect._tcp") {
                if let Some(target) = line.split_whitespace().find(|token| {
                    valid_adb_endpoint(token)
                }) {
                    if !devices.iter().any(|d| d.target == target) {
                        devices.push(Device { model: "Wireless ADB (available to connect)".into(), target: target.into(), mode: "Wi-Fi · mDNS".into(), state: "discoverable".into(), needs_connect: true });
                    }
                }
            }
        }
    }
    Ok(devices)
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 620.0])
            .with_title("ScrcpyStudio"),
        ..Default::default()
    };
    eframe::run_native("ScrcpyStudio", options, Box::new(|_cc| Ok(Box::new(StudioApp::new()))))
}
