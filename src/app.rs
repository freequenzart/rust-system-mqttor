use crate::{
    config::Config,
    i18n::tr,
    mqtt::{self, Command},
};
use anyhow::Result;
use std::path::PathBuf;
use tokio::sync::mpsc;

pub async fn supervise(
    path: PathBuf,
    mut commands: mpsc::Receiver<Command>,
    status: impl Fn(String) + Sync,
) -> Result<()> {
    loop {
        let next = match Config::load(&path) {
            Ok(config) if config.enabled => {
                match mqtt::run(&config, &mut commands, &status).await {
                    Ok(command) => command,
                    Err(error) => {
                        tracing::error!(%error, "Cannot start MQTT; reload configuration");
                        status(
                            tr(
                                "MQTT error - check logs and reload",
                                "MQTT-Fehler - Log prüfen und neu laden",
                            )
                            .into(),
                        );
                        wait_for_reload(&mut commands).await
                    }
                }
            }
            Ok(_) => {
                status(tr("Publishing disabled", "Übertragung deaktiviert").into());
                wait_for_reload(&mut commands).await
            }
            Err(error) => {
                tracing::error!(%error, "Invalid configuration");
                status(
                    tr(
                        "Configuration error - check logs",
                        "Konfigurationsfehler - Log prüfen",
                    )
                    .into(),
                );
                wait_for_reload(&mut commands).await
            }
        };
        if next == Command::Stop {
            return Ok(());
        }
        status(
            tr(
                "Reloading configuration ...",
                "Konfiguration wird neu geladen ...",
            )
            .into(),
        );
    }
}

async fn wait_for_reload(commands: &mut mpsc::Receiver<Command>) -> Command {
    loop {
        match commands.recv().await.unwrap_or(Command::Stop) {
            Command::Publish => {}
            command => return command,
        }
    }
}

pub fn headless(path: PathBuf) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let (sender, receiver) = mpsc::channel(8);
    runtime.block_on(async {
        #[cfg(unix)]
        let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        #[cfg(unix)]
        let mut reload = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::hangup())?;
        tokio::spawn(async move {
            #[cfg(unix)]
            loop {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => { let _ = sender.send(Command::Stop).await; break; }
                    _ = terminate.recv() => { let _ = sender.send(Command::Stop).await; break; }
                    _ = reload.recv() => { if sender.send(Command::Reload).await.is_err() { break; } }
                }
            }
            #[cfg(not(unix))]
            if tokio::signal::ctrl_c().await.is_ok() { let _ = sender.send(Command::Stop).await; }
        });
        supervise(path, receiver, |message| println!("{message}")).await
    })
}
