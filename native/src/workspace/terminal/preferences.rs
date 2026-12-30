use super::*;
use serde::{Deserialize, Serialize};

const KEY: &str = "terminal_display_v1";
const ROWS: [usize; 5] = [500, 1000, 3000, 5000, 10000];

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Display {
    pub font_size: u8,
    pub scrollback: usize,
}
impl Display {
    fn valid(&self) -> bool {
        (10..=24).contains(&self.font_size) && (500..=10000).contains(&self.scrollback)
    }
    pub fn load(store: &Store) -> Self {
        store
            .preference(KEY)
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .filter(Self::valid)
            .unwrap_or(Self {
                font_size: 13,
                scrollback: 3000,
            })
    }
    pub fn line_height(self) -> f32 {
        (self.font_size as f32 * 1.4).round()
    }
}

impl Workspace {
    pub(in crate::workspace) fn set_terminal_display(
        &mut self,
        font_size: u8,
        scrollback: usize,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let display = Display {
            font_size,
            scrollback,
        };
        anyhow::ensure!(
            display.valid(),
            "字号范围为 10–24 px，回滚范围为 500–10000 行"
        );
        self.store
            .set_preference(KEY, &serde_json::to_string(&display)?)?;
        self.terminals.display = display;
        for tab in &mut self.terminals.tabs {
            tab.mouse.clear();
            if tab.screen.screen().scrollback() > scrollback {
                tab.screen.screen_mut().set_scrollback(scrollback);
            }
        }
        cx.notify();
        Ok(())
    }
    pub(super) fn terminal_display_options(&self, cx: &mut Context<Self>) -> Div {
        let Display {
            font_size,
            scrollback,
        } = self.terminals.display;
        let next = ROWS
            .into_iter()
            .find(|&rows| rows > scrollback)
            .unwrap_or(ROWS[0]);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .text_xs()
            .child(format!("字号 {font_size} px"))
            .children(
                [
                    ("减小", font_size.saturating_sub(1).max(10)),
                    ("增大", (font_size + 1).min(24)),
                ]
                .map(|(label, size)| {
                    action(label, if size == font_size { MUTED } else { ACCENT }).on_click(
                        cx.listener(move |this, _, w, cx| {
                            this.invoke(
                                Command::SetTerminalDisplay {
                                    font_size: size,
                                    scrollback,
                                },
                                w,
                                cx,
                            )
                        }),
                    )
                }),
            )
            .child(format!("回滚 {scrollback} 行"))
            .child(
                action("切换行数", ACCENT).on_click(cx.listener(move |this, _, w, cx| {
                    this.invoke(
                        Command::SetTerminalDisplay {
                            font_size,
                            scrollback: next,
                        },
                        w,
                        cx,
                    )
                })),
            )
            .child(
                div()
                    .text_color(palette::ink(MUTED))
                    .child("新会话按设定分配历史容量"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Display, KEY, Store};
    #[test]
    fn display_fallback_and_limits() -> anyhow::Result<()> {
        let db = Store::temporary()?;
        db.set_preference(KEY, r#"{"font_size":24,"scrollback":10000}"#)?;
        assert_eq!(Display::load(&db).font_size, 24);
        db.set_preference(KEY, r#"{"font_size":10,"scrollback":1}"#)?;
        let d = Display::load(&db);
        assert_eq!((d.font_size, d.scrollback), (13, 3000));
        assert_eq!(d.line_height(), 18.);
        Ok(())
    }
}
