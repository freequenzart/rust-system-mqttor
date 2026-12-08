use super::wide;
use crate::{config::Config, i18n::tr};
use anyhow::{Context, Result, ensure};
use std::{
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{
            BST_CHECKED, BST_UNCHECKED, CheckDlgButton,
            Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW},
            IsDlgButtonChecked,
        },
        WindowsAndMessaging::*,
    },
};

struct DialogState<'a> {
    path: &'a Path,
    config: Config,
    saved: bool,
}

pub fn show(path: &Path, first_run: bool) -> Result<bool> {
    let mut config = Config::load(path)?;
    if first_run {
        config.enabled = true;
    }
    let mut state = DialogState {
        path,
        config,
        saved: false,
    };
    let result = unsafe {
        DialogBoxParamW(
            GetModuleHandleW(null()),
            101_usize as *const u16,
            null_mut(),
            Some(dialog_proc),
            &mut state as *mut DialogState<'_> as isize,
        )
    };
    ensure!(
        result != -1,
        "{}: {}",
        tr(
            "Cannot open settings",
            "Einstellungen können nicht geöffnet werden"
        ),
        std::io::Error::last_os_error()
    );
    unsafe {
        PostThreadMessageW(
            windows_sys::Win32::System::Threading::GetCurrentThreadId(),
            super::WAKE,
            0,
            0,
        );
    }
    Ok(state.saved)
}

fn set_text(window: HWND, id: i32, text: &str) {
    unsafe {
        SetDlgItemTextW(window, id, wide(text).as_ptr());
    }
}

fn text(window: HWND, id: i32) -> String {
    let control = unsafe { GetDlgItem(window, id) };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let copied = unsafe { GetDlgItemTextW(window, id, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..copied as usize])
}

fn checked(window: HWND, id: i32) -> bool {
    unsafe { IsDlgButtonChecked(window, id) == BST_CHECKED }
}

fn initialize(window: HWND, config: &Config) {
    unsafe {
        SetWindowTextW(
            window,
            wide(&format!(
                "RustSystemMQTTor - {}",
                tr("Settings", "Einstellungen")
            ))
            .as_ptr(),
        );
        let icon = LoadIconW(GetModuleHandleW(null()), std::ptr::without_provenance(1));
        SendMessageW(window, WM_SETICON, ICON_BIG as usize, icon as isize);
        SendMessageW(window, WM_SETICON, ICON_SMALL as usize, icon as isize);
    }
    for (id, english, german) in [
        (1000, "Enable publishing", "Übertragung aktivieren"),
        (2000, "Device name", "Gerätename"),
        (2001, "Device ID", "Geräte-ID"),
        (2002, "Interval (s)", "Intervall (s)"),
        (2003, "Broker", "Broker"),
        (2004, "Port", "Port"),
        (2005, "Username", "Benutzername"),
        (2006, "Password", "Passwort"),
        (2007, "Password env.", "Passwortvariable"),
        (1009, "TLS", "TLS"),
        (2008, "CA file", "CA-Datei"),
        (2009, "Topic prefix", "Topic-Präfix"),
        (1012, "MQTT discovery", "MQTT-Erkennung"),
        (2010, "Discovery prefix", "Erkennungspräfix"),
        (2011, "Status topic", "Status-Topic"),
        (2012, "Sensor filter", "Sensorfilter"),
        (1, "Save", "Speichern"),
        (2, "Cancel", "Abbrechen"),
    ] {
        set_text(window, id, tr(english, german));
    }
    for (id, value) in [
        (1001, config.device_name.clone()),
        (1002, config.device_id.clone()),
        (1003, config.interval_seconds.to_string()),
        (1004, config.mqtt.host.clone()),
        (1005, config.mqtt.port.to_string()),
        (1006, config.mqtt.username.clone()),
        (1007, config.mqtt.password.clone()),
        (1008, config.mqtt.password_env.clone()),
        (
            1010,
            config
                .mqtt
                .ca_file
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
        (1011, config.mqtt.topic_prefix.clone()),
        (1013, config.home_assistant.discovery_prefix.clone()),
        (1014, config.home_assistant.status_topic.clone()),
        (1016, config.temperature.label_contains.clone()),
    ] {
        set_text(window, id, &value);
    }
    for (id, value) in [
        (1000, config.enabled),
        (1009, config.mqtt.tls),
        (1012, config.home_assistant.discovery),
        (1015, config.temperature.libre_hardware_monitor),
    ] {
        unsafe {
            CheckDlgButton(window, id, if value { BST_CHECKED } else { BST_UNCHECKED });
        }
    }
    for id in [1007, 1008] {
        unsafe {
            SendDlgItemMessageW(window, id, 0x00C5, 32767, 0);
        }
    }
}

fn collect(window: HWND, original: &Config) -> Result<Config> {
    let mut config = original.clone();
    config.enabled = checked(window, 1000);
    config.device_name = text(window, 1001).trim().into();
    config.device_id = text(window, 1002).trim().into();
    config.interval_seconds = text(window, 1003).trim().parse().context(tr(
        "Interval must be a whole number",
        "Intervall muss eine ganze Zahl sein",
    ))?;
    config.mqtt.host = text(window, 1004).trim().into();
    config.mqtt.port = text(window, 1005).trim().parse().context(tr(
        "Port must be between 1 and 65535",
        "Port muss zwischen 1 und 65535 liegen",
    ))?;
    config.mqtt.username = text(window, 1006);
    config.mqtt.password = text(window, 1007);
    config.mqtt.password_env = text(window, 1008).trim().into();
    config.mqtt.tls = checked(window, 1009);
    let ca = text(window, 1010);
    config.mqtt.ca_file = if ca.trim().is_empty() {
        None
    } else {
        Some(PathBuf::from(ca.trim()))
    };
    config.mqtt.topic_prefix = text(window, 1011).trim().into();
    config.home_assistant.discovery = checked(window, 1012);
    config.home_assistant.discovery_prefix = text(window, 1013).trim().into();
    config.home_assistant.status_topic = text(window, 1014).trim().into();
    config.temperature.libre_hardware_monitor = checked(window, 1015);
    config.temperature.label_contains = text(window, 1016);
    config.validate()?;
    if config.enabled {
        config.password()?;
        if let Some(path) = &config.mqtt.ca_file {
            std::fs::File::open(path)
                .context(tr("Cannot read CA file", "CA-Datei nicht lesbar"))?;
        }
    }
    Ok(config)
}

fn browse_ca(window: HWND) {
    let mut buffer = vec![0_u16; 32768];
    let filter = wide(tr(
        "PEM certificates (*.pem;*.crt)\0*.pem;*.crt\0All files\0*.*\0",
        "PEM-Zertifikate (*.pem;*.crt)\0*.pem;*.crt\0Alle Dateien\0*.*\0",
    ));
    let mut picker: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    picker.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    picker.hwndOwner = window;
    picker.lpstrFilter = filter.as_ptr();
    picker.lpstrFile = buffer.as_mut_ptr();
    picker.nMaxFile = buffer.len() as u32;
    picker.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    if unsafe { GetOpenFileNameW(&mut picker) } != 0 {
        let length = buffer
            .iter()
            .position(|&value| value == 0)
            .unwrap_or(buffer.len());
        set_text(window, 1010, &String::from_utf16_lossy(&buffer[..length]));
    }
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    parameter: WPARAM,
    data: LPARAM,
) -> isize {
    if message == WM_INITDIALOG {
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, data);
            let state = &*(data as *const DialogState<'_>);
            initialize(window, &state.config);
        }
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && parameter as u16 == 2) {
        unsafe {
            EndDialog(window, 0);
        }
        return 1;
    }
    if message == WM_COMMAND && parameter as u16 == 1020 {
        browse_ca(window);
        return 1;
    }
    if message == WM_COMMAND && parameter as u16 == 1 {
        let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut DialogState<'_>;
        if let Some(state) = unsafe { pointer.as_mut() } {
            let result = collect(window, &state.config).and_then(|config| config.save(state.path));
            match result {
                Ok(()) => {
                    state.saved = true;
                    unsafe {
                        EndDialog(window, 1);
                    }
                }
                Err(error) => unsafe {
                    MessageBoxW(
                        window,
                        wide(&format!("{error:#}")).as_ptr(),
                        wide(tr("Check settings", "Einstellungen prüfen")).as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                },
            }
        }
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestState<'a> {
        dialog: DialogState<'a>,
        result: Option<Result<()>>,
        save: bool,
    }

    fn exercise(window: HWND, original: &Config) -> Result<()> {
        ensure!(
            text(window, 1007) == original.mqtt.password,
            "Password changed when opening dialog"
        );
        ensure!(
            unsafe { GetWindowLongPtrW(GetDlgItem(window, 1007), GWL_STYLE) }
                & ES_PASSWORD as isize
                != 0,
            "Password must be masked"
        );
        let unchanged = collect(window, original)?;
        ensure!(
            toml::to_string(&unchanged)? == toml::to_string(original)?,
            "Opening the dialog changed settings"
        );
        set_text(window, 1001, "Büro: äöü ÄÖÜ ß");
        set_text(window, 1003, "0");
        ensure!(
            collect(window, original).is_err(),
            "Invalid interval accepted"
        );
        set_text(window, 1003, "60");
        let changed = collect(window, original)?;
        ensure!(changed.device_name == "Büro: äöü ÄÖÜ ß", "Unicode lost");
        ensure!(changed.interval_seconds == 60, "Interval not read");
        Ok(())
    }

    unsafe extern "system" fn test_proc(
        window: HWND,
        message: u32,
        parameter: WPARAM,
        data: LPARAM,
    ) -> isize {
        if message == WM_INITDIALOG {
            let state = unsafe { &mut *(data as *mut TestState<'_>) };
            unsafe {
                dialog_proc(
                    window,
                    message,
                    parameter,
                    &mut state.dialog as *mut DialogState<'_> as isize,
                );
            }
            state.result = Some(exercise(window, &state.dialog.config));
            let command =
                if state.save && state.result.as_ref().is_some_and(|result| result.is_ok()) {
                    1
                } else {
                    2
                };
            unsafe {
                dialog_proc(window, WM_COMMAND, command, 0);
            }
            return 1;
        }
        unsafe { dialog_proc(window, message, parameter, data) }
    }

    #[test]
    #[ignore = "Requires an interactive Windows desktop"]
    fn native_settings_save_and_cancel() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        let mut original = Config {
            enabled: true,
            ..Config::default()
        };
        original.mqtt.password = "a fake password longer than thirty-two characters".into();
        original.temperature.libre_hardware_monitor = true;
        original.temperature.label_contains = "CPU Package".into();
        original.save(&path).unwrap();
        for save in [false, true] {
            let mut state = TestState {
                dialog: DialogState {
                    path: &path,
                    config: original.clone(),
                    saved: false,
                },
                result: None,
                save,
            };
            let result = unsafe {
                DialogBoxParamW(
                    GetModuleHandleW(null()),
                    101_usize as *const u16,
                    null_mut(),
                    Some(test_proc),
                    &mut state as *mut TestState<'_> as isize,
                )
            };
            assert_ne!(result, -1, "{}", std::io::Error::last_os_error());
            state.result.unwrap().unwrap();
            assert_eq!(state.dialog.saved, save);
            let loaded = Config::load(&path).unwrap();
            assert_eq!(
                loaded.device_name,
                if save {
                    "Büro: äöü ÄÖÜ ß"
                } else {
                    &original.device_name
                }
            );
            assert_eq!(loaded.interval_seconds, if save { 60 } else { 30 });
            assert_eq!(loaded.mqtt.password, original.mqtt.password);
            assert!(loaded.temperature.libre_hardware_monitor);
        }
    }
}
