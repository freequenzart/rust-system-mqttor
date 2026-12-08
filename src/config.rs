use crate::i18n::tr;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub enabled: bool,
    pub device_id: String,
    pub device_name: String,
    pub interval_seconds: u64,
    pub mqtt: Mqtt,
    pub home_assistant: HomeAssistant,
    pub temperature: Temperature,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mqtt {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub password_env: String,
    pub tls: bool,
    pub ca_file: Option<PathBuf>,
    pub topic_prefix: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct HomeAssistant {
    pub discovery: bool,
    pub discovery_prefix: String,
    pub status_topic: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Temperature {
    pub label_contains: String,
    pub libre_hardware_monitor: bool,
}

impl Default for Config {
    fn default() -> Self {
        let host = sysinfo::System::host_name().unwrap_or_else(|| "computer".into());
        let id: String = host
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        Self {
            enabled: false,
            device_id: format!("rsmm_{id}"),
            device_name: host,
            interval_seconds: 30,
            mqtt: Mqtt::default(),
            home_assistant: HomeAssistant::default(),
            temperature: Temperature::default(),
        }
    }
}

impl Default for Mqtt {
    fn default() -> Self {
        Self {
            host: "localhost".into(),
            port: 1883,
            username: String::new(),
            password: String::new(),
            password_env: String::new(),
            tls: false,
            ca_file: None,
            topic_prefix: "rustsystemmqttor".into(),
        }
    }
}

impl Default for HomeAssistant {
    fn default() -> Self {
        Self {
            discovery: true,
            discovery_prefix: "homeassistant".into(),
            status_topic: "homeassistant/status".into(),
        }
    }
}

pub fn default_path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context(tr(
            "Configuration directory not found",
            "Konfigurationsverzeichnis nicht gefunden",
        ))?
        .join("RustSystemMQTTor")
        .join("config.toml"))
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| {
            format!(
                "{}: {}",
                tr("Cannot read configuration", "Konfiguration nicht lesbar"),
                path.display()
            )
        })?;
        let config: Self = toml::from_str(&text).map_err(|error: toml::de::Error| {
            let offset = error.span().map(|span| span.start).unwrap_or(0);
            let line = text[..offset.min(text.len())]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count()
                + 1;
            anyhow::anyhow!(
                "{} {line}: {}",
                tr("Invalid TOML at line", "Ungültiges TOML in Zeile"),
                tr(
                    "Check setting names and types",
                    "Namen und Datentypen prüfen"
                )
            )
        })?;
        config.validate()?;
        Ok(config)
    }

    pub fn create(path: &Path) -> Result<bool> {
        if path.exists() {
            return Ok(false);
        }
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(&Self::default())?;
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(path)?;
        file.write_all(text.as_bytes())?;
        Ok(true)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.device_id.is_empty()
                && self.device_id.len() <= 100
                && self
                    .device_id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'),
            "{}",
            tr(
                "device_id: 1-100 ASCII letters, digits, _ or -",
                "device_id: 1–100 ASCII-Buchstaben, Ziffern, _ oder -"
            )
        );
        ensure!(
            !self.device_name.trim().is_empty(),
            "{}",
            tr(
                "Device name must not be empty",
                "Gerätename darf nicht leer sein"
            )
        );
        ensure!(
            (2..=86400).contains(&self.interval_seconds),
            "{}",
            tr(
                "Interval must be between 2 and 86400 seconds",
                "Intervall muss zwischen 2 und 86400 Sekunden liegen"
            )
        );
        ensure!(
            !self.mqtt.host.trim().is_empty()
                && !self.mqtt.host.contains("://")
                && !self.mqtt.host.contains('/'),
            "{}",
            tr(
                "Broker must be a hostname or IP without protocol or path",
                "Broker muss ein Hostname oder eine IP ohne Protokoll und Pfad sein"
            )
        );
        ensure!(
            self.mqtt.port > 0,
            "{}",
            tr("Port must not be 0", "Port darf nicht 0 sein")
        );
        for topic in [
            &self.mqtt.topic_prefix,
            &self.home_assistant.discovery_prefix,
            &self.home_assistant.status_topic,
        ] {
            ensure!(
                !topic.is_empty()
                    && !topic.contains(['+', '#', '\0'])
                    && !topic.starts_with('/')
                    && !topic.ends_with('/'),
                "{}",
                tr("Invalid MQTT topic", "Ungültiges MQTT-Topic")
            );
        }
        ensure!(
            self.mqtt.ca_file.is_none() || self.mqtt.tls,
            "{}",
            tr("A CA file requires TLS", "Eine CA-Datei erfordert TLS")
        );
        Ok(())
    }

    pub fn password(&self) -> Result<String> {
        if self.mqtt.password_env.is_empty() {
            return Ok(self.mqtt.password.clone());
        }
        match std::env::var(&self.mqtt.password_env) {
            Ok(value) => Ok(value),
            Err(_) => bail!(
                "{}",
                tr(
                    "MQTT password environment variable is missing or unreadable",
                    "MQTT-Passwort-Umgebungsvariable fehlt oder ist nicht lesbar"
                )
            ),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        use std::io::Write;
        self.validate()?;
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        temporary.write_all(toml::to_string_pretty(self)?.as_bytes())?;
        temporary.as_file().sync_all()?;
        temporary.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    pub fn base_topic(&self) -> String {
        format!("{}/{}", self.mqtt.topic_prefix, self.device_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip() {
        let config = Config::default();
        let decoded: Config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        decoded.validate().unwrap();
        assert!(!decoded.enabled);
        assert_eq!(decoded.device_id, config.device_id);
    }

    #[test]
    fn rejects_invalid_intervals_and_topics() {
        let mut config = Config {
            interval_seconds: 0,
            ..Config::default()
        };
        assert!(config.validate().is_err());
        config.interval_seconds = 30;
        config.mqtt.topic_prefix = "bad/+".into();
        assert!(config.validate().is_err());
        config.mqtt.topic_prefix = "valid".into();
        config.device_id = "bad/id".into();
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_unknown_settings() {
        assert!(toml::from_str::<Config>("enabeld = true").is_err());
    }

    #[test]
    fn saves_valid_settings_without_replacing_them_on_validation_error() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        let mut config = Config::default();
        config.save(&path).unwrap();
        config.device_name = "Büro-PC".into();
        config.mqtt.password = "not-a-real-password".into();
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap().device_name, "Büro-PC");
        assert_eq!(
            Config::load(&path).unwrap().mqtt.password,
            "not-a-real-password"
        );
        config.interval_seconds = 0;
        assert!(config.save(&path).is_err());
        assert_eq!(Config::load(&path).unwrap().interval_seconds, 30);
    }
}
