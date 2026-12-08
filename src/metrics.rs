use crate::config::Temperature;
#[cfg(windows)]
use crate::i18n::tr;
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{Components, Disks, System};

#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub cpu_usage_percent: f64,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub ram_used: String,
    pub ram_total: String,
    pub ram_usage_percent: f64,
    pub uptime_seconds: u64,
    pub temperature_celsius: Option<f64>,
    pub temperature_source: Option<String>,
    pub disks: BTreeMap<String, DiskSnapshot>,
    pub sampled_at_unix: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DiskSnapshot {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub kind: String,
    pub removable: bool,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub total: String,
    pub used: String,
    pub free: String,
    pub usage_percent: f64,
}

pub struct Collector {
    system: System,
    components: Components,
    disks: Disks,
    temperature: Temperature,
}

impl Collector {
    pub fn new(temperature: Temperature) -> Self {
        let mut system = System::new();
        system.refresh_cpu_usage();
        Self {
            system,
            components: Components::new_with_refreshed_list(),
            disks: Disks::new_with_refreshed_list(),
            temperature,
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.components.refresh(true);
        self.disks.refresh(true);
        let filter = self.temperature.label_contains.to_lowercase();
        let mut readings: Vec<(String, f32)> = self
            .components
            .iter()
            .filter_map(|component| {
                component
                    .temperature()
                    .map(|value| (component.label().to_owned(), value))
            })
            .collect();
        #[cfg(windows)]
        if self.temperature.libre_hardware_monitor {
            match libre_temperatures() {
                Ok(values) => readings.extend(values),
                Err(error) => {
                    tracing::warn!(%error, "{}", tr("LibreHardwareMonitor unavailable", "LibreHardwareMonitor nicht verfügbar"))
                }
            }
        }
        let selected = select_temperature(&mut readings, &filter);
        let total = self.system.total_memory();
        let used = self.system.used_memory();
        Snapshot {
            cpu_usage_percent: round_two(f64::from(self.system.global_cpu_usage())),
            ram_used_bytes: used,
            ram_total_bytes: total,
            ram_used: format_bytes(used),
            ram_total: format_bytes(total),
            ram_usage_percent: if total == 0 {
                0.0
            } else {
                round_two(used as f64 / total as f64 * 100.0)
            },
            uptime_seconds: System::uptime(),
            temperature_celsius: selected
                .as_ref()
                .map(|(_, value)| round_two(f64::from(*value))),
            temperature_source: selected.map(|(label, _)| label),
            disks: self
                .disks
                .iter()
                .filter(|disk| disk.total_space() > 0)
                .map(|disk| {
                    let id = disk_id(disk.mount_point().as_os_str().as_encoded_bytes());
                    (
                        id,
                        DiskSnapshot {
                            name: disk.name().to_string_lossy().into_owned(),
                            mount_point: disk.mount_point().to_string_lossy().into_owned(),
                            file_system: disk.file_system().to_string_lossy().into_owned(),
                            kind: format!("{:?}", disk.kind()),
                            removable: disk.is_removable(),
                            ..DiskSnapshot::storage(disk.total_space(), disk.available_space())
                        },
                    )
                })
                .collect(),
            sampled_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        }
    }
}

fn round_two(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn format_bytes(bytes: u64) -> String {
    let units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.2} {}", units[unit])
}

fn disk_id(mount: &[u8]) -> String {
    use std::fmt::Write;
    let mut id = String::from("disk_");
    for byte in mount {
        write!(&mut id, "{byte:02x}").unwrap();
    }
    id
}

impl DiskSnapshot {
    fn storage(total_bytes: u64, free_bytes: u64) -> Self {
        let free_bytes = free_bytes.min(total_bytes);
        let used_bytes = total_bytes - free_bytes;
        Self {
            name: String::new(),
            mount_point: String::new(),
            file_system: String::new(),
            kind: String::new(),
            removable: false,
            total_bytes,
            used_bytes,
            free_bytes,
            total: format_bytes(total_bytes),
            used: format_bytes(used_bytes),
            free: format_bytes(free_bytes),
            usage_percent: if total_bytes == 0 {
                0.0
            } else {
                round_two(used_bytes as f64 / total_bytes as f64 * 100.0)
            },
        }
    }
}

fn select_temperature(readings: &mut [(String, f32)], filter: &str) -> Option<(String, f32)> {
    readings.sort_by(|left, right| left.0.cmp(&right.0));
    readings
        .iter()
        .filter(|(label, value)| {
            value.is_finite()
                && (-50.0..=150.0).contains(value)
                && label.to_lowercase().contains(filter)
        })
        .max_by(|left, right| left.1.total_cmp(&right.1))
        .cloned()
}

#[cfg(windows)]
fn libre_temperatures() -> anyhow::Result<Vec<(String, f32)>> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Sensor {
        name: String,
        value: Option<f32>,
        parent: String,
    }
    let connection = wmi::WMIConnection::with_namespace_path(
        "ROOT\\LibreHardwareMonitor",
        wmi::COMLibrary::new()?,
    )?;
    let sensors: Vec<Sensor> = connection
        .raw_query("SELECT Name, Value, Parent FROM Sensor WHERE SensorType = 'Temperature'")?;
    Ok(sensors
        .into_iter()
        .filter_map(|sensor| {
            sensor
                .value
                .map(|value| (format!("{} {}", sensor.parent, sensor.name), value))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperature_filters_invalid_and_missing_values() {
        let mut readings = vec![
            ("CPU Package".into(), 55.0),
            ("GPU".into(), 70.0),
            ("CPU invalid".into(), f32::NAN),
        ];
        assert_eq!(select_temperature(&mut readings, "cpu").unwrap().1, 55.0);
        assert_eq!(select_temperature(&mut readings, "").unwrap().1, 70.0);
        assert!(select_temperature(&mut readings, "absent").is_none());
    }

    #[test]
    fn collects_real_memory_and_uptime() {
        let sample = Collector::new(Temperature::default()).sample();
        assert!(sample.ram_total_bytes > 0);
        assert!(sample.ram_used_bytes <= sample.ram_total_bytes);
        assert!((0.0..=100.0).contains(&sample.ram_usage_percent));
        assert!(sample.uptime_seconds > 0);
        for disk in sample.disks.values() {
            assert!(disk.total_bytes > 0);
            assert_eq!(disk.used_bytes + disk.free_bytes, disk.total_bytes);
            assert!((0.0..=100.0).contains(&disk.usage_percent));
        }
    }

    #[test]
    fn rounds_decimal_values_before_json_serialization() {
        assert_eq!(serde_json::to_string(&round_two(12.3456)).unwrap(), "12.35");
        assert_eq!(round_two(f64::from(53.126_f32)), 53.13);
        assert_eq!(round_two(-12.346), -12.35);
        assert_eq!(round_two(0.0), 0.0);
    }

    #[test]
    fn disk_storage_is_exact_and_handles_empty_media() {
        let disk = DiskSnapshot::storage(300, 200);
        assert_eq!(disk.used_bytes, 100);
        assert_eq!(disk.free_bytes, 200);
        assert_eq!(disk.usage_percent, 33.33);
        assert_eq!(disk.total, "300.00 B");
        assert_eq!(DiskSnapshot::storage(0, 0).usage_percent, 0.0);
        assert_eq!(DiskSnapshot::storage(100, 200).used_bytes, 0);
    }

    #[test]
    fn formats_binary_sizes_with_two_decimals() {
        assert_eq!(format_bytes(0), "0.00 B");
        assert_eq!(format_bytes(1536), "1.50 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.00 MiB");
        assert_eq!(format_bytes(64 * 1024_u64.pow(3)), "64.00 GiB");
        assert_eq!(format_bytes(2 * 1024_u64.pow(4)), "2.00 TiB");
        assert_eq!(format_bytes(u64::MAX), "16.00 EiB");
    }

    #[test]
    fn disk_ids_do_not_depend_on_listing_order_or_volume_label() {
        assert_eq!(disk_id(b"C:\\"), "disk_433a5c");
        assert_ne!(disk_id(b"C:\\"), disk_id(b"D:\\"));
        assert_ne!(disk_id(b"/mnt/a-b"), disk_id(b"/mnt/a_b"));
    }
}
