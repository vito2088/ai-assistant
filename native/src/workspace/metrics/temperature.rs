//! Query only named CPU sensors. Generic ACPI thermal zones cannot be attributed to a CPU.
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Probe {
    pending: Option<Receiver<Option<f32>>>,
    started: Option<Instant>,
    value: Option<f32>,
}

const REFRESH: Duration = Duration::from_secs(4);
const RETRY: Duration = Duration::from_secs(30);
const STALE: Duration = Duration::from_secs(10);

impl Probe {
    pub(super) fn sample(&mut self, now: Instant) -> Option<f32> {
        // Never wait on a hardware provider while updating the other counters.
        // One in-flight query at most, even if a WMI service stops responding.
        let elapsed = self
            .started
            .map_or(Duration::MAX, |t| now.duration_since(t));
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {
                    if elapsed >= STALE - REFRESH {
                        self.value = None;
                    }
                    return self.value;
                }
                result => self.value = result.unwrap_or(None),
            }
            self.pending = None;
        }
        if elapsed >= STALE {
            self.value = None;
        }
        if elapsed >= if self.value.is_some() { REFRESH } else { RETRY } {
            self.started = Some(now);
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("cpu-temperature".into())
                .spawn(move || {
                    let _ = tx.send(read());
                })
                .is_ok()
            {
                self.pending = Some(rx);
            } else {
                self.value = None;
            }
        }
        self.value
    }
}

#[cfg(not(windows))]
fn read() -> Option<f32> {
    None
}

#[cfg(any(windows, test))]
#[derive(Default)]
struct Readings {
    package: Option<f32>,
    core: Option<f32>,
}

#[cfg(any(windows, test))]
impl Readings {
    fn add(&mut self, parent: &str, label: &str, value: f32) {
        let parent = parent.to_ascii_lowercase();
        if !["/intelcpu/", "/amdcpu/", "/cpu/"]
            .iter()
            .any(|id| parent.starts_with(id))
            || !(1.0..=150.0).contains(&value)
        {
            return;
        }
        let name = label.to_ascii_lowercase();
        if name.contains("distance") || name.contains("tjmax") || name.contains("tj max") {
            return;
        }
        let slot = if name.contains("package")
            || name.contains("tdie")
            || name.contains("tctl")
            || name == "peci cpu"
            || name == "cpu"
        {
            &mut self.package
        } else if name.contains("core") || name.contains("cpu") {
            &mut self.core
        } else {
            return;
        };
        *slot = Some(slot.unwrap_or(value).max(value));
    }

    fn best(self) -> Option<f32> {
        self.package.or(self.core)
    }
}

#[cfg(windows)]
fn read() -> Option<f32> {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    // The worker owns this apartment. Drop every WMI interface before leaving it.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .ok()?;
    let result = [r"ROOT\LibreHardwareMonitor", r"ROOT\OpenHardwareMonitor"]
        .into_iter()
        .find_map(query);
    unsafe { CoUninitialize() };
    result
}

#[cfg(windows)]
fn query(namespace: &str) -> Option<f32> {
    use windows::{
        Win32::System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE,
                RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
            Variant::{VARIANT, VT_BSTR, VT_R4, VT_R8, VariantToString},
            Wmi::{
                IWbemClassObject, IWbemLocator, WBEM_FLAG_CONNECT_USE_MAX_WAIT,
                WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator,
            },
        },
        core::{BSTR, PCWSTR, w},
    };

    fn property(row: &IWbemClassObject, key: PCWSTR) -> Option<VARIANT> {
        let mut value = VARIANT::default();
        unsafe { row.Get(key, 0, &mut value, None, None) }.ok()?;
        Some(value)
    }

    fn text(row: &IWbemClassObject, key: PCWSTR) -> Option<String> {
        let value = property(row, key)?;
        if value.vt() != VT_BSTR {
            return None;
        }
        let mut buf = [0u16; 256];
        unsafe { VariantToString(&value, &mut buf) }.ok()?;
        String::from_utf16(&buf[..buf.iter().position(|c| *c == 0)?]).ok()
    }

    // Only local providers and a fixed read-only query, using the current user's credentials.
    let rows = unsafe {
        let locator: IWbemLocator =
            CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let empty = BSTR::new();
        let service = locator
            .ConnectServer(
                &BSTR::from(namespace),
                &empty,
                &empty,
                &empty,
                WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                &empty,
                None,
            )
            .ok()?;
        CoSetProxyBlanket(
            &service,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        service
            .ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(
                    "SELECT Parent, Name, Value FROM Sensor WHERE SensorType = 'Temperature'",
                ),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
            .ok()?
    };
    let mut sensors = Readings::default();
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        let mut batch = [const { None }; 16];
        let mut count = 0;
        let status = unsafe { rows.Next(500, &mut batch, &mut count) };
        status.ok().ok()?;
        for row in batch.into_iter().take(count as usize).flatten() {
            if let Some(value) = property(&row, w!("Value"))
                && matches!(value.vt(), VT_R4 | VT_R8)
                && let Ok(celsius) = f64::try_from(&value)
                && let Some(parent) = text(&row, w!("Parent"))
                && let Some(name) = text(&row, w!("Name"))
            {
                sensors.add(&parent, &name, celsius as f32);
            }
        }
        if count == 0 || status == windows::Win32::Foundation::S_FALSE {
            break;
        }
    }
    sensors.best()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_hottest_cpu_package_over_cores() {
        let mut sensors = Readings::default();
        sensors.add("/intelcpu/0", "CPU Core #2", 82.);
        sensors.add("/intelcpu/0", "CPU Core #1", 85.);
        sensors.add("/intelcpu/0", "CPU Package", 62.);
        sensors.add("/amdcpu/1", "Core (Tctl/Tdie)", 64.5);
        assert_eq!(sensors.best(), Some(64.5));
    }

    #[test]
    fn ignores_unrelated_and_invalid_sensors() {
        let mut sensors = Readings::default();
        sensors.add("/nvidiagpu/0", "GPU Core", 93.);
        sensors.add("/mainboard/0", "CPU", 63.);
        sensors.add("/cpu/0", "CPU Core Distance to TjMax", 99.);
        for invalid in [0., -273.15, 300., f32::NAN, f32::INFINITY] {
            sensors.add("/cpu/0", "CPU Package", invalid);
        }
        assert_eq!(sensors.package, None);
        assert_eq!(sensors.core, None);
        sensors.add("/IntelCpu/0", "CPU Core #1", 69.);
        sensors.add("/IntelCpu/0", "CPU Core #2", 61.);
        assert_eq!(sensors.best(), Some(69.));
    }

    #[test]
    fn missing_provider_retries_slowly_and_pending_queries_expire() {
        let start = Instant::now();
        let (tx, rx) = mpsc::channel();
        let mut probe = Probe {
            started: Some(start),
            pending: Some(rx),
            value: Some(75.),
        };
        assert_eq!(probe.sample(start + Duration::from_secs(2)), Some(75.));
        assert_eq!(probe.sample(start + STALE), None);
        tx.send(None).unwrap();
        assert_eq!(probe.sample(start + STALE), None);
        assert!(probe.pending.is_none());
        assert_eq!(probe.sample(start + RETRY - Duration::from_secs(1)), None);
        assert!(probe.pending.is_none());
    }
}
