use anyhow::{Context, Result, ensure};
use std::{path::Path, process::Command};

fn quote_argument(path: &Path) -> Result<String> {
    let path = path.to_str().context("systemd paths must be valid UTF-8")?;
    ensure!(
        !path.chars().any(char::is_control),
        "Control characters are not allowed in service paths"
    );
    Ok(format!(
        "\"{}\"",
        path.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
            .replace('$', "$$")
    ))
}

fn unit(executable: &Path, config: &Path) -> Result<String> {
    let command = format!(
        "ExecStart={} --config {} run --headless",
        quote_argument(executable)?,
        quote_argument(config)?
    );
    Ok(
        include_str!("../../deploy/linux/user/rustsystemmqttor.service").replace(
            "ExecStart=/usr/local/bin/rustsystemmqttor run --headless",
            &command,
        ),
    )
}

fn systemctl(arguments: &[&str]) -> Result<()> {
    let status = Command::new("systemctl")
        .arg("--user")
        .args(arguments)
        .status()
        .context("Cannot run systemctl --user; a systemd user session is required")?;
    ensure!(
        status.success(),
        "systemctl --user failed; inspect the user service with journalctl --user -u rustsystemmqttor"
    );
    Ok(())
}

pub fn set_autostart(enabled: bool, config: &Path) -> Result<()> {
    if enabled {
        let directory = dirs::config_dir()
            .context("Configuration directory not found")?
            .join("systemd/user");
        std::fs::create_dir_all(&directory)?;
        use std::io::Write;
        let mut temporary = tempfile::NamedTempFile::new_in(&directory)?;
        temporary.write_all(unit(&std::env::current_exe()?, config)?.as_bytes())?;
        temporary.as_file().sync_all()?;
        temporary
            .persist(directory.join("rustsystemmqttor.service"))
            .map_err(|error| error.error)?;
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", "rustsystemmqttor.service"])
    } else {
        systemctl(&["disable", "rustsystemmqttor.service"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_paths_are_quoted_without_expansion() {
        let _entry = set_autostart as fn(bool, &Path) -> Result<()>;
        assert_eq!(
            quote_argument(Path::new("/home/a b/100%/$pc")).unwrap(),
            "\"/home/a b/100%%/$$pc\""
        );
        assert!(quote_argument(Path::new("/tmp/pc\nExecStart=bad")).is_err());
        let unit = unit(
            Path::new("/opt/my app/rustsystemmqttor"),
            Path::new("/home/a b/pc.toml"),
        )
        .unwrap();
        assert!(unit.contains("ExecStart=\"/opt/my app/rustsystemmqttor\" --config \"/home/a b/pc.toml\" run --headless"));
        assert!(unit.contains("ExecReload=/bin/kill -HUP $MAINPID"));
        assert!(!unit.contains("ExecStart=/usr/local/bin/"));
    }
}
