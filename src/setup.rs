use crate::{config::Config, i18n::tr};
use anyhow::{Context, Result, ensure};
use dialoguer::{Confirm, Input, Password};
use std::{
    io::IsTerminal,
    path::{Path, PathBuf},
};

fn input(label: &str, value: &str) -> Result<String> {
    Ok(Input::<String>::new()
        .with_prompt(label)
        .with_initial_text(value)
        .allow_empty(true)
        .interact_text()?)
}

fn confirm(label: &str, value: bool) -> Result<bool> {
    Ok(Confirm::new()
        .with_prompt(label)
        .default(value)
        .interact()?)
}

fn apply_password(config: &mut Config, replacement: String, clear: bool) {
    if clear || !replacement.is_empty() {
        config.mqtt.password = replacement;
    }
}

pub fn run(path: &Path) -> Result<()> {
    ensure!(
        std::io::stdin().is_terminal() && std::io::stdout().is_terminal(),
        "{}",
        tr(
            "Setup requires an interactive terminal. Use --config with a TOML file for automation.",
            "Die Einrichtung benötigt ein interaktives Terminal. Für Automatisierung --config mit einer TOML-Datei verwenden."
        )
    );
    let mut config = if path.exists() {
        Config::load(path)?
    } else {
        Config::default()
    };
    println!(
        "RustSystemMQTTor - {}\n{}",
        tr("Setup", "Einrichtung"),
        path.display()
    );
    config.device_name = input(tr("Device name", "Gerätename"), &config.device_name)?;
    config.device_id = input(tr("Device ID", "Geräte-ID"), &config.device_id)?;
    config.interval_seconds = Input::new()
        .with_prompt(tr(
            "Interval in seconds (2-86400)",
            "Intervall in Sekunden (2–86400)",
        ))
        .default(config.interval_seconds)
        .validate_with(|value: &u64| -> std::result::Result<(), &str> {
            if (2..=86400).contains(value) {
                Ok(())
            } else {
                Err(tr(
                    "Enter a value between 2 and 86400",
                    "Wert zwischen 2 und 86400 eingeben",
                ))
            }
        })
        .interact_text()?;
    config.mqtt.host = input(
        tr("MQTT broker hostname/IP", "MQTT-Broker Hostname/IP"),
        &config.mqtt.host,
    )?;
    config.mqtt.port = Input::new()
        .with_prompt(tr("MQTT port", "MQTT-Port"))
        .default(config.mqtt.port)
        .validate_with(|value: &u16| -> std::result::Result<(), &str> {
            if *value > 0 {
                Ok(())
            } else {
                Err(tr("Port must not be 0", "Port darf nicht 0 sein"))
            }
        })
        .interact_text()?;
    config.mqtt.username = input(
        tr("MQTT username (optional)", "MQTT-Benutzername (optional)"),
        &config.mqtt.username,
    )?;
    config.mqtt.password_env = input(
        tr(
            "Password environment variable (optional, takes precedence)",
            "Passwort-Umgebungsvariable (optional, hat Vorrang)",
        ),
        &config.mqtt.password_env,
    )?;
    if config.mqtt.password_env.is_empty() {
        let clear = !config.mqtt.password.is_empty()
            && confirm(
                tr(
                    "Remove stored password?",
                    "Gespeichertes Passwort entfernen?",
                ),
                false,
            )?;
        if clear {
            apply_password(&mut config, String::new(), true);
        } else {
            let password = Password::new()
                .with_prompt(tr(
                    "MQTT password (empty keeps existing password)",
                    "MQTT-Passwort (leer behält vorhandenes Passwort)",
                ))
                .allow_empty_password(true)
                .interact()?;
            apply_password(&mut config, password, false);
        }
    }
    config.mqtt.tls = confirm(tr("Enable TLS?", "TLS aktivieren?"), config.mqtt.tls)?;
    if config.mqtt.tls {
        let current = config
            .mqtt
            .ca_file
            .as_ref()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ca = input(
            tr(
                "CA certificate path (empty uses OS certificate store)",
                "CA-Zertifikatspfad (leer nutzt System-Zertifikatsspeicher)",
            ),
            &current,
        )?;
        config.mqtt.ca_file = if ca.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(ca.trim()).canonicalize().context(tr(
                "Cannot resolve CA certificate path",
                "CA-Zertifikatspfad nicht auflösbar",
            ))?)
        };
    } else {
        config.mqtt.ca_file = None;
    }
    config.mqtt.topic_prefix = input(
        tr("MQTT topic prefix", "MQTT-Topic-Präfix"),
        &config.mqtt.topic_prefix,
    )?;
    config.home_assistant.discovery = confirm(
        tr(
            "Enable Home Assistant discovery?",
            "Home-Assistant-Erkennung aktivieren?",
        ),
        config.home_assistant.discovery,
    )?;
    if confirm(
        tr(
            "Edit advanced discovery and sensor settings?",
            "Erweiterte Erkennungs- und Sensoreinstellungen bearbeiten?",
        ),
        false,
    )? {
        config.home_assistant.discovery_prefix = input(
            tr("Discovery prefix", "Erkennungspräfix"),
            &config.home_assistant.discovery_prefix,
        )?;
        config.home_assistant.status_topic = input(
            tr("Home Assistant status topic", "Home-Assistant-Status-Topic"),
            &config.home_assistant.status_topic,
        )?;
        config.temperature.label_contains = input(
            tr(
                "Temperature sensor filter (optional)",
                "Temperatursensorfilter (optional)",
            ),
            &config.temperature.label_contains,
        )?;
        #[cfg(windows)]
        {
            config.temperature.libre_hardware_monitor = confirm(
                "LibreHardwareMonitor (WMI)?",
                config.temperature.libre_hardware_monitor,
            )?;
        }
    }
    config.enabled = confirm(tr("Enable publishing?", "Übertragung aktivieren?"), true)?;
    config.validate()?;
    if config.enabled {
        config.password()?;
        if let Some(ca) = &config.mqtt.ca_file {
            std::fs::File::open(ca).context(tr(
                "Cannot read CA certificate",
                "CA-Zertifikat nicht lesbar",
            ))?;
        }
    }
    if confirm(tr("Save configuration?", "Konfiguration speichern?"), true)? {
        config.save(path)?;
        println!(
            "{}",
            tr(
                "Configuration saved. Start the application or restart its service to apply it.",
                "Konfiguration gespeichert. Anwendung starten oder deren Dienst neu starten, um sie anzuwenden."
            )
        );
    } else {
        println!(
            "{}",
            tr(
                "Cancelled. No changes saved.",
                "Abgebrochen. Keine Änderungen gespeichert."
            )
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_is_preserved_replaced_or_explicitly_cleared() {
        let mut config = Config::default();
        config.mqtt.password = "original fake password".into();
        apply_password(&mut config, String::new(), false);
        assert_eq!(config.mqtt.password, "original fake password");
        apply_password(&mut config, "new fake password".into(), false);
        assert_eq!(config.mqtt.password, "new fake password");
        apply_password(&mut config, String::new(), true);
        assert!(config.mqtt.password.is_empty());
    }
}
