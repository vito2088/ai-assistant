use super::*;
use std::time::{Duration, Instant};
use sysinfo::{Networks, System};

mod temperature;

#[derive(Default, serde::Serialize)]
pub(super) struct Metrics {
    pub visible: bool,
    cpu_percent: Option<f32>,
    cpu_temperature_c: Option<f32>,
    memory_used: Option<u64>,
    memory_total: Option<u64>,
    disk_percent: Option<f64>,
    download_bps: Option<f64>,
    upload_bps: Option<f64>,
}

fn disk_usage() -> Option<f64> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let path = format!("{}\\", std::env::var("SystemDrive").ok()?);
        let wide = path.encode_utf16().chain([0]).collect::<Vec<_>>();
        let (mut total, mut free) = (0, 0);
        if unsafe {
            GetDiskFreeSpaceExW(wide.as_ptr(), std::ptr::null_mut(), &mut total, &mut free)
        } != 0
            && total > 0
            && free <= total
        {
            return Some(100. * (total - free) as f64 / total as f64);
        }
    }
    None
}

// Windows may dispatch timer callbacks while an input handler still owns App.
// AsyncWindowContext::update can decline the borrow, including for reads.
fn sampling_enabled(weak: &WeakEntity<Metrics>, cx: &mut AsyncWindowContext) -> Option<bool> {
    cx.update(|_, app| weak.read_with(app, |m, _| m.visible))
        .ok()?
        .ok()
}

fn publish(weak: &WeakEntity<Metrics>, sample: Metrics, cx: &mut AsyncWindowContext) {
    let _ = cx.update(|_, app| {
        weak.update(app, |this, cx| {
            if this.visible {
                *this = sample;
                cx.notify();
            }
        })
    });
}

impl Workspace {
    pub(crate) fn start_metrics(&self, window: &Window, cx: &mut Context<Self>) {
        let weak = self.metrics.downgrade();
        cx.spawn_in(window, async move |_, cx| {
            let mut sampler = None;
            while weak.upgrade().is_some() {
                let Some(enabled) = sampling_enabled(&weak, cx) else {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    continue;
                };
                if enabled {
                    let (next, sample) = cx
                        .background_executor()
                        .spawn(async move {
                            let (
                                mut system,
                                mut networks,
                                last,
                                mut disk,
                                mut refreshed,
                                mut probe,
                            ) = sampler.unwrap_or_else(|| {
                                (
                                    System::new(),
                                    Networks::new_with_refreshed_list(),
                                    None,
                                    None,
                                    None,
                                    temperature::Probe::default(),
                                )
                            });
                            system.refresh_cpu_usage();
                            system.refresh_memory();
                            let now = Instant::now();
                            if refreshed
                                .is_none_or(|t: Instant| t.elapsed() > Duration::from_secs(30))
                            {
                                disk = disk_usage();
                                networks.refresh_list();
                                refreshed = Some(now);
                            }
                            networks.refresh();
                            let elapsed = last
                                .map(|t: Instant| now.duration_since(t).as_secs_f64())
                                .filter(|n| *n >= 0.3 && *n <= 5.);
                            let (down, up) = networks
                                .iter()
                                .filter(|(name, _)| !matches!(name.as_str(), "lo" | "lo0"))
                                .fold((0., 0.), |(a, b), (_, n)| {
                                    (a + n.received() as f64, b + n.transmitted() as f64)
                                });
                            let data = Metrics {
                                visible: true,
                                cpu_percent: elapsed.map(|_| system.global_cpu_usage()),
                                cpu_temperature_c: probe.sample(now),
                                memory_used: Some(system.used_memory()),
                                memory_total: Some(system.total_memory()),
                                disk_percent: disk,
                                download_bps: elapsed.map(|n| down / n),
                                upload_bps: elapsed.map(|n| up / n),
                            };
                            ((system, networks, Some(now), disk, refreshed, probe), data)
                        })
                        .await;
                    sampler = Some(next);
                    publish(&weak, sample, cx);
                } else {
                    sampler = None;
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        })
        .detach();
    }
}
#[cfg(test)]
mod tests {
    use super::{Metrics, publish, sampling_enabled};
    use gpui_kit::{Context, TestAppContext, px, size};

    #[gpui_kit::test]
    fn metrics_skip_reentrant_input_and_resume(cx: &mut TestAppContext) {
        let sample = || Metrics {
            visible: true,
            cpu_percent: Some(17.),
            ..Default::default()
        };
        let mut context = None;
        let mut metrics = None;
        let _window = cx.open_window(size(px(960.), px(600.)), |w, app: &mut Context<Metrics>| {
            context = Some(w.to_async(app));
            metrics = Some(app.weak_entity());
            Metrics {
                visible: true,
                ..Default::default()
            }
        });
        let weak = metrics.unwrap();
        let mut context = context.unwrap();
        cx.update(|app| {
            assert_eq!(sampling_enabled(&weak, &mut context), None);
            publish(&weak, sample(), &mut context);
            assert_eq!(weak.read_with(app, |m, _| m.cpu_percent).unwrap(), None);
        });
        assert_eq!(sampling_enabled(&weak, &mut context), Some(true));
        publish(&weak, sample(), &mut context);
        assert_eq!(weak.read_with(cx, |m, _| m.cpu_percent).unwrap(), Some(17.));
    }
}

fn speed(value: Option<f64>) -> String {
    value.map_or_else(
        || "—".into(),
        |mut n| {
            for unit in ["B/s", "KB/s", "MB/s", "GB/s"] {
                if n < 1000. {
                    return if n < 10. {
                        format!("{n:.1} {unit}")
                    } else {
                        format!("{n:.0} {unit}")
                    };
                }
                n /= 1000.;
            }
            format!("{n:.1} TB/s")
        },
    )
}
impl Render for Metrics {
    fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let compact = w.viewport_size().width < px(940.);
        let percent = |v: Option<f64>| v.map_or_else(|| "—".into(), |v| format!("{v:.0}%"));
        let memory = self
            .memory_used
            .zip(self.memory_total)
            .filter(|(_, n)| *n > 0)
            .map(|(a, b)| 100. * a as f64 / b as f64);
        let item = |label: &'static str, value: String| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(palette::tr(label))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
        };
        div()
            .flex()
            .flex_shrink_0()
            .h(px(31.))
            .items_center()
            .justify_end()
            .gap(px(if compact { 9. } else { 17. }))
            .px_4()
            .border_t_1()
            .border_color(palette::ink(LINE))
            .text_color(palette::ink(MUTED))
            .text_xs()
            .when(!compact, |d| {
                d.child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().size(px(7.)).rounded_full().bg(palette::ink(0x078664)))
                        .child(palette::tr("本机")),
                )
            })
            .child(item("CPU", percent(self.cpu_percent.map(f64::from))))
            .when_some(self.cpu_temperature_c, |d, t| {
                let value = format!("{t:.0} °C");
                if compact {
                    d.child(value)
                } else {
                    d.child(item("CPU 温度", value))
                }
            })
            .child(item("内存", percent(memory)))
            .when(!compact, |d| {
                d.child(item("磁盘", percent(self.disk_percent)))
            })
            .child(div().h(px(14.)).w(px(1.)).bg(palette::ink(LINE)))
            .child(item("↓", speed(self.download_bps)))
            .child(item("↑", speed(self.upload_bps)))
    }
}
