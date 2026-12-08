mod app;
mod config;
mod discovery;
mod i18n;
mod metrics;
mod mqtt;
mod platform;
mod setup;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use i18n::tr;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "RustSystemMQTTor",
    version,
    about = tr("System telemetry for Home Assistant over MQTT", "Systemtelemetrie für Home Assistant per MQTT")
)]
struct Cli {
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    Setup,
    Settings,
    Run {
        #[arg(long)]
        headless: bool,
    },
    Init,
    Check,
    Sample,
    Autostart {
        action: AutostartAction,
    },
}

#[derive(Clone, ValueEnum)]
enum AutostartAction {
    Enable,
    Disable,
}

fn main() {
    if let Err(error) = execute() {
        eprintln!("RustSystemMQTTor: {error:#}");
        if std::env::args_os().len() == 1 {
            platform::show_error(&format!("{error:#}"));
        }
        std::process::exit(1);
    }
}

fn execute() -> Result<()> {
    let cli = Cli::parse();
    let path = cli.config.map(Ok).unwrap_or_else(config::default_path)?;
    let command = cli.command.unwrap_or(Action::Run { headless: false });
    if matches!(command, Action::Setup) {
        return setup::run(&path);
    }
    if matches!(command, Action::Settings) {
        return platform::settings(&path);
    }
    let headless =
        matches!(command, Action::Run { headless: true }) || !platform::desktop_available();
    let created = if matches!(command, Action::Run { .. }) && headless {
        anyhow::ensure!(
            path.is_file(),
            "{}: {}",
            tr(
                "Configuration missing; run setup first or supply --config",
                "Konfiguration fehlt; zuerst setup ausführen oder --config angeben"
            ),
            path.display()
        );
        false
    } else {
        config::Config::create(&path)?
    };
    let path = path.canonicalize().context(tr(
        "Cannot resolve configuration path",
        "Konfigurationspfad nicht auflösbar",
    ))?;
    match command {
        Action::Setup => unreachable!(),
        Action::Settings => unreachable!(),
        Action::Init => println!(
            "{}: {} ({}: {created})",
            tr("Configuration", "Konfiguration"),
            path.display(),
            tr("new", "neu")
        ),
        Action::Check => {
            let config = config::Config::load(&path)?;
            let _ = config.password()?;
            if let Some(ca_file) = config.mqtt.ca_file {
                std::fs::read(ca_file).context(tr(
                    "Cannot read CA certificate",
                    "CA-Zertifikat nicht lesbar",
                ))?;
            }
            println!(
                "{}: {}",
                tr(
                    "Configuration valid; publishing enabled",
                    "Konfiguration gültig; Übertragung aktiviert"
                ),
                config.enabled
            );
        }
        Action::Sample => {
            let config = config::Config::load(&path)?;
            let mut collector = metrics::Collector::new(config.temperature);
            std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
            println!("{}", serde_json::to_string_pretty(&collector.sample())?);
        }
        Action::Autostart { action } => {
            platform::set_autostart(matches!(action, AutostartAction::Enable), &path)?;
            println!("{}", tr("Autostart updated", "Autostart aktualisiert"));
        }
        Action::Run { .. } => {
            let lock = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(platform::lock_path(&path)?)?;
            fs2::FileExt::try_lock_exclusive(&lock).context(tr(
                "An instance is already running for this configuration",
                "Für diese Konfiguration läuft bereits eine Instanz",
            ))?;
            let _guard = if cfg!(target_os = "linux") && headless {
                tracing_subscriber::fmt()
                    .with_ansi(false)
                    .with_env_filter(
                        tracing_subscriber::EnvFilter::try_from_default_env()
                            .unwrap_or_else(|_| "info".into()),
                    )
                    .with_writer(std::io::stderr)
                    .init();
                None
            } else {
                let logs = platform::log_dir()?;
                let appender = tracing_appender::rolling::Builder::new()
                    .rotation(tracing_appender::rolling::Rotation::DAILY)
                    .filename_prefix("RustSystemMQTTor")
                    .filename_suffix("log")
                    .max_log_files(7)
                    .build(&logs)?;
                let (writer, guard) = tracing_appender::non_blocking(appender);
                tracing_subscriber::fmt()
                    .with_ansi(false)
                    .with_env_filter(
                        tracing_subscriber::EnvFilter::try_from_default_env()
                            .unwrap_or_else(|_| "info".into()),
                    )
                    .with_writer(writer)
                    .init();
                Some(guard)
            };
            tracing::info!(
                version = env!("CARGO_PKG_VERSION"),
                "RustSystemMQTTor started"
            );
            if headless {
                app::headless(path)?;
            } else {
                platform::tray(path, created)?;
            }
            tracing::info!("RustSystemMQTTor stopped");
        }
    }
    Ok(())
}
