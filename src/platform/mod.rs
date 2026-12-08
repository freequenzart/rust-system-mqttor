use crate::i18n::tr;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{set_autostart, show_error, tray};

#[cfg(all(feature = "desktop", any(target_os = "linux", test)))]
mod desktop;

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::set_autostart;

pub fn desktop_available() -> bool {
    cfg!(windows)
        || (cfg!(all(target_os = "linux", feature = "desktop"))
            && ["DISPLAY", "WAYLAND_DISPLAY"]
                .iter()
                .any(|key| std::env::var_os(key).is_some_and(|value| !value.is_empty())))
}

pub fn settings(path: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        windows::configure(path)
    }
    #[cfg(all(target_os = "linux", feature = "desktop"))]
    {
        desktop::run(path.to_path_buf(), false, false)
    }
    #[cfg(not(any(windows, all(target_os = "linux", feature = "desktop"))))]
    {
        let _ = path;
        anyhow::bail!(
            "{}",
            tr(
                "Desktop support is not included in this build. Run setup in a terminal.",
                "Dieser Build enthält keine Desktopoberfläche. setup im Terminal ausführen."
            )
        )
    }
}

pub fn lock_path(path: &Path) -> Result<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        use std::hash::{Hash, Hasher};
        let directory = std::env::var_os("RUNTIME_DIRECTORY")
            .map(PathBuf::from)
            .or_else(dirs::runtime_dir)
            .or_else(dirs::cache_dir)
            .context("No runtime or cache directory available")?
            .join("RustSystemMQTTor");
        std::fs::create_dir_all(&directory)?;
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        path.hash(&mut hash);
        Ok(directory.join(format!("{:016x}.lock", hash.finish())))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(path.with_extension("lock"))
    }
}

pub fn log_dir() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .context(tr(
            "Data directory not found",
            "Datenverzeichnis nicht gefunden",
        ))?
        .join("RustSystemMQTTor")
        .join("logs"))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn set_autostart(_enabled: bool, _path: &std::path::Path) -> Result<()> {
    anyhow::bail!(
        "{}",
        tr(
            "Autostart is currently implemented only on Windows",
            "Autostart ist bisher nur für Windows implementiert"
        )
    )
}

#[cfg(not(windows))]
pub fn show_error(message: &str) {
    eprintln!("{message}");
}

#[cfg(not(windows))]
pub fn tray(path: PathBuf, _created: bool) -> Result<()> {
    #[cfg(all(target_os = "linux", feature = "desktop"))]
    {
        desktop::run(path, true, _created)
    }
    #[cfg(not(all(target_os = "linux", feature = "desktop")))]
    crate::app::headless(path)
}
