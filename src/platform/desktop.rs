use crate::{app, config::Config, i18n::tr, mqtt::Command};
use anyhow::{Context, Result};
use eframe::egui;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::mpsc;

#[cfg(target_os = "linux")]
#[path = "desktop_tray.rs"]
mod tray;

struct Desktop {
    path: PathBuf,
    config: Config,
    original: Config,
    ca: String,
    error: String,
    status: Arc<Mutex<String>>,
    quit: Arc<AtomicBool>,
    tray_available: Arc<AtomicBool>,
    sender: Option<mpsc::Sender<Command>>,
    worker: Option<std::thread::JoinHandle<Result<()>>>,
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, password: bool) {
    ui.label(label);
    ui.add(
        egui::TextEdit::singleline(value)
            .password(password)
            .desired_width(ui.available_width().min(360.0)),
    );
    ui.end_row();
}

impl Desktop {
    fn new(path: PathBuf, mut config: Config, created: bool) -> Self {
        let original = config.clone();
        if created {
            config.enabled = true;
        }
        Self {
            path,
            ca: config
                .mqtt
                .ca_file
                .as_ref()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default(),
            original,
            config,
            error: String::new(),
            status: Arc::new(Mutex::new(String::new())),
            quit: Arc::new(AtomicBool::new(false)),
            tray_available: Arc::new(AtomicBool::new(false)),
            sender: None,
            worker: None,
        }
    }

    fn save(&mut self) -> Result<()> {
        self.config.mqtt.ca_file = if self.ca.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(self.ca.trim()))
        };
        self.config.validate()?;
        if self.config.enabled {
            self.config.password()?;
            if let Some(ca) = &self.config.mqtt.ca_file {
                std::fs::File::open(ca).context(tr(
                    "Cannot read CA certificate",
                    "CA-Zertifikat nicht lesbar",
                ))?;
            }
        }
        self.config.save(&self.path)?;
        self.original = self.config.clone();
        if let Some(sender) = &self.sender {
            sender.try_send(Command::Reload)?;
        }
        Ok(())
    }

    fn start(&mut self, context: egui::Context) -> Result<()> {
        let (sender, receiver) = mpsc::channel(8);
        self.sender = Some(sender.clone());
        let path = self.path.clone();
        let status = self.status.clone();
        let quit = self.quit.clone();
        let available = self.tray_available.clone();
        self.worker = Some(
            std::thread::Builder::new()
                .name("mqtt-worker".into())
                .spawn(move || {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;
                    let result = runtime.block_on(async {
                        #[cfg(target_os = "linux")]
                        let tray =
                            tray::spawn(context.clone(), sender, status.clone(), quit, available)
                                .await;
                        #[cfg(not(target_os = "linux"))]
                        let _ = (sender, quit, available);
                        app::supervise(path, receiver, move |message| {
                            if let Ok(mut status) = status.lock() {
                                *status = message;
                            }
                            context.request_repaint();
                            #[cfg(target_os = "linux")]
                            if let Some(tray) = &tray {
                                let tray = tray.clone();
                                tokio::spawn(async move {
                                    let _ = tray.update(|_| {}).await;
                                });
                            }
                        })
                        .await
                    });
                    runtime.shutdown_timeout(Duration::from_secs(2));
                    result
                })?,
        );
        Ok(())
    }
}

impl Desktop {
    fn render(&mut self, context: &egui::Context) {
        if context.input(|input| input.viewport().close_requested())
            && self.tray_available.load(Ordering::Relaxed)
            && !self.quit.load(Ordering::Relaxed)
        {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            context.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        egui::TopBottomPanel::bottom("commands").show(context, |ui| {
            if !self.error.is_empty() {
                ui.colored_label(egui::Color32::DARK_RED, &self.error);
            }
            if let Ok(status) = self.status.lock()
                && !status.is_empty()
            {
                ui.label(&*status);
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Save", "Speichern")).clicked() {
                    match self.save() {
                        Ok(()) => {
                            self.error.clear();
                            if self.sender.is_none() {
                                context.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        Err(error) => self.error = format!("{error:#}"),
                    }
                }
                if ui.button(tr("Cancel", "Abbrechen")).clicked() {
                    self.config = self.original.clone();
                    self.ca = self
                        .config
                        .mqtt
                        .ca_file
                        .as_ref()
                        .map(|value| value.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.error.clear();
                    if self.sender.is_none() {
                        context.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else if self.tray_available.load(Ordering::Relaxed) {
                        context.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    }
                }
                if let Some(sender) = &self.sender {
                    if ui.button(tr("Publish now", "Jetzt senden")).clicked()
                        && let Err(error) = sender.try_send(Command::Publish)
                    {
                        self.error = error.to_string();
                    }
                    if self.tray_available.load(Ordering::Relaxed)
                        && ui.button(tr("Hide", "Ausblenden")).clicked()
                    {
                        context.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    }
                    if ui.button(tr("Quit", "Beenden")).clicked() {
                        self.quit.store(true, Ordering::Relaxed);
                        context.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
        });
        egui::CentralPanel::default().show(context, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.checkbox(
                    &mut self.config.enabled,
                    tr("Enable publishing", "Übertragung aktivieren"),
                );
                egui::Grid::new("device")
                    .num_columns(2)
                    .spacing([16.0, 10.0])
                    .show(ui, |ui| {
                        field(
                            ui,
                            tr("Device name", "Gerätename"),
                            &mut self.config.device_name,
                            false,
                        );
                        field(
                            ui,
                            tr("Device ID", "Geräte-ID"),
                            &mut self.config.device_id,
                            false,
                        );
                        ui.label(tr("Interval (s)", "Intervall (s)"));
                        ui.add(
                            egui::DragValue::new(&mut self.config.interval_seconds)
                                .range(2..=86400),
                        );
                        ui.end_row();
                    });
                ui.separator();
                ui.heading("MQTT");
                egui::Grid::new("mqtt")
                    .num_columns(2)
                    .spacing([16.0, 10.0])
                    .show(ui, |ui| {
                        field(
                            ui,
                            tr("Broker", "Broker"),
                            &mut self.config.mqtt.host,
                            false,
                        );
                        ui.label("Port");
                        ui.add(egui::DragValue::new(&mut self.config.mqtt.port).range(1..=65535));
                        ui.end_row();
                        field(
                            ui,
                            tr("Username", "Benutzername"),
                            &mut self.config.mqtt.username,
                            false,
                        );
                        field(
                            ui,
                            tr("Password", "Passwort"),
                            &mut self.config.mqtt.password,
                            true,
                        );
                        field(
                            ui,
                            tr("Password env.", "Passwortvariable"),
                            &mut self.config.mqtt.password_env,
                            false,
                        );
                        ui.label("TLS");
                        ui.checkbox(&mut self.config.mqtt.tls, "");
                        ui.end_row();
                        field(ui, tr("CA file", "CA-Datei"), &mut self.ca, false);
                        field(
                            ui,
                            tr("Topic prefix", "Topic-Präfix"),
                            &mut self.config.mqtt.topic_prefix,
                            false,
                        );
                    });
                ui.separator();
                ui.heading("Home Assistant");
                ui.checkbox(
                    &mut self.config.home_assistant.discovery,
                    tr("MQTT discovery", "MQTT-Erkennung"),
                );
                egui::Grid::new("home_assistant")
                    .num_columns(2)
                    .spacing([16.0, 10.0])
                    .show(ui, |ui| {
                        field(
                            ui,
                            tr("Discovery prefix", "Erkennungspräfix"),
                            &mut self.config.home_assistant.discovery_prefix,
                            false,
                        );
                        field(
                            ui,
                            tr("Status topic", "Status-Topic"),
                            &mut self.config.home_assistant.status_topic,
                            false,
                        );
                        field(
                            ui,
                            tr("Temperature sensor filter", "Temperatursensorfilter"),
                            &mut self.config.temperature.label_contains,
                            false,
                        );
                    });
            });
        });
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(context);
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        if let Some(sender) = self.sender.take() {
            let _ = sender.blocking_send(Command::Stop);
        }
        if let Some(worker) = self.worker.take()
            && !matches!(worker.join(), Ok(Ok(())))
        {
            tracing::error!("Desktop MQTT worker failed");
        }
    }
}

pub fn run(path: PathBuf, monitor: bool, first_run: bool) -> Result<()> {
    let existed = path.exists();
    let config = if existed {
        Config::load(&path)?
    } else {
        Config::default()
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 760.0])
            .with_min_inner_size([480.0, 400.0])
            .with_app_id("RustSystemMQTTor")
            .with_icon(egui::IconData {
                rgba: include_bytes!(concat!(env!("OUT_DIR"), "/tray.rgba")).to_vec(),
                width: 32,
                height: 32,
            }),
        ..Default::default()
    };
    eframe::run_native(
        &format!("RustSystemMQTTor - {}", tr("Settings", "Einstellungen")),
        options,
        Box::new(move |creation| {
            creation.egui_ctx.set_visuals(egui::Visuals::light());
            let mut desktop = Desktop::new(path, config, first_run || !existed);
            if monitor {
                desktop.start(creation.egui_ctx.clone())?;
            }
            Ok(Box::new(desktop))
        }),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_saves_valid_settings_only() {
        let _entry = run as fn(PathBuf, bool, bool) -> Result<()>;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        let mut desktop = Desktop::new(path.clone(), Config::default(), false);
        desktop.config.device_name = "Büro-PC".into();
        desktop.save().unwrap();
        desktop.config.interval_seconds = 0;
        assert!(desktop.save().is_err());
        assert_eq!(Config::load(&path).unwrap().device_name, "Büro-PC");
        assert_eq!(Config::load(&path).unwrap().interval_seconds, 30);
    }

    #[test]
    fn desktop_renders_at_normal_and_compact_window_sizes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        let mut desktop = Desktop::new(path.clone(), Config::default(), true);
        assert!(desktop.config.enabled);
        assert!(!desktop.original.enabled);
        for size in [[640.0, 760.0], [480.0, 400.0]] {
            let context = egui::Context::default();
            let output = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(size[0], size[1]),
                    )),
                    ..Default::default()
                },
                |context| desktop.render(context),
            );
            assert!(
                !context
                    .tessellate(output.shapes, output.pixels_per_point)
                    .is_empty()
            );
        }
        assert!(!path.exists());
    }
}
