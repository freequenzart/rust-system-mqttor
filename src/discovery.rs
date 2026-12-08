use crate::{config::Config, i18n::tr, metrics::DiskSnapshot};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn messages(config: &Config) -> Vec<(String, Value)> {
    let definitions = [
        (
            "cpu_usage_percent",
            tr("CPU usage", "CPU-Auslastung"),
            "%",
            None,
            "mdi:cpu-64-bit",
        ),
        (
            "ram_usage_percent",
            tr("RAM usage", "RAM-Auslastung"),
            "%",
            None,
            "mdi:memory",
        ),
        (
            "ram_used_bytes",
            tr("RAM used", "RAM belegt"),
            "GiB",
            Some("data_size"),
            "mdi:memory",
        ),
        (
            "ram_total_bytes",
            tr("RAM total", "RAM gesamt"),
            "GiB",
            Some("data_size"),
            "mdi:memory",
        ),
        (
            "uptime_seconds",
            "Uptime",
            "s",
            Some("duration"),
            "mdi:timer-outline",
        ),
        (
            "temperature_celsius",
            tr("Temperature", "Temperatur"),
            "\u{00b0}C",
            Some("temperature"),
            "mdi:thermometer",
        ),
    ];
    definitions.into_iter().map(|(key, name, unit, class, icon)| {
        let (topic, mut payload) = sensor_message(config, key, name, unit, class, icon);
        if unit == "GiB" {
            payload["value_template"] = json!(format!("{{{{ (value_json.{key} / 1073741824) | round(2) }}}}"));
        }
        if key == "temperature_celsius" {
            payload.as_object_mut().unwrap().remove("availability_topic");
            payload["availability_mode"] = json!("all");
            payload["availability"] = json!([
                {"topic": format!("{}/availability", config.base_topic())},
                {"topic": format!("{}/state", config.base_topic()),
                 "value_template": "{{ 'online' if value_json.temperature_celsius is not none else 'offline' }}"}
            ]);
        }
        (topic, payload)
    }).collect()
}

fn sensor_message(
    config: &Config,
    key: &str,
    name: &str,
    unit: &str,
    class: Option<&str>,
    icon: &str,
) -> (String, Value) {
    let mut payload = json!({
        "name": name,
        "unique_id": format!("{}_{}", config.device_id, key),
        "state_topic": format!("{}/state", config.base_topic()),
        "value_template": format!("{{{{ value_json.{key} }}}}"),
        "unit_of_measurement": unit,
        "state_class": "measurement",
        "icon": icon,
        "expire_after": config.interval_seconds * 3 + 30,
        "availability_topic": format!("{}/availability", config.base_topic()),
        "payload_available": "online",
        "payload_not_available": "offline",
        "device": {
            "identifiers": [config.device_id],
            "name": config.device_name,
            "manufacturer": "RustSystemMQTTor",
            "model": format!("{} system monitor", std::env::consts::OS),
            "sw_version": env!("CARGO_PKG_VERSION")
        },
        "origin": {"name": "RustSystemMQTTor", "sw_version": env!("CARGO_PKG_VERSION")}
    });
    if let Some(class) = class {
        payload["device_class"] = json!(class);
    }
    if key != "uptime_seconds" {
        payload["suggested_display_precision"] = json!(2);
    }
    (
        format!(
            "{}/sensor/{}/{key}/config",
            config.home_assistant.discovery_prefix, config.device_id
        ),
        payload,
    )
}

pub fn disk_messages(
    config: &Config,
    disks: &BTreeMap<String, DiskSnapshot>,
) -> Vec<(String, Value)> {
    let mut messages = Vec::new();
    for (id, disk) in disks {
        for (field, label, unit, class) in [
            (
                "total_bytes",
                tr("total", "gesamt"),
                "GiB",
                Some("data_size"),
            ),
            ("free_bytes", tr("free", "frei"), "GiB", Some("data_size")),
            ("used_bytes", tr("used", "belegt"), "GiB", Some("data_size")),
            ("usage_percent", tr("usage", "Belegung"), "%", None),
        ] {
            let key = format!("{id}_{field}");
            let name = format!("{} {} {label}", tr("Drive", "Laufwerk"), disk.mount_point);
            let (topic, mut payload) =
                sensor_message(config, &key, &name, unit, class, "mdi:harddisk");
            payload["value_template"] = json!(format!(
                "{{{{ value_json.disks.get('{id}', {{}}).get('{field}') }}}}"
            ));
            if unit == "GiB" {
                payload["value_template"] = json!(format!(
                    "{{% set disk = value_json.disks.get('{id}') %}}{{{{ (disk.{field} / 1073741824) | round(2) if disk else none }}}}"
                ));
            }
            payload
                .as_object_mut()
                .unwrap()
                .remove("availability_topic");
            payload["availability_mode"] = json!("all");
            payload["availability"] = json!([
                {"topic": format!("{}/availability", config.base_topic())},
                {"topic": format!("{}/state", config.base_topic()),
                 "value_template": format!("{{{{ 'online' if '{id}' in value_json.disks else 'offline' }}}}")}
            ]);
            messages.push((topic, payload));
        }
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_has_stable_ids_and_shared_device() {
        let config = Config::default();
        let messages = messages(&config);
        assert_eq!(messages.len(), 6);
        let mut ids = std::collections::HashSet::new();
        for (topic, payload) in &messages {
            assert!(topic.ends_with("/config"));
            assert!(ids.insert(payload["unique_id"].as_str().unwrap()));
            assert_eq!(payload["device"]["identifiers"][0], config.device_id);
            assert_eq!(
                payload["state_topic"],
                format!("{}/state", config.base_topic())
            );
        }
        let temperature = &messages[5].1;
        assert_eq!(temperature["availability_mode"], "all");
        assert_eq!(temperature["availability"].as_array().unwrap().len(), 2);
        assert!(temperature.get("availability_topic").is_none());
        assert_eq!(temperature["suggested_display_precision"], 2);
    }

    #[test]
    fn disk_discovery_has_stable_templates_and_handles_removal() {
        let disks = BTreeMap::from([(
            "disk_433a5c".into(),
            DiskSnapshot {
                name: "Windows".into(),
                mount_point: "C:\\".into(),
                file_system: "NTFS".into(),
                kind: "SSD".into(),
                removable: false,
                total_bytes: 300,
                free_bytes: 200,
                total: "300.00 B".into(),
                used: "100.00 B".into(),
                free: "200.00 B".into(),
                used_bytes: 100,
                usage_percent: 33.33,
            },
        )]);
        let config = Config::default();
        let messages = disk_messages(&config, &disks);
        assert_eq!(messages.len(), 4);
        let mut ids = std::collections::HashSet::new();
        for (topic, payload) in &messages {
            assert!(topic.contains("/disk_433a5c_"));
            assert!(ids.insert(payload["unique_id"].as_str().unwrap()));
            assert_eq!(payload["device"]["identifiers"][0], config.device_id);
            assert_eq!(payload["suggested_display_precision"], 2);
            assert!(
                payload["value_template"]
                    .as_str()
                    .unwrap()
                    .contains(".get('disk_433a5c'")
            );
            assert_eq!(payload["availability_mode"], "all");
            assert!(
                payload["availability"][1]["value_template"]
                    .as_str()
                    .unwrap()
                    .contains("'disk_433a5c' in value_json.disks")
            );
        }
        assert_eq!(messages[0].1["device_class"], "data_size");
        assert_eq!(messages[0].1["unit_of_measurement"], "GiB");
        assert!(
            messages[0].1["value_template"]
                .as_str()
                .unwrap()
                .contains("1073741824")
        );
        assert_eq!(messages[3].1["unit_of_measurement"], "%");
        assert!(disk_messages(&config, &BTreeMap::new()).is_empty());
    }
}
