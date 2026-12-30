use super::*;
use serde::Serialize;
use std::borrow::Cow;
use webview::http::Response;
pub(crate) fn mime(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "m4a" => "audio/mp4",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "mkv" => "video/x-matroska",
        _ => return None,
    })
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Status {
    pub ready: bool,
    pub playing: bool,
    pub failed: bool,
    pub duration: f64,
    pub position: f64,
}
#[derive(Deserialize)]
#[serde(
    tag = "action",
    content = "payload",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Message {
    Status(Status),
    Close {},
}

pub(crate) struct Player {
    pub view: Rc<WebView>,
    bridge: Bridge,
    pub status: Status,
    pub video: bool,
}
fn range(value: &str, len: usize) -> Option<std::ops::Range<usize>> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    let (a, b) = if start.is_empty() {
        (len.saturating_sub(end.parse().ok()?), len)
    } else {
        (
            start.parse().ok()?,
            if end.is_empty() {
                len
            } else {
                end.parse::<usize>().ok()?.saturating_add(1).min(len)
            },
        )
    };
    (a < b).then_some(a..b)
}
fn stream(
    data: &[u8],
    mime: &str,
    requested: Option<&str>,
    head: bool,
) -> Response<Cow<'static, [u8]>> {
    let len = data.len();
    let mut reply = Response::builder()
        .header("Content-Type", mime)
        .header("Accept-Ranges", "bytes")
        .header("Cache-Control", "no-store")
        .header("X-Content-Type-Options", "nosniff");
    let part = if let Some(value) = requested {
        let Some(r) = range(value, len) else {
            return reply
                .status(416)
                .header("Content-Range", format!("bytes */{len}"))
                .body(Cow::Owned(vec![]))
                .unwrap();
        };
        reply = reply.status(206).header(
            "Content-Range",
            format!("bytes {}-{}/{len}", r.start, r.end - 1),
        );
        &data[r]
    } else {
        data
    };
    reply
        .header("Content-Length", part.len())
        .body(Cow::Owned(if head { vec![] } else { part.to_vec() }))
        .unwrap()
}
impl Player {
    pub fn create(
        w: &Window,
        mime: &'static str,
        bytes: Vec<u8>,
    ) -> Result<(Self, async_channel::Receiver<String>)> {
        let session = format!("player-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let video = mime.starts_with("video/");
        let html = include_str!(concat!(env!("OUT_DIR"), "/media.html"))
            .replace("__ASSISTANT_VIEW_ID__", &session)
            .replace("__MEDIA_KIND__", if video { "video" } else { "audio" });
        let url = "localmedia://localhost/index.html";
        let origin = if cfg!(windows) {
            "http://localmedia.localhost/index.html"
        } else {
            url
        };
        let (tx, rx) = async_channel::bounded(32);
        let view = WebViewBuilder::new()
            .with_visible(false)
            .with_focused(false)
            .with_incognito(true)
            .with_devtools(false)
            .with_autoplay(true)
            .with_custom_protocol("localmedia".into(), move |_, req| {
                if matches!(req.method().as_str(), "GET" | "HEAD") {
                    match req.uri().to_string().as_str() {
                        "localmedia://localhost/index.html" => {
                            return Response::builder()
                                .header("Content-Type", "text/html; charset=utf-8")
                                .header("Cache-Control", "no-store")
                                .body(Cow::Owned(html.as_bytes().to_vec()))
                                .unwrap();
                        }
                        "localmedia://localhost/stream" => {
                            return stream(
                                &bytes,
                                mime,
                                req.headers().get("range").and_then(|v| v.to_str().ok()),
                                req.method() == "HEAD",
                            );
                        }
                        _ => (),
                    }
                }
                Response::builder()
                    .status(404)
                    .body(Cow::Owned(vec![]))
                    .unwrap()
            })
            .with_url(url)
            .with_navigation_handler(move |u| u == url || u == origin)
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |req| {
                if req.uri().to_string() == origin && req.body().len() < 1024 {
                    let _ = tx.try_send(req.into_body());
                }
            })
            .build_as_child(w)?;
        Ok((
            Self {
                view: Rc::new(view),
                bridge: Bridge::new(session),
                status: Status::default(),
                video,
            },
            rx,
        ))
    }
    pub fn receive(&mut self, body: &str) -> Result<bool> {
        let msg = self
            .bridge
            .receive::<Message>(body)
            .map_err(|_| anyhow::anyhow!("播放状态无效"))?;
        let close = matches!(msg.action, Message::Close {});
        if let Message::Status(ref s) = msg.action {
            self.status = Status {
                ready: s.ready,
                failed: s.failed,
                playing: s.playing,
                position: s.position,
                duration: s.duration,
            };
        }
        self.view.evaluate_script(&msg.success(())?)?;
        Ok(close)
    }
    pub fn control(&mut self, playing: Option<bool>, position: Option<f64>) -> Result<()> {
        ensure!(self.status.ready, "媒体尚未就绪");
        ensure!(playing.is_some() || position.is_some(), "请选择播放操作");
        if let Some(t) = position {
            ensure!(
                t.is_finite() && (0.0..=self.status.duration).contains(&t),
                "播放位置超出范围"
            );
        }
        self.view.evaluate_script(
            &self
                .bridge
                .event("control", json!({"playing":playing,"position":position}))?,
        )?;
        Ok(())
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.view.set_visible(false);
        let _ = self
            .view
            .evaluate_script("document.querySelector('audio,video')?.pause()");
    }
}
#[cfg(test)]
mod tests {
    use super::stream;
    #[test]
    fn media_ranges() {
        let get = |r| stream(b"abcdef", "audio/wav", Some(r), false);
        assert_eq!(get("bytes=1-3").body().as_ref(), b"bcd");
        assert_eq!(get("bytes=3-").status(), 206);
        assert_eq!(get("bytes=-2").body().as_ref(), b"ef");
        assert_eq!(get("bytes=6-").status(), 416);
        assert_eq!(get("bytes=3-2").status(), 416);
    }
}
