use crate::{
    config::Config,
    discovery,
    i18n::tr,
    metrics::{Collector, DiskSnapshot},
};
use anyhow::{Context, Result};
use rumqttc::{
    AsyncClient, Event, EventLoop, LastWill, MqttOptions, Outgoing, Packet, QoS, TlsConfiguration,
    Transport,
};
use std::{collections::BTreeMap, time::Duration};
use tokio::{sync::mpsc, time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    #[cfg_attr(
        not(any(windows, feature = "desktop")),
        expect(
            dead_code,
            reason = "Manual publication is exposed by desktop frontends"
        )
    )]
    Publish,
    Reload,
    Stop,
}

fn options(config: &Config) -> Result<MqttOptions> {
    let mut options = MqttOptions::new(&config.device_id, &config.mqtt.host, config.mqtt.port);
    options.set_keep_alive(Duration::from_secs(30));
    options.set_clean_session(true);
    options.set_last_will(LastWill::new(
        format!("{}/availability", config.base_topic()),
        "offline",
        QoS::AtLeastOnce,
        true,
    ));
    let password = config.password()?;
    if !config.mqtt.username.is_empty() {
        options.set_credentials(&config.mqtt.username, password);
    }
    if config.mqtt.tls {
        let tls = if let Some(path) = &config.mqtt.ca_file {
            TlsConfiguration::SimpleNative {
                ca: std::fs::read(path).context(tr(
                    "Cannot read CA certificate",
                    "CA-Zertifikat nicht lesbar",
                ))?,
                client_auth: None,
            }
        } else {
            TlsConfiguration::Native
        };
        options.set_transport(Transport::tls_with_config(tls));
    }
    Ok(options)
}

fn publish_discovery(
    client: &AsyncClient,
    pending: &mut BTreeMap<String, serde_json::Value>,
    budget: usize,
) -> Result<usize> {
    let mut count = 0;
    while count < budget {
        let Some((topic, payload)) = pending.first_key_value() else {
            break;
        };
        client.try_publish(topic, QoS::AtLeastOnce, true, serde_json::to_vec(payload)?)?;
        pending.pop_first();
        count += 1;
    }
    Ok(count)
}

fn publish_sample(
    client: &AsyncClient,
    config: &Config,
    collector: &mut Collector,
    known_disks: &mut BTreeMap<String, DiskSnapshot>,
    pending: &mut BTreeMap<String, serde_json::Value>,
) -> Result<()> {
    let snapshot = collector.sample();
    if config.home_assistant.discovery {
        let new_disks = snapshot
            .disks
            .iter()
            .filter(|(id, _)| !known_disks.contains_key(*id))
            .map(|(id, disk)| (id.clone(), disk.clone()))
            .collect();
        pending.extend(discovery::disk_messages(config, &new_disks));
        known_disks.extend(snapshot.disks.clone());
    }
    let payload = serde_json::to_vec(&snapshot)?;
    client.try_publish(
        format!("{}/state", config.base_topic()),
        QoS::AtLeastOnce,
        false,
        payload,
    )?;
    Ok(())
}

pub async fn run(
    config: &Config,
    commands: &mut mpsc::Receiver<Command>,
    status: &(impl Fn(String) + Sync),
) -> Result<Command> {
    let (client, mut eventloop) = AsyncClient::new(options(config)?, 64);
    eventloop.network_options.set_connection_timeout(5);
    let mut collector = Collector::new(config.temperature.clone());
    let mut interval = time::interval_at(
        time::Instant::now() + sysinfo::MINIMUM_CPU_UPDATE_INTERVAL,
        Duration::from_secs(config.interval_seconds),
    );
    interval.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut connected = false;
    let mut queued_publications = 0_usize;
    let mut pending_discovery = BTreeMap::new();
    let mut known_disks = BTreeMap::new();
    let mut ready_at = time::Instant::now() + sysinfo::MINIMUM_CPU_UPDATE_INTERVAL;
    status(tr("Connecting to MQTT ...", "MQTT verbindet ...").into());
    loop {
        if connected {
            queued_publications += publish_discovery(
                &client,
                &mut pending_discovery,
                32_usize.saturating_sub(queued_publications),
            )?;
        }
        let outcome = {
            let poll = eventloop.poll();
            tokio::pin!(poll);
            loop {
                tokio::select! {
                command = commands.recv() => {
                    match command.unwrap_or(Command::Stop) {
                        Command::Publish if connected => {
                            publish_sample(&client, config, &mut collector, &mut known_disks, &mut pending_discovery)?;
                            queued_publications += 1;
                        },
                        Command::Publish => {},
                        command => break Err(command),
                    }
                }
                _ = interval.tick() => {
                    if connected && time::Instant::now() >= ready_at {
                        publish_sample(&client, config, &mut collector, &mut known_disks, &mut pending_discovery)?;
                        queued_publications += 1;
                    }
                }
                event = &mut poll => break Ok(event),
                    }
            }
        };
        let event = match outcome {
            Ok(event) => event,
            Err(command) => {
                if connected {
                    disconnect(&client, &mut eventloop, config, queued_publications).await;
                }
                return Ok(command);
            }
        };
        match event {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                connected = true;
                ready_at = time::Instant::now() + sysinfo::MINIMUM_CPU_UPDATE_INTERVAL;
                interval.reset_at(ready_at);
                if config.home_assistant.discovery {
                    client.try_subscribe(&config.home_assistant.status_topic, QoS::AtLeastOnce)?;
                }
                queued_publications = 0;
                pending_discovery.clear();
                if config.home_assistant.discovery {
                    pending_discovery.extend(discovery::messages(config));
                    pending_discovery.extend(discovery::disk_messages(config, &known_disks));
                }
                client.try_publish(
                    format!("{}/availability", config.base_topic()),
                    QoS::AtLeastOnce,
                    true,
                    "online",
                )?;
                queued_publications += 1;
                status(tr("MQTT connected", "MQTT verbunden").into());
                tracing::info!("MQTT connected");
            }
            Ok(Event::Incoming(Packet::Publish(message)))
                if message.topic == config.home_assistant.status_topic
                    && message.payload.as_ref() == b"online" =>
            {
                if config.home_assistant.discovery {
                    pending_discovery.extend(discovery::messages(config));
                    pending_discovery.extend(discovery::disk_messages(config, &known_disks));
                }
                if time::Instant::now() >= ready_at {
                    publish_sample(
                        &client,
                        config,
                        &mut collector,
                        &mut known_disks,
                        &mut pending_discovery,
                    )?;
                    queued_publications += 1;
                }
            }
            Ok(Event::Outgoing(Outgoing::Publish(_))) => {
                queued_publications = queued_publications.saturating_sub(1);
            }
            Ok(_) => {}
            Err(error) => {
                connected = false;
                status(
                    tr(
                        "MQTT disconnected - retrying in 5 s",
                        "MQTT getrennt - neuer Versuch in 5 s",
                    )
                    .into(),
                );
                tracing::warn!(%error, "MQTT connection lost");
                loop {
                    tokio::select! {
                        _ = time::sleep(Duration::from_secs(5)) => break,
                        command = commands.recv() => match command.unwrap_or(Command::Stop) {
                            Command::Publish => {},
                            command => return Ok(command),
                        }
                    }
                }
            }
        }
    }
}

async fn disconnect(
    client: &AsyncClient,
    eventloop: &mut EventLoop,
    config: &Config,
    mut queued: usize,
) {
    let flush = async {
        while queued > 0 || eventloop.state.inflight() > 0 {
            if matches!(
                eventloop.poll().await?,
                Event::Outgoing(Outgoing::Publish(_))
            ) {
                queued = queued.saturating_sub(1);
            }
        }
        client.try_publish(
            format!("{}/availability", config.base_topic()),
            QoS::AtLeastOnce,
            true,
            "offline",
        )?;
        let offline_id = loop {
            if let Event::Outgoing(Outgoing::Publish(packet_id)) = eventloop.poll().await? {
                break packet_id;
            }
        };
        loop {
            if matches!(eventloop.poll().await?, Event::Incoming(Packet::PubAck(ack)) if ack.pkid == offline_id)
            {
                break;
            }
        }
        client.try_disconnect()?;
        loop {
            match eventloop.poll().await? {
                Event::Outgoing(Outgoing::Disconnect) => break,
                _ => continue,
            }
        }
        Ok::<(), anyhow::Error>(())
    };
    match time::timeout(Duration::from_secs(3), flush).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            tracing::warn!(%error, "MQTT disconnect failed; broker will use last will")
        }
        Err(_) => tracing::warn!("MQTT disconnect timed out; broker will use last will"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;
    use rumqttc::mqttbytes::{
        self,
        v4::{ConnAck, ConnectReturnCode, PubAck, Publish, SubAck, SubscribeReasonCode},
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    async fn receive(stream: &mut TcpStream, buffer: &mut BytesMut) -> Packet {
        loop {
            match Packet::read(buffer, 1024 * 1024) {
                Ok(packet) => return packet,
                Err(mqttbytes::Error::InsufficientBytes(_)) => {
                    assert!(
                        stream.read_buf(buffer).await.unwrap() > 0,
                        "Verbindung unerwartet geschlossen"
                    );
                }
                Err(error) => panic!("MQTT-Paket ungueltig: {error}"),
            }
        }
    }

    async fn send(stream: &mut TcpStream, packet: Packet) {
        let mut bytes = BytesMut::new();
        packet.write(&mut bytes, 1024 * 1024).unwrap();
        stream.write_all(&bytes).await.unwrap();
    }

    #[tokio::test]
    async fn mqtt_discovery_reconnect_birth_and_shutdown() {
        let _ = tracing_subscriber::fmt()
            .with_test_writer()
            .with_max_level(tracing::Level::DEBUG)
            .try_init();
        time::timeout(Duration::from_secs(25), async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let mut config = Config {
                enabled: true,
                interval_seconds: 2,
                ..Config::default()
            };
            config.mqtt.host = "127.0.0.1".into();
            config.mqtt.port = listener.local_addr().unwrap().port();
            let (sender, mut receiver) = mpsc::channel(8);
            let base = config.base_topic();
            let expected_disks = Collector::new(config.temperature.clone()).sample().disks;
            let expected_discovery = 6 + expected_disks.len() * 4;
            let discovery_prefix = config.home_assistant.discovery_prefix.clone();
            let status_topic = config.home_assistant.status_topic.clone();
            let broker = tokio::spawn(async move {
                let mut all_messages = Vec::new();
                for connection_index in 0..2 {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut buffer = BytesMut::new();
                    let Packet::Connect(connect) = receive(&mut stream, &mut buffer).await else {
                        panic!("CONNECT fehlt")
                    };
                    let will = connect.last_will.unwrap();
                    assert_eq!(will.topic, format!("{base}/availability"));
                    assert_eq!(will.message.as_ref(), b"offline");
                    assert!(will.retain);
                    send(
                        &mut stream,
                        Packet::ConnAck(ConnAck {
                            session_present: false,
                            code: ConnectReturnCode::Success,
                        }),
                    )
                    .await;
                    let mut discoveries = 0;
                    let mut states = 0;
                    let mut birth_sent = false;
                    let mut stopped = false;
                    loop {
                        match receive(&mut stream, &mut buffer).await {
                            Packet::Subscribe(subscription) => {
                                assert_eq!(subscription.filters[0].path, status_topic);
                                send(
                                    &mut stream,
                                    Packet::SubAck(SubAck::new(
                                        subscription.pkid,
                                        vec![SubscribeReasonCode::Success(QoS::AtLeastOnce)],
                                    )),
                                )
                                .await;
                            }
                            Packet::Publish(message) => {
                                if message.qos == QoS::AtLeastOnce {
                                    send(&mut stream, Packet::PubAck(PubAck::new(message.pkid)))
                                        .await;
                                }
                                if message.topic.starts_with(&format!("{discovery_prefix}/")) {
                                    assert!(message.retain);
                                    discoveries += 1;
                                }
                                if message.topic == format!("{base}/state") {
                                    assert!(!message.retain);
                                    let snapshot: serde_json::Value =
                                        serde_json::from_slice(&message.payload).unwrap();
                                    assert!(snapshot["ram_total_bytes"].as_u64().unwrap() > 0);
                                    for (id, disk) in &expected_disks {
                                        assert_eq!(snapshot["disks"][id]["total_bytes"], disk.total_bytes);
                                        assert!(snapshot["disks"][id]["usage_percent"].as_f64().is_some());
                                    }
                                    states += 1;
                                    if connection_index == 1 && !birth_sent {
                                        send(
                                            &mut stream,
                                            Packet::Publish(Publish::new(
                                                &status_topic,
                                                QoS::AtMostOnce,
                                                "online",
                                            )),
                                        )
                                        .await;
                                        birth_sent = true;
                                    }
                                }
                                all_messages.push(message);
                                if connection_index == 0 && discoveries >= expected_discovery && states >= 1 {
                                    break;
                                }
                                if connection_index == 1
                                    && discoveries >= expected_discovery * 2
                                    && states >= 2
                                    && !stopped
                                {
                                    sender.send(Command::Stop).await.unwrap();
                                    stopped = true;
                                }
                            }
                            Packet::Disconnect => {
                                assert_eq!(connection_index, 1);
                                return all_messages;
                            }
                            Packet::PingReq => send(&mut stream, Packet::PingResp).await,
                            _ => {}
                        }
                    }
                }
                panic!("DISCONNECT fehlt")
            });
            assert_eq!(
                run(&config, &mut receiver, &|_| {}).await.unwrap(),
                Command::Stop
            );
            let messages = broker.await.unwrap();
            assert!(messages.iter().any(|message| message.topic.ends_with("/cpu_usage_percent/config")
                && serde_json::from_slice::<serde_json::Value>(&message.payload).unwrap()["suggested_display_precision"] == 2));
            let availability: Vec<_> = messages
                .iter()
                .filter(|message| message.topic.ends_with("/availability"))
                .collect();
            assert!(
                availability
                    .iter()
                    .any(|message| message.payload.as_ref() == b"online")
            );
            let last = availability.last().unwrap();
            assert_eq!(last.payload.as_ref(), b"offline");
            assert!(last.retain);
        })
        .await
        .expect("MQTT-Integrationstest hat Zeitlimit ueberschritten");
    }

    #[tokio::test]
    async fn can_stop_when_broker_is_offline() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let mut config = Config::default();
        config.mqtt.host = "127.0.0.1".into();
        config.mqtt.port = port;
        let (sender, mut receiver) = mpsc::channel(8);
        tokio::spawn(async move {
            time::sleep(Duration::from_millis(300)).await;
            sender.send(Command::Stop).await.unwrap();
        });
        let result = time::timeout(Duration::from_secs(3), run(&config, &mut receiver, &|_| {}))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(result, Command::Stop);
    }

    #[test]
    fn discovery_is_sent_in_bounded_batches() {
        let config = Config::default();
        let (client, _eventloop) = AsyncClient::new(options(&config).unwrap(), 64);
        let mut pending = BTreeMap::new();
        for index in 0..100 {
            for (topic, payload) in discovery::messages(&config) {
                pending.insert(format!("test/{index}/{topic}"), payload);
            }
        }
        assert_eq!(pending.len(), 600);
        assert_eq!(publish_discovery(&client, &mut pending, 32).unwrap(), 32);
        assert_eq!(pending.len(), 568);
        assert_eq!(publish_discovery(&client, &mut pending, 0).unwrap(), 0);
        assert_eq!(pending.len(), 568);
    }
}
