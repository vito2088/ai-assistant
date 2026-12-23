use super::*;
use anyhow::Context as _;
use assistant_protocol::BrowserAction;
use serde_json::{Value, json};

impl Workspace {
    pub(in crate::workspace) fn browser_command(
        &mut self,
        action: BrowserAction,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        use BrowserAction::*;
        let b = &mut self.browser;
        match action {
            Tabs {} => {
                return Ok(
                    json!({"active":b.tab().id,"tabs":b.tabs.iter().map(|t|json!({
                "id":t.id,"title":t.title,"url":t.url,"loading":t.loading
            })).collect::<Vec<_>>() }),
                );
            }
            NewTab {} => b.add_tab(w, cx),
            Select { id } | Close { id } => {
                let i = b
                    .tabs
                    .iter()
                    .position(|t| t.id == id)
                    .context("没有此标签页")?;
                if matches!(action, Close { .. }) {
                    b.close(i, w, cx);
                } else {
                    b.select(i, w, cx);
                }
            }
            Open { address } => {
                let url = target(&address, b.prefs.engine)?;
                b.open(url, w, cx);
                ensure!(b.status.is_empty(), "{}", b.status);
            }
            Back {} | Forward {} | Reload {} => {
                let view = b.tab().view.as_ref().context("请先打开网页")?;
                match action {
                    Back {} => view.go_back()?,
                    Forward {} => view.go_forward()?,
                    _ => view.reload()?,
                }
                b.invalidate();
            }
            Home {} => b.open(b.prefs.home.clone(), w, cx),
            Bookmarks {} => return Ok(json!(b.prefs.bookmarks)),
            ToggleBookmark {} => {
                let tab = b.tab();
                let link = Link {
                    label: tab.title.clone(),
                    url: tab.url.clone(),
                };
                ensure!(allowed(&link.url), "请先打开网页");
                if let Some(i) = b.prefs.bookmarks.iter().position(|l| l.url == link.url) {
                    b.prefs.bookmarks.remove(i);
                } else {
                    b.prefs.bookmarks.push(link);
                }
                self.store
                    .set_preference("browser", &serde_json::to_string(&b.prefs)?)?;
            }
            Settings {} => {
                b.hide();
                b.invalidate();
                b.panel = if b.panel == Panel::Settings {
                    Panel::None
                } else {
                    Panel::Settings
                };
            }
            Preferences {} => return Ok(json!(b.prefs)),
            Configure {
                vertical,
                compact,
                hide_bookmarks,
                engine,
                home,
            } => {
                let mut p = b.prefs.clone();
                p.vertical = vertical.unwrap_or(p.vertical);
                p.compact = compact.unwrap_or(p.compact);
                p.hide_bookmarks = hide_bookmarks.unwrap_or(p.hide_bookmarks);
                p.engine = engine.unwrap_or(p.engine);
                ensure!(p.engine < ENGINES.len(), "未知搜索引擎");
                if let Some(ref input) = home {
                    p.home = if input.trim().is_empty() {
                        String::new()
                    } else {
                        target(input, p.engine)?
                    };
                }
                self.store
                    .set_preference("browser", &serde_json::to_string(&p)?)?;
                if home.is_some() {
                    b.home
                        .update(cx, |s, cx| s.set_value(p.home.clone(), w, cx));
                }
                b.prefs = p;
            }
            Read {} => {
                ensure!(!b.tab().loading, "页面正在加载，请等待 loading 为 false");
                ensure!(b.tab().view.is_some(), "请先打开网页");
                b.capture();
            }
            Snapshot { revision }
            | ClipNote { revision }
            | ProposeLink { revision, .. }
            | ProposeScroll { revision, .. } => {
                ensure!(revision == b.epoch, "读取结果已过期，请重新读取");
                if matches!(action, Snapshot { .. }) && b.snapshot.is_none() {
                    return Ok(json!({"ready":false,"status":b.status}));
                }
                let page = b.snapshot.as_ref().context("请先读取页面")?;
                ensure!(
                    b.tab().view.as_ref().and_then(|v| v.url().ok()).as_ref() == Some(&page.url),
                    "页面已变化"
                );
                if matches!(action, ClipNote { .. }) {
                    let (note, clipped) = page.excerpt()?;
                    self.store.save(assistant_core::Kind::Note, None, &note)?;
                    self.notes = self.store.list(assistant_core::Kind::Note)?;
                    b.status = if clipped {
                        "已保存到笔记，长文已截取前 2000 字"
                    } else {
                        "已保存到笔记"
                    }
                    .into();
                    cx.notify();
                    return Ok(json!({"saved":true,"truncated":clipped}));
                }
                b.plan = Some(match action {
                    ProposeLink { index, .. } => {
                        ensure!((1..=page.links.len()).contains(&index), "链接编号超出范围");
                        Plan::Open { index }
                    }
                    ProposeScroll { down: true, .. } => Plan::Down {},
                    ProposeScroll { down: false, .. } => Plan::Up {},
                    _ => return Ok(json!({"ready":true,"page":page})),
                });
                b.status = "等待你确认操作".into();
            }
        }
        cx.notify();
        Ok(json!({"tab":b.tab().id,"revision":b.epoch,"pending_confirmation":b.plan.is_some()}))
    }
}
