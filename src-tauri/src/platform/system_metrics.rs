use serde::Serialize;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Networks, System};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetrics {
    cpu_percent: Option<f32>,
    memory_used: Option<u64>,
    memory_total: Option<u64>,
    disk_percent: Option<f64>,
    download_bps: Option<f64>,
    upload_bps: Option<f64>,
    cpu_temperature_c: Option<f32>,
}

struct Sampler {
    system: Option<System>,
    networks: Option<Networks>,
    previous: Option<Instant>,
    temperature: Option<(Instant, Option<f32>)>,
    disk: Option<(Instant, Option<f64>)>,
}

impl Sampler {
    fn new() -> Self {
        Self {
            system: System::new().ok(),
            networks: Networks::new().ok(),
            previous: None,
            temperature: None,
            disk: None,
        }
    }

    fn sample(&mut self) -> SystemMetrics {
        if let Some(system) = &mut self.system {
            system.refresh_cpu_usage();
            system.refresh_memory();
        }
        if let Some(networks) = &mut self.networks {
            networks.refresh(true);
        }
        let now = Instant::now();
        // Prime the counters on startup and after the sidebar has been hidden.
        let interval = self
            .previous
            .replace(now)
            .map(|previous| now.duration_since(previous))
            .filter(|d| {
                (sysinfo::MINIMUM_CPU_UPDATE_INTERVAL..=Duration::from_secs(5)).contains(d)
            });
        let system = self.system.as_ref();
        let memory = system.filter(|s| s.total_memory() > 0);
        let rates = interval
            .zip(self.networks.as_ref())
            .map(|(elapsed, networks)| {
                let mut received = 0;
                let mut sent = 0;
                for (name, data) in networks {
                    if name == "lo" || name == "lo0" {
                        continue;
                    }
                    received += data.received();
                    sent += data.transmitted();
                }
                let seconds = elapsed.as_secs_f64();
                (received as f64 / seconds, sent as f64 / seconds)
            });
        if self.temperature.is_none_or(|(at, reading)| {
            // Avoid probing missing sensor providers on every refresh.
            let seconds = if reading.is_some() { 3 } else { 30 };
            now.duration_since(at) >= Duration::from_secs(seconds)
        }) {
            self.temperature = Some((now, temperature()));
        }
        if self.disk.is_none_or(|(at, _)| now.duration_since(at) >= Duration::from_secs(30)) {
            let percent = system_space().and_then(|(total, free)| {
                (total != 0 && free <= total).then(|| 100.0 * (total - free) as f64 / total as f64)
            });
            self.disk = Some((now, percent));
        }
        SystemMetrics {
            disk_percent: self.disk.and_then(|(_, value)| value),
            cpu_percent: interval.and(system).map(System::global_cpu_usage),
            memory_used: memory.map(System::used_memory),
            memory_total: memory.map(System::total_memory),
            download_bps: rates.map(|r| r.0),
            upload_bps: rates.map(|r| r.1),
            cpu_temperature_c: self.temperature.and_then(|(_, value)| value),
        }
    }
}

#[cfg(windows)]
use crate::disk_cleanup::system_drive_space as system_space;

#[cfg(unix)]
fn system_space() -> Option<(u64, u64)> {
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // statvfs initializes the structure on success. Only the block ratio is needed.
    if unsafe { libc::statvfs(c"/".as_ptr(), stats.as_mut_ptr()) } != 0 {
        return None;
    }
    let stats = unsafe { stats.assume_init() };
    Some((stats.f_blocks as u64, stats.f_bavail as u64))
}

fn select_cpu_temperature<'a>(sensors: impl Iterator<Item = (&'a str, f32)>) -> Option<f32> {
    let mut package: Option<f32> = None;
    let mut core: Option<f32> = None;
    for (label, value) in sensors {
        if !(1.0..=150.0).contains(&value) {
            continue;
        }
        let name = label.to_ascii_lowercase();
        // A distance to the thermal limit is not a temperature reading.
        if name.contains("distance") || name.contains("tjmax") || name.contains("tj max") {
            continue;
        }
        let slot = if name.contains("package")
            || name.contains("tdie")
            || name.contains("tctl")
            || name == "peci cpu"
            || name == "cpu"
        {
            &mut package
        } else if name.contains("core")
            || name.contains("cpu")
            || name.starts_with("k10temp")
            || name.starts_with("k8temp")
        {
            &mut core
        } else {
            continue;
        };
        *slot = Some(slot.unwrap_or(value).max(value));
    }
    package.or(core)
}

#[cfg(not(windows))]
fn temperature() -> Option<f32> {
    let components = sysinfo::Components::new_with_refreshed_list().ok()?;
    select_cpu_temperature(components.iter().filter_map(|component| {
        let label = component.label();
        let name = label.to_ascii_lowercase();
        if ![
            "coretemp ",
            "k10temp ",
            "k8temp ",
            "cpu",
            "peci cpu",
            "p-core",
            "e-core",
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix))
        {
            return None;
        }
        Some((label, component.temperature()?))
    }))
}

#[cfg(windows)]
#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Sensor {
    parent: String,
    name: String,
    value: Option<f32>,
}

#[cfg(windows)]
fn cpu_reading(sensors: &[Sensor]) -> Option<f32> {
    select_cpu_temperature(sensors.iter().filter_map(|sensor| {
        // GPU core and CPU core labels can look alike. Check the hardware owner first.
        let parent = sensor.parent.to_ascii_lowercase();
        if !["/intelcpu/", "/amdcpu/", "/cpu/"]
            .iter()
            .any(|prefix| parent.starts_with(prefix))
        {
            return None;
        }
        Some((sensor.name.as_str(), sensor.value?))
    }))
}

#[cfg(windows)]
fn temperature() -> Option<f32> {
    // Windows ACPI thermal zones do not identify CPU package or core sensors.
    [r"ROOT\LibreHardwareMonitor", r"ROOT\OpenHardwareMonitor"]
        .into_iter()
        .find_map(|namespace| {
            let connection = wmi::WMIConnection::with_namespace_path(namespace).ok()?;
            let sensors = connection
                .raw_query::<Sensor>(
                    "SELECT Parent, Name, Value FROM Sensor WHERE SensorType = 'Temperature'",
                )
                .ok()?;
            cpu_reading(&sensors)
        })
}

#[tauri::command]
pub async fn system_metrics() -> Result<SystemMetrics, String> {
    static SAMPLER: LazyLock<Mutex<Sampler>> = LazyLock::new(|| Mutex::new(Sampler::new()));
    tauri::async_runtime::spawn_blocking(|| {
        SAMPLER
            .lock()
            .map(|mut sampler| sampler.sample())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_cpu_package_and_falls_back_to_hottest_core() {
        let read = |s: &[(&str, f32)]| select_cpu_temperature(s.iter().copied());
        assert_eq!(
            read(&[("CPU Package", 63.0), ("CPU Core #1", 72.0)]),
            Some(63.0)
        );
        assert_eq!(
            read(&[
                ("CPU Package", f32::NAN),
                ("CPU Core #1", 72.0),
                ("CPU Core #2", 71.0),
                ("Core Distance to TjMax", 98.0)
            ]),
            Some(72.0)
        );
        assert_eq!(read(&[("Core #1", -273.15), ("CPU", 200.0)]), None);
    }

    #[cfg(windows)]
    #[test]
    fn rejects_non_cpu_hardware_even_with_similar_sensor_names() {
        let sensor = |parent: &str, name: &str, value| Sensor {
            parent: parent.into(),
            name: name.into(),
            value: Some(value),
        };
        assert_eq!(
            cpu_reading(&[
                sensor("/gpu-nvidia/0", "GPU Core", 72.0),
                sensor("/mainboard/0", "CPU", 25.0)
            ]),
            None
        );
        assert_eq!(
            cpu_reading(&[sensor("/amdcpu/0", "Core (Tctl/Tdie)", 54.5)]),
            Some(54.5)
        );
        assert_eq!(
            cpu_reading(&[sensor("/intelcpu/0", "CPU Package", 50.0)]),
            Some(50.0)
        );
    }

    #[test]
    fn counters_need_a_recent_sample() {
        let mut sampler = Sampler::new();
        let first = sampler.sample();
        assert!(first.disk_percent.is_none_or(|value| (0.0..=100.0).contains(&value)));
        assert!(first.cpu_percent.is_none() && first.download_bps.is_none());
        sampler.previous = Some(Instant::now() - Duration::from_secs(10));
        let resumed = sampler.sample();
        assert!(resumed.cpu_percent.is_none() && resumed.upload_bps.is_none());
    }
}
