pub(crate) mod media;
use crate::services::documents::Document;
use anyhow::{Result, ensure};
use assistant_web_bridge::Bridge;
use gpui_kit::Window;
use serde::Deserialize;
use serde_json::json;
use std::{
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use webview::{NewWindowResponse, WebView, WebViewBuilder};

const DRAWING: &str = include_str!(concat!(env!("OUT_DIR"), "/drawing.html"));
const MARKDOWN: &str = include_str!(concat!(env!("OUT_DIR"), "/markdown.html"));
const EDITOR: &str = include_str!(concat!(env!("OUT_DIR"), "/editor.html"));
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shortcut {
    NewSheet,
    SaveAs,
    Save,
    Reload,
    Close,
    Next,
    Previous,
    #[serde(skip)]
    FinishClose,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    content = "payload",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Action {
    Ready {},
    Mounted {},
    Png {
        rev: u64,
        first: bool,
        last: bool,
        data: String,
    },
    Notice {
        message: String,
    },
    EditorTools {
        wrap: bool,
        search: bool,
    },
    Cursor {
        line: u32,
        column: u32,
        lines: u32,
    },
    Shortcut {
        key: Shortcut,
    },
    SaveAck {
        ticket: u64,
        dirty: bool,
    },
    Changed {
        dirty: bool,
    },
    Oversized {
        ticket: u64,
    },
    ReloadPart {
        ticket: u64,
        offset: usize,
    },
    ReloadDone {
        ticket: u64,
        applied: bool,
    },
    ReadPart {
        offset: usize,
    },
    Snapshot {
        offset: usize,
        last: bool,
        ticket: u64,
        text: String,
    },
}

pub struct Panel {
    pub id: u64,
    buffer: Vec<u8>,
    pub export: Option<(u64, Vec<u8>)>,
    pub view: Rc<WebView>,
    pub doc: Document,
    pub dirty: bool,
    pub confirm: bool,
    pub confirm_reload: bool,
    pub reloading: bool,
    pub reload_result: Option<bool>,
    candidate: Option<Document>,
    pub shortcut: Option<Shortcut>,
    save_as: Option<std::path::PathBuf>,
    pub wrap: bool,
    pub search: bool,
    pub cursor: (u32, u32, u32),
    awaiting_ack: bool,
    pub mounted: bool,
    pub saving: bool,
    pub status: String,
    pub back: assistant_protocol::Page,
    ticket: u64,
    bridge: Bridge,
}

impl Panel {
    pub fn create(
        doc: Document,
        back: assistant_protocol::Page,
        w: &Window,
    ) -> Result<(Self, async_channel::Receiver<String>)> {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let session = format!("panel-{id}");
        let html = if doc.drawing {
            DRAWING
        } else if doc.path.is_some() {
            EDITOR
        } else {
            MARKDOWN
        };
        let (tx, rx) = async_channel::bounded(32);
        let bytes = html.replace("__ASSISTANT_VIEW_ID__", &session).into_bytes();
        let url = "localpanel://localhost/index.html";
        let source = if cfg!(windows) {
            "http://localpanel.localhost/index.html"
        } else {
            url
        };
        let view = WebViewBuilder::new()
            .with_visible(false)
            .with_focused(false)
            .with_custom_protocol("localpanel".into(), move |_, req| {
                if req.uri().to_string() == url {
                    webview::http::Response::builder()
                        .header("Content-Type", "text/html; charset=utf-8")
                        .header("Cache-Control", "no-store")
                        .body(std::borrow::Cow::Owned(bytes.clone()))
                        .unwrap()
                } else {
                    webview::http::Response::builder()
                        .status(404)
                        .body(std::borrow::Cow::Owned(Vec::new()))
                        .unwrap()
                }
            })
            .with_url(url)
            .with_incognito(true)
            .with_devtools(false)
            .with_navigation_handler(move |u| u == url || u == source)
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |req| {
                if req.uri().to_string() == source
                    && req.body().len() <= assistant_web_bridge::MAX_BYTES
                {
                    let _ = tx.try_send(req.into_body());
                }
            })
            .build_as_child(w)?;
        Ok((
            Self {
                id,
                buffer: vec![],
                export: None,
                view: Rc::new(view),
                doc,
                dirty: false,
                confirm: false,
                confirm_reload: false,
                reloading: false,
                reload_result: None,
                candidate: None,
                shortcut: None,
                save_as: None,
                wrap: false,
                search: false,
                cursor: (0, 0, 0),
                awaiting_ack: false,
                mounted: false,
                saving: false,
                status: "正在加载…".into(),
                back,
                ticket: 0,
                bridge: Bridge::new(session),
            },
            rx,
        ))
    }

    pub fn request_save(&mut self) -> Result<u64> {
        self.request_save_to(None)
    }
    pub fn request_save_to(&mut self, target: Option<std::path::PathBuf>) -> Result<u64> {
        ensure!(
            self.doc.path.is_some() && self.mounted && !self.saving && !self.reloading,
            "文档尚未就绪"
        );
        self.buffer.clear();
        self.awaiting_ack = false;
        self.ticket += 1;
        self.view
            .evaluate_script(&self.bridge.event("save", self.ticket)?)?;
        self.save_as = target;
        self.saving = true;
        self.status = "正在保存…".into();
        Ok(self.ticket)
    }

    pub fn appearance(&mut self) -> Result<()> {
        self.view.evaluate_script(
            &self
                .bridge
                .event("appearance", crate::workspace::appearance::state())?,
        )?;
        Ok(())
    }
    pub fn exported(&mut self, rev: u64) -> Result<()> {
        self.view
            .evaluate_script(&self.bridge.event("exported", rev)?)?;
        Ok(())
    }
    pub fn editor_tool(&mut self, op: &'static str, enabled: bool) -> Result<()> {
        ensure!(
            self.doc.path.is_some() && self.mounted && !self.confirm && !self.reloading,
            "请先打开可编辑的文本文件"
        );
        self.view.focus()?;
        self.view
            .evaluate_script(&self.bridge.event(op, enabled)?)?;
        Ok(())
    }
    pub fn go_to_line(&mut self, line: u32) -> Result<()> {
        ensure!(
            self.mounted
                && self.doc.path.is_some()
                && !self.confirm
                && (1..=self.cursor.2).contains(&line),
            "请在已就绪的文本中指定有效行号"
        );
        self.view
            .evaluate_script(&self.bridge.event("go_to_line", line)?)?;
        Ok(())
    }
    pub fn expire_save(&mut self, ticket: u64) {
        if self.saving && self.ticket == ticket {
            self.saving = false;
            self.dirty = true;
            self.status = "保存超时，请重试".into();
        }
    }

    pub fn start_reload(&mut self, discard: bool) -> Result<u64> {
        ensure!(
            self.mounted
                && self.doc.path.is_some()
                && !self.saving
                && !self.reloading
                && (!self.dirty || discard),
            "当前文档无法重新读取"
        );
        self.ticket += 1;
        self.view.evaluate_script(&self.bridge.event(
            "watch_reload",
            json!({"ticket":self.ticket,"discard":discard}),
        )?)?;
        self.reloading = true;
        self.reload_result = None;
        self.status = "正在重新读取…".into();
        Ok(self.ticket)
    }
    pub fn stage_reload(&mut self, ticket: u64, result: Result<Document>) {
        if !self.reloading || ticket != self.ticket {
            return;
        }
        let result = result.and_then(|doc| {
            ensure!(doc.path == self.doc.path, "文档已切换");
            self.candidate = Some(doc);
            self.view
                .evaluate_script(&self.bridge.event("reload", ticket)?)?;
            Ok(())
        });
        if let Err(e) = result {
            self.abort_reload(ticket, format!("读取失败 · {e}"));
        }
    }
    pub fn expire_reload(&mut self, ticket: u64) {
        // Once handed to the page, each part has its own bridge timeout. Don't
        // invalidate the document between a successful swap and its acknowledgement.
        if self.candidate.is_none() {
            self.abort_reload(ticket, "读取超时，已保留当前内容".into());
        }
    }
    fn abort_reload(&mut self, ticket: u64, message: String) {
        if self.reloading && ticket == self.ticket {
            if let Ok(event) = self.bridge.event("cancel_reload", ticket) {
                let _ = self.view.evaluate_script(&event);
            }
            self.candidate = None;
            self.reloading = false;
            self.reload_result = Some(false);
            self.status = message;
        }
    }
    fn read_part(doc: &Document, offset: usize) -> Result<serde_json::Value> {
        let text = &doc.text;
        ensure!(text.is_char_boundary(offset), "无效的读取位置");
        let end = text.floor_char_boundary((offset + 128 * 1024).min(text.len()));
        Ok(
            json!({"name":doc.name,"grid":doc.grid_ext(),"text":&text[offset..end],"next":(end<text.len()).then_some(end)}),
        )
    }
    pub fn receive(&mut self, body: &str) -> Result<()> {
        let Ok(req) = self.bridge.receive::<Action>(body) else {
            return Ok(());
        };
        let result = match &req.action {
            Action::Ready {} if self.doc.path.is_some() => Self::read_part(&self.doc, 0)?,
            Action::ReadPart { offset } if self.doc.path.is_some() => {
                Self::read_part(&self.doc, *offset)?
            }
            Action::ReloadPart { ticket, offset }
                if self.reloading && *ticket == self.ticket && self.candidate.is_some() =>
            {
                Self::read_part(self.candidate.as_ref().unwrap(), *offset)?
            }
            Action::ReloadDone { ticket, applied }
                if self.reloading && *ticket == self.ticket && self.candidate.is_some() =>
            {
                let doc = self.candidate.take().unwrap();
                self.reloading = false;
                self.reload_result = Some(*applied);
                if *applied {
                    self.doc = doc;
                    self.dirty = false;
                    self.status = "已重新读取".into();
                } else {
                    self.status = "读取中断，已保留当前内容".into();
                }
                json!(null)
            }
            Action::Ready {} => json!({"name":self.doc.name,"text":self.doc.text}),
            Action::Mounted {} => {
                self.mounted = true;
                self.appearance()?;
                self.status = if self.doc.drawing {
                    "画布 1280 × 800"
                } else if self.doc.path.is_some() {
                    "已保存"
                } else {
                    "只读预览"
                }
                .into();
                json!(null)
            }
            Action::Notice { message } if self.doc.drawing => {
                self.status = message.chars().take(80).collect();
                json!(null)
            }
            Action::Png {
                rev,
                first,
                last,
                data,
            } if self.doc.drawing && !self.saving => {
                use base64::Engine;
                if *first {
                    self.buffer.clear()
                }
                ensure!(
                    self.buffer.len() + data.len() <= 6 * 1024 * 1024,
                    "PNG 过大"
                );
                base64::engine::general_purpose::STANDARD.decode_vec(data, &mut self.buffer)?;
                if *last {
                    let reader = ::image::ImageReader::with_format(
                        std::io::Cursor::new(&self.buffer),
                        ::image::ImageFormat::Png,
                    );
                    ensure!(reader.into_dimensions()? == (1280, 800), "画布无效");
                    self.saving = true;
                    self.export = Some((*rev, std::mem::take(&mut self.buffer)));
                }
                json!(null)
            }
            Action::EditorTools { wrap, search } if self.doc.path.is_some() => {
                self.wrap = *wrap;
                self.search = *search;
                json!(null)
            }
            Action::Cursor {
                line,
                column,
                lines,
            } if self.doc.path.is_some() && *column > 0 && *line > 0 && line <= lines => {
                self.cursor = (*line, *column, *lines);
                json!(null)
            }
            Action::Shortcut { key }
                if self.doc.path.is_some() && self.mounted && !self.confirm =>
            {
                self.shortcut = Some(*key);
                json!(null)
            }
            Action::SaveAck { ticket, dirty }
                if self.saving && self.awaiting_ack && *ticket == self.ticket =>
            {
                self.saving = false;
                self.awaiting_ack = false;
                self.dirty = *dirty;
                self.status = if *dirty { "未保存" } else { "已保存" }.into();
                if self.confirm && !self.dirty {
                    self.shortcut = Some(Shortcut::FinishClose);
                }
                json!(null)
            }
            Action::Changed { dirty } if self.doc.path.is_some() || self.doc.drawing => {
                self.dirty = *dirty;
                if !self.saving {
                    self.status = if *dirty { "未保存" } else { "已保存" }.into();
                }
                json!(null)
            }
            Action::Oversized { ticket }
                if self.saving && !self.awaiting_ack && *ticket == self.ticket =>
            {
                self.saving = false;
                self.dirty = true;
                self.status = "文本超出传输限制".into();
                json!(null)
            }
            Action::Snapshot {
                ticket,
                text,
                offset,
                last,
            } if self.doc.path.is_some()
                && self.saving
                && !self.awaiting_ack
                && *ticket == self.ticket =>
            {
                if *offset != self.buffer.len()
                    || self.buffer.len() + text.len() > 16 * 1024 * 1024
                    || (!last && text.is_empty())
                {
                    self.buffer.clear();
                    self.saving = false;
                    self.dirty = true;
                    self.status = "保存分块乱序或超出限制".into();
                    self.view
                        .evaluate_script(&req.error("invalid_chunk", &self.status)?)?;
                    return Ok(());
                }
                self.buffer.extend_from_slice(text.as_bytes());
                if !last {
                    self.view.evaluate_script(&req.success(json!(null))?)?;
                    return Ok(());
                }
                let text = String::from_utf8(std::mem::take(&mut self.buffer))?;
                let result = match self.save_as.take() {
                    Some(path) => self.doc.save_sheet_as(path, text),
                    None => self.doc.save(text),
                };
                if let Err(e) = result {
                    self.saving = false;
                    self.dirty = true;
                    self.status = e.to_string();
                    self.view
                        .evaluate_script(&req.error("save_failed", &self.status)?)?;
                    return Ok(());
                }
                self.awaiting_ack = true;
                self.view
                    .evaluate_script(&self.bridge.event("saved", self.ticket)?)?;
                json!(null)
            }
            _ => {
                self.view
                    .evaluate_script(&req.error("denied", "未授权的操作")?)?;
                return Ok(());
            }
        };
        self.view.evaluate_script(&req.success(result)?)?;
        Ok(())
    }
}
