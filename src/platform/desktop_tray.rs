use crate::{i18n::tr, mqtt::Command};
use eframe::egui;
use ksni::TrayMethods;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::mpsc;

pub struct Tray {
    context: egui::Context,
    sender: mpsc::Sender<Command>,
    status: Arc<Mutex<String>>,
    quit: Arc<AtomicBool>,
    available: Arc<AtomicBool>,
}

impl Tray {
    fn show(&self) {
        self.context
            .send_viewport_cmd(egui::ViewportCommand::Visible(true));
        self.context.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.context.request_repaint();
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "RustSystemMQTTor".into()
    }
    fn title(&self) -> String {
        "RustSystemMQTTor".into()
    }
    fn activate(&mut self, _horizontal: i32, _vertical: i32) {
        self.show();
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let rgba = include_bytes!(concat!(env!("OUT_DIR"), "/tray.rgba"));
        let argb = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[3], pixel[0], pixel[1], pixel[2]])
            .collect();
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data: argb,
        }]
    }
    fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
        self.available.store(false, Ordering::Relaxed);
        self.show();
        false
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: self
                    .status
                    .lock()
                    .map(|value| value.clone())
                    .unwrap_or_default(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr("Settings ...", "Einstellungen ...").into(),
                activate: Box::new(|tray: &mut Self| tray.show()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr("Publish now", "Jetzt senden").into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.sender.try_send(Command::Publish);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr("Reload configuration", "Konfiguration neu laden").into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.sender.try_send(Command::Reload);
                }),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: tr("Quit", "Beenden").into(),
                activate: Box::new(|tray: &mut Self| {
                    tray.quit.store(true, Ordering::Relaxed);
                    tray.context.send_viewport_cmd(egui::ViewportCommand::Close);
                    tray.context.request_repaint();
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub async fn spawn(
    context: egui::Context,
    sender: mpsc::Sender<Command>,
    status: Arc<Mutex<String>>,
    quit: Arc<AtomicBool>,
    available: Arc<AtomicBool>,
) -> Option<ksni::Handle<Tray>> {
    let tray = Tray {
        context,
        sender,
        status,
        quit,
        available: available.clone(),
    };
    match tray.spawn().await {
        Ok(handle) => {
            available.store(true, Ordering::Relaxed);
            Some(handle)
        }
        Err(error) => {
            tracing::warn!(%error, "System tray unavailable; keeping settings window accessible");
            None
        }
    }
}
