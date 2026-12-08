use crate::{app, i18n::tr, mqtt::Command};
use anyhow::{Context, Result};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::mpsc;
use tray_icon::{
    Icon, TrayIconBuilder,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use windows_sys::Win32::{
    System::{Console::FreeConsole, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, MB_ICONERROR, MB_OK, MSG, MessageBoxW, PM_NOREMOVE,
        PeekMessageW, PostThreadMessageW, TranslateMessage, WM_APP,
    },
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE},
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const WAKE: u32 = WM_APP + 17;

#[path = "settings.rs"]
mod settings;

pub fn configure(path: &Path) -> Result<()> {
    let created = crate::config::Config::create(path)?;
    settings::show(path, created)?;
    Ok(())
}

pub fn set_autostart(enabled: bool, path: &Path) -> Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = user.create_subkey_with_flags(RUN_KEY, KEY_WRITE)?;
    if enabled {
        let executable = std::env::current_exe()?;
        let command = format!(
            "\"{}\" --config \"{}\" run",
            executable.display(),
            path.display()
        );
        key.set_value("RustSystemMQTTor", &command)?;
    } else {
        match key.delete_value("RustSystemMQTTor") {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn autostart_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|key| key.get_value::<String, _>("RustSystemMQTTor"))
        .is_ok()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

pub fn show_error(message: &str) {
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(message).as_ptr(),
            wide("RustSystemMQTTor").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn open(path: &Path) -> Result<()> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .context(tr(
            "Cannot open file or folder",
            "Datei oder Ordner konnte nicht geöffnet werden",
        ))?;
    Ok(())
}

fn icon() -> Result<Icon> {
    let pixels = include_bytes!(concat!(env!("OUT_DIR"), "/tray.rgba"));
    Ok(Icon::from_rgba(pixels.to_vec(), 32, 32)?)
}

pub fn tray(path: PathBuf, created: bool) -> Result<()> {
    let menu = Menu::new();
    let starting = tr("Starting ...", "Wird gestartet ...");
    let status_item = MenuItem::new(starting, false, None);
    let settings = MenuItem::new(tr("Settings ...", "Einstellungen ..."), true, None);
    let reload = MenuItem::new(
        tr("Reload configuration", "Konfiguration neu laden"),
        true,
        None,
    );
    let publish = MenuItem::new(tr("Publish now", "Jetzt senden"), true, None);
    let logs = MenuItem::new(tr("Open log folder", "Logordner öffnen"), true, None);
    let autostart = CheckMenuItem::new(
        tr("Start with Windows", "Mit Windows starten"),
        true,
        autostart_enabled(),
        None,
    );
    let quit = MenuItem::new(tr("Quit", "Beenden"), true, None);
    menu.append_items(&[
        &status_item,
        &PredefinedMenuItem::separator(),
        &settings,
        &reload,
        &publish,
        &logs,
        &autostart,
        &PredefinedMenuItem::separator(),
        &quit,
    ])?;
    let tray = TrayIconBuilder::new()
        .with_tooltip("RustSystemMQTTor")
        .with_icon(icon()?)
        .with_menu(Box::new(menu))
        .build()?;
    let thread_id = unsafe { GetCurrentThreadId() };
    let mut message: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    let (menu_sender, menu_receiver) = std::sync::mpsc::channel();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = menu_sender.send(event);
        unsafe {
            PostThreadMessageW(thread_id, WAKE, 0, 0);
        }
    }));
    let status = Arc::new(Mutex::new(String::from(starting)));
    let worker_status = status.clone();
    let (sender, receiver) = mpsc::channel(8);
    let worker_path = path.clone();
    let worker = std::thread::Builder::new()
        .name("mqtt-worker".into())
        .spawn(move || -> Result<()> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let result = runtime.block_on(app::supervise(worker_path, receiver, move |text| {
                if let Ok(mut status) = worker_status.lock() {
                    *status = text;
                }
                unsafe {
                    PostThreadMessageW(thread_id, WAKE, 0, 0);
                }
            }));
            if let Err(error) = &result {
                tracing::error!(%error, "Background thread failed");
            }
            runtime.shutdown_timeout(Duration::from_secs(2));
            result
        })?;
    if !cfg!(test) {
        unsafe {
            FreeConsole();
        }
    }
    if created {
        match settings::show(&path, true) {
            Ok(true) => {
                let _ = sender.try_send(Command::Reload);
            }
            Ok(false) => {}
            Err(error) => show_error(&format!("{error:#}")),
        }
    }
    let mut loop_error = None;
    'messages: loop {
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result == -1 {
            loop_error = Some(std::io::Error::last_os_error());
            break;
        }
        if result == 0 {
            break;
        }
        if message.message == WAKE {
            if let Ok(text) = status.lock() {
                status_item.set_text(&*text);
                let _ = tray.set_tooltip(Some(format!("RustSystemMQTTor: {text}")));
            }
            while let Ok(event) = menu_receiver.try_recv() {
                let action: Result<()> = if event.id == *quit.id() {
                    break 'messages;
                } else if event.id == *settings.id() {
                    settings::show(&path, false).and_then(|saved| {
                        if saved {
                            sender.try_send(Command::Reload).map_err(Into::into)
                        } else {
                            Ok(())
                        }
                    })
                } else if event.id == *reload.id() {
                    sender.try_send(Command::Reload).map_err(Into::into)
                } else if event.id == *publish.id() {
                    sender.try_send(Command::Publish).map_err(Into::into)
                } else if event.id == *logs.id() {
                    super::log_dir().and_then(|directory| open(&directory))
                } else if event.id == *autostart.id() {
                    let result = set_autostart(autostart.is_checked(), &path);
                    if result.is_err() {
                        autostart.set_checked(!autostart.is_checked());
                    }
                    result
                } else {
                    Ok(())
                };
                if let Err(error) = action {
                    show_error(&format!("{error:#}"));
                }
            }
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    let _ = sender.blocking_send(Command::Stop);
    worker.join().map_err(|_| {
        anyhow::anyhow!(tr(
            "Background thread stopped unexpectedly",
            "Hintergrundthread unerwartet beendet"
        ))
    })??;
    if let Some(error) = loop_error {
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Requires an interactive Windows desktop"]
    fn tray_starts_and_stops() {
        let directory = std::env::temp_dir().join(format!("rsmm-tray-test-{}", std::process::id()));
        let path = directory.join("config.toml");
        crate::config::Config::create(&path).unwrap();
        let thread_id = unsafe { GetCurrentThreadId() };
        let stop = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            assert_ne!(
                unsafe {
                    PostThreadMessageW(
                        thread_id,
                        windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT,
                        0,
                        0,
                    )
                },
                0
            );
        });
        let result = tray(path, false);
        stop.join().unwrap();
        result.unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    }
}
