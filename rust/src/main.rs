use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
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
}

impl StudioApp {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            tx, rx, runtime: None, setup_busy: true, scan_busy: false,
            devices: Vec::new(), status: "Preparing scrcpy runtime…".into(),
            page: 0, bitrate: 1, fps: 1, resolution: 0, codec: 0,
            turn_screen_off: false, stay_awake: true, no_audio: false,
            auto_refresh: true, refresh_seconds: 10.0, last_refresh: 0.0, mirror: None,
        };
        app.start_setup();
        app
    }

    fn start_setup(&mut self) {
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
            match Command::new(dir.join("adb.exe"))
                .args(["connect", &device.target])
                .stdout(Stdio::piped()).stderr(Stdio::piped()).output() {
                Ok(out) if out.status.success() => {}
                Ok(out) => {
                    self.status = format!("ADB connect failed: {}", String::from_utf8_lossy(&out.stdout));
                    return;
                }
                Err(e) => { self.status = format!("ADB error: {e}"); return; }
            }
        }
        let mut cmd = Command::new(dir.join("scrcpy.exe"));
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
                if let Some(mut old) = self.mirror.take() { let _ = old.kill(); }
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

fn draw_ui(app: &mut StudioApp, ctx: &egui::Context) {
    let visuals = egui::Visuals::dark();
    ctx.set_visuals(visuals);
    egui::SidePanel::left("sidebar").exact_width(218.0).resizable(false).show(ctx, |ui| {
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.heading(egui::RichText::new("▶").color(egui::Color32::from_rgb(0, 120, 212)).size(30.0));
            ui.vertical(|ui| {
                ui.heading("ScrcpyStudio");
                ui.label(egui::RichText::new("ANDROID DEVICE CONTROL").size(9.0).weak());
            });
        });
        ui.add_space(34.0);
        for (i, label) in ["Overview", "Devices", "Mirroring", "Settings"].iter().enumerate() {
            let selected = app.page == i;
            let button = egui::Button::new(egui::RichText::new(format!("{}   {}", ["⌂", "▣", "▤", "⚙"][i], label)).size(15.0))
                .fill(if selected { egui::Color32::from_rgb(0, 103, 192) } else { egui::Color32::TRANSPARENT })
                .min_size(egui::vec2(188.0, 42.0));
            if ui.add(button).clicked() { app.page = i; }
            ui.add_space(5.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.label(egui::RichText::new("Rust edition · v1.1.0").weak().size(10.0));
            ui.label(egui::RichText::new("Powered by scrcpy").weak().size(10.0));
            ui.add_space(12.0);
        });
    });

    egui::TopBottomPanel::bottom("status").exact_height(42.0).show(ctx, |ui| {
        ui.horizontal_centered(|ui| {
            ui.add_space(12.0);
            ui.label(egui::RichText::new("●").color(egui::Color32::from_rgb(65, 190, 120)));
            ui.label(&app.status);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.mirror.is_some() && ui.button("■  Stop mirroring").clicked() {
                    if let Some(mut child) = app.mirror.take() { let _ = child.kill(); }
                    app.status = "Mirroring stopped.".into();
                }
                ui.add_space(10.0);
            });
        });
    });

    egui::CentralPanel::default().show(ctx, |ui| {
        ui.add_space(12.0);
        let (title, subtitle) = match app.page {
            0 => ("Device overview", "Manage and mirror your Android devices"),
            1 => ("Devices", "View connected USB and wireless ADB devices"),
            2 => ("Mirroring", "Configure your screen mirroring session"),
            _ => ("Settings", "Customize ScrcpyStudio behavior"),
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading(egui::RichText::new(title).size(27.0));
                ui.label(egui::RichText::new(subtitle).weak());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!app.setup_busy && !app.scan_busy, egui::Button::new("⟳  Refresh").min_size(egui::vec2(110.0, 36.0))).clicked() {
                    app.refresh();
                }
            });
        });
        ui.add_space(24.0);
        match app.page {
            0 | 1 => {
                egui::Frame::group(ui.style()).rounding(egui::Rounding::same(12.0)).inner_margin(18.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading(format!("Connected devices ({})", app.devices.len()));
                        ui.label(egui::RichText::new("USB · Wireless debugging").weak().size(11.0));
                    });
                    ui.add_space(12.0);
                    if app.devices.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(34.0);
                            ui.heading(egui::RichText::new("▯").size(42.0).color(egui::Color32::from_rgb(90, 150, 210)));
                            ui.label("No Android devices found");
                            ui.label(egui::RichText::new("Connect a phone or enable USB / Wireless debugging.").weak());
                            ui.add_space(24.0);
                        });
                    } else {
                        let devices = app.devices.clone();
                        for device in devices {
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(&device.model).strong().size(16.0));
                                    ui.label(egui::RichText::new(format!("{}  ·  {}", device.mode, device.target)).weak().size(11.0));
                                    ui.colored_label(if device.state == "device" { egui::Color32::from_rgb(70, 200, 120) } else { egui::Color32::YELLOW }, format!("●  {}", device.state));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add_enabled(device.state == "device" || device.needs_connect, egui::Button::new("▶  Mirror").min_size(egui::vec2(112.0, 38.0))).clicked() {
                                        app.start_mirror(&device);
                                    }
                                });
                            });
                        }
                    }
                });
            }
            2 => {
                egui::Frame::group(ui.style()).rounding(egui::Rounding::same(12.0)).inner_margin(20.0).show(ui, |ui| {
                    ui.heading("Mirroring settings");
                    ui.label(egui::RichText::new("Tune quality, performance and device behavior.").weak());
                    ui.add_space(18.0);
                    egui::Grid::new("mirror_settings").num_columns(2).spacing([30.0, 16.0]).show(ui, |ui| {
                        ui.label("Video bitrate");
                        egui::ComboBox::from_id_source("bitrate").selected_text(["8 Mbps", "16 Mbps", "24 Mbps", "32 Mbps"][app.bitrate]).show_ui(ui, |ui| {
                            for (i, s) in ["8 Mbps", "16 Mbps", "24 Mbps", "32 Mbps"].iter().enumerate() { ui.selectable_value(&mut app.bitrate, i, *s); }
                        }); ui.end_row();
                        ui.label("Frame rate");
                        egui::ComboBox::from_id_source("fps").selected_text(["30 FPS", "60 FPS", "90 FPS", "120 FPS"][app.fps]).show_ui(ui, |ui| {
                            for (i, s) in ["30 FPS", "60 FPS", "90 FPS", "120 FPS"].iter().enumerate() { ui.selectable_value(&mut app.fps, i, *s); }
                        }); ui.end_row();
                        ui.label("Resolution");
                        egui::ComboBox::from_id_source("resolution").selected_text(["Native", "1920 px", "1600 px", "1280 px", "1024 px"][app.resolution]).show_ui(ui, |ui| {
                            for (i, s) in ["Native", "1920 px", "1600 px", "1280 px", "1024 px"].iter().enumerate() { ui.selectable_value(&mut app.resolution, i, *s); }
                        }); ui.end_row();
                        ui.label("Codec");
                        egui::ComboBox::from_id_source("codec").selected_text(["Auto", "H.264", "H.265"][app.codec]).show_ui(ui, |ui| {
                            for (i, s) in ["Auto", "H.264", "H.265"].iter().enumerate() { ui.selectable_value(&mut app.codec, i, *s); }
                        }); ui.end_row();
                    });
                    ui.add_space(16.0);
                    ui.checkbox(&mut app.stay_awake, "Keep device awake");
                    ui.checkbox(&mut app.turn_screen_off, "Turn device screen off");
                    ui.checkbox(&mut app.no_audio, "Disable audio");
                    ui.add_space(10.0);
                    if ui.button("Open devices").clicked() { app.page = 1; }
                });
            }
            _ => {
                egui::Frame::group(ui.style()).rounding(egui::Rounding::same(12.0)).inner_margin(20.0).show(ui, |ui| {
                    ui.heading("Device discovery");
                    ui.checkbox(&mut app.auto_refresh, "Automatically refresh device list");
                    ui.horizontal(|ui| {
                        ui.label("Refresh interval");
                        ui.add(egui::Slider::new(&mut app.refresh_seconds, 3.0..=30.0).suffix(" sec"));
                    });
                    ui.separator();
                    ui.heading("About ScrcpyStudio");
                    ui.label("A lightweight Rust desktop interface for Android mirroring.");
                    ui.label(egui::RichText::new(format!("Runtime: scrcpy {}", SCRCPY_VERSION)).weak());
                    ui.label(egui::RichText::new("The verified runtime is installed separately on first launch.").weak());
                });
            }
        }
    });
}

fn app_data_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .ok_or_else(|| "Windows LOCALAPPDATA folder was not found".to_string())?;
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

fn ensure_runtime() -> Result<PathBuf, Box<dyn std::error::Error + Send + Sync>> {
    let root = app_data_dir().map_err(|e| io::Error::new(io::ErrorKind::NotFound, e))?;
    fs::create_dir_all(&root)?;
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

fn scan_devices(dir: &Path) -> Result<Vec<Device>, String> {
    let output = Command::new(dir.join("adb.exe")).args(["devices", "-l"]).output().map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout);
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

    let mdns = Command::new(dir.join("adb.exe")).args(["mdns", "services"]).output();
    if let Ok(out) = mdns {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if line.contains("_adb-tls-connect._tcp") {
                if let Some(target) = line.split_whitespace().find(|s| s.matches(':').count() == 1 && s.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)) {
                    if !devices.iter().any(|d| d.target == target) {
                        devices.push(Device { model: "Wireless ADB".into(), target: target.into(), mode: "Wi-Fi (mDNS)".into(), state: "discoverable".into(), needs_connect: true });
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
