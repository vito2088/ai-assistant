use super::*;

#[derive(Default)]
pub(super) struct Popup {
    current: Option<(i64, String)>,
    generation: u64,
    window: Option<AnyWindowHandle>,
    failed: bool,
}

impl Popup {
    pub(super) fn close(&mut self, cx: &mut App) {
        self.generation = self.generation.wrapping_add(1);
        self.current = None;
        self.failed = false;
        if let Some(window) = self.window.take() {
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, w, _| w.remove_window());
            });
        }
    }
}

impl Workspace {
    pub(super) fn sync_popup(&mut self, now: i64, cx: &mut Context<Self>) {
        let next = self.alerts.items.iter().find(|r| r.screen && r.due(now));
        let popup = &mut self.alerts.popup;
        let next = next.map(|r| (r.id, r.text.clone()));
        if popup.current == next {
            return;
        }
        popup.close(cx);
        let Some((id, text)) = next else {
            return;
        };
        popup.current = Some((id, text.clone()));
        let generation = popup.generation;
        let Some(display) = cx.primary_display() else {
            popup.failed = true;
            return;
        };
        let screen = display.bounds();
        let width = (screen.size.width - px(24.)).min(px(584.));
        let bounds = Bounds::new(
            point(
                screen.origin.x + (screen.size.width - width) / 2.,
                screen.origin.y + px(100.),
            ),
            size(width, px(60.)),
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id: Some(display.id()),
            kind: WindowKind::PopUp,
            focus: false,
            is_resizable: false,
            is_minimizable: false,
            titlebar: None,
            ..Default::default()
        };
        let owner = cx.weak_entity();
        let temporary = self.store.is_temporary();
        let open = gpui_kit::open_window(options, cx, move |w, cx| {
            w.set_window_title(if temporary {
                "到时提醒 · 临时预览"
            } else {
                "到时提醒"
            });
            #[cfg(windows)]
            animate_in(w, cx);
            let focus = cx.focus_handle();
            focus.focus(w, cx);
            // Keep Alt+F4 consistent with Escape, without reacting to programmatic removal.
            let close_owner = owner.clone();
            w.on_window_should_close(cx, move |_, cx| {
                complete(&close_owner, id, None, cx);
                false
            });
            cx.new(|_| Banner {
                owner,
                id,
                text,
                focus,
            })
        });
        cx.spawn(async move |weak, cx| {
            let window = open.await.ok().map(|(handle, _)| handle);
            let accepted = weak
                .update(cx, |this, cx| {
                    let popup = &mut this.alerts.popup;
                    if popup.generation != generation {
                        return false;
                    }
                    popup.window = window;
                    popup.failed = window.is_none();
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !accepted && let Some(handle) = window {
                let _ = handle.update(cx, |_, w, _| w.remove_window());
            }
        })
        .detach();
    }

    pub(in crate::workspace) fn alert_banner(&self, cx: &mut Context<Self>) -> Div {
        let popup = &self.alerts.popup;
        if !popup.failed {
            return div();
        }
        let Some((id, text)) = &popup.current else {
            return div();
        };
        let id = *id;
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .bg(palette::ink(0xfff4df))
            .text_sm()
            .child(div().flex_1().min_w_0().truncate().child(text.clone()))
            .child(snooze_actions(id, cx))
            .child(
                action("知道了", ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                    this.invoke(Command::AcknowledgeReminder { id }, w, cx)
                })),
            )
    }
}

struct Banner {
    owner: WeakEntity<Workspace>,
    id: i64,
    text: String,
    focus: FocusHandle,
}

fn complete(owner: &WeakEntity<Workspace>, id: i64, snooze: Option<u32>, cx: &mut App) {
    let _ = owner.update(cx, |this, cx| {
        let result = if let Some(minutes) = snooze {
            this.store.snooze_reminder(id, minutes)
        } else {
            this.store.acknowledge_reminder(id)
        };
        if let Err(e) = result.and_then(|_| this.refresh_alerts(cx)) {
            this.error = Some(e.to_string());
            cx.notify();
        }
    });
}

impl Render for Banner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let full = self.text.clone();
        div()
            .id("reminder-banner")
            .size_full()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .bg(palette::surface())
            .text_color(palette::ink(INK))
            .border_1()
            .border_color(palette::ink(LINE))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    complete(&this.owner, this.id, None, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .text_color(palette::ink(ACCENT))
                    .child(Icon::new(Glyph::AlarmClock)),
            )
            .child(
                div()
                    .id("banner-message")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.text.clone())
                    .tooltip(move |w, cx| {
                        component::tooltip::Tooltip::new(full.clone()).build(w, cx)
                    }),
            )
            .children(SNOOZE_OPTIONS.map(|(minutes, label)| {
                action(label, ACCENT).on_click(cx.listener(move |this, _, _, cx| {
                    complete(&this.owner, this.id, Some(minutes), cx)
                }))
            }))
            .child(
                primary("知道了").on_click(
                    cx.listener(|this, _, _, cx| complete(&this.owner, this.id, None, cx)),
                ),
            )
    }
}

#[cfg(windows)]
fn animate_in(w: &mut Window, cx: &mut App) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        UI::WindowsAndMessaging::*,
    };
    fn move_to(w: &Window, t: f32) {
        let Ok(handle) = HasWindowHandle::window_handle(w) else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        let hwnd = handle.hwnd.get() as HWND;
        let mut rect = RECT::default();
        unsafe {
            if GetWindowRect(hwnd, &mut rect) == 0 {
                return;
            }
            let y = ((100. - 170. * (1. - t).powi(3)) * w.scale_factor()).round() as i32;
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                rect.left,
                y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE,
            );
        }
    }
    let mut enabled = 0i32;
    if unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            std::ptr::from_mut(&mut enabled).cast(),
            0,
        )
    } == 0
        || enabled == 0
    {
        move_to(w, 1.);
        return;
    }
    move_to(w, 0.);
    w.spawn(cx, async move |cx| {
        let start = std::time::Instant::now();
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(16))
                .await;
            let t = (start.elapsed().as_secs_f32() / 0.24).min(1.);
            if cx.update(|w, _| move_to(w, t)).is_err() || t >= 1. {
                break;
            }
        }
    })
    .detach();
}
