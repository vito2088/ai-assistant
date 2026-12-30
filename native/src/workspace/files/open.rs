use super::{Document, Workspace, office};
use gpui_kit::{Context, Window};
use std::path::{Path, PathBuf};

enum Target {
    Preview,
    Editor(Document),
    System,
}

// Only explicit actions in the file manager may launch another application.
// Editor navigation, imports and automation continue to use open_file.
fn target(path: &Path) -> anyhow::Result<Target> {
    let meta = path.symlink_metadata()?;
    anyhow::ensure!(meta.is_file(), "请选择普通文件");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if office::supported(path) || super::is_picture(path) {
        return Ok(Target::Preview);
    }
    match ext.as_str() {
        "exe" | "com" | "msi" | "msix" | "lnk" | "url" | "appref-ms" | "doc" | "ppt" | "pptx"
        | "pptm" | "pps" | "ppsx" | "rtf" | "odp" | "wps" | "epub" | "zip" | "rar" | "7z"
        | "tar" | "gz" | "xz" | "bz2" | "tgz" | "zst" | "iso" => return Ok(Target::System),
        // A failed decode must never turn a script into a request to execute it.
        "bat" | "cmd" | "ps1" | "psm1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "wsh" | "hta"
        | "reg" | "py" | "pyw" | "sh" | "rb" | "pl" | "php" => {
            return Document::open(path.to_owned()).map(Target::Editor);
        }
        _ => {}
    }
    // Preserve extensionless text (README, LICENSE) and custom text formats.
    match Document::open(path.to_owned()) {
        Ok(doc) => Ok(Target::Editor(doc)),
        Err(e) if e.is::<std::io::Error>() => Err(e),
        Err(_) => Ok(Target::System),
    }
}

impl Workspace {
    pub(super) fn system_open(&mut self, path: PathBuf, choose: bool, cx: &mut Context<Self>) {
        self.error = None;
        cx.notify();
        #[cfg(not(windows))]
        cx.open_with_system(&path);
        #[cfg(windows)]
        {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let generation = self.files.generation;
            let (tx, rx) = async_channel::bounded(1);
            // Use a dedicated STA so the picker never blocks the UI or a pooled MTA.
            if let Err(e) = std::thread::Builder::new().spawn(move || {
                let _ = tx.send_blocking(crate::services::file_open::open(&path, choose));
            }) {
                self.error = Some(e.to_string());
                return;
            }
            cx.spawn(async move |weak, cx| {
                if let Ok(Err(error)) = rx.recv().await {
                    let _ = weak.update(cx, |this, cx| {
                        if this.files.generation == generation {
                            this.error = Some(format!("无法打开「{name}」· {error}"));
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        }
    }

    pub(super) fn open_entry(
        &mut self,
        path: PathBuf,
        folder: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if folder {
            self.browse(path, w, cx);
            return;
        }
        if self
            .panels
            .iter()
            .any(|p| p.doc.path.as_ref() == Some(&path))
        {
            self.open_file(path, w, cx);
            return;
        }
        self.error = None;
        match target(&path) {
            Ok(Target::Preview) => self.open_file(path, w, cx),
            Ok(Target::Editor(doc)) => {
                self.files.preview_request += 1;
                self.show_doc(doc, w, cx);
            }
            Ok(Target::System) => {
                self.files.preview_request += 1;
                self.system_open(path, false, cx);
            }
            Err(error) => {
                self.error = Some(error.to_string());
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Target, target};
    use crate::{Store, Workspace};
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size, test::TestWindowExt};

    #[gpui_kit::test]
    fn broken_picture_offers_system_open_and_returns_to_list(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("损坏的图片.png");
        std::fs::write(&path, b"not a png").unwrap();
        std::fs::write(dir.path().join("损坏的图片2.png"), b"broken").unwrap();
        cx.update(gpui_kit::init);
        let mut workspace = None;
        let handle = cx.open_window(size(px(980.), px(720.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
            view.update(cx, |this, cx| this.browse(dir.path().to_owned(), w, cx));
            workspace = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = workspace.unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.double_click(("file", 0usize), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            let preview = view.read(cx).files.photo.as_ref().unwrap();
            assert_eq!(preview.state()["failed"], true);
            assert!(w.try_find("用系统应用打开").is_some());
            w.dispatch_keystroke(gpui_kit::Keystroke::parse("right").unwrap(), cx);
            assert_eq!(view.read(cx).files.photo.as_ref().unwrap().state()["index"], 1);
            w.dispatch_keystroke(gpui_kit::Keystroke::parse("escape").unwrap(), cx);
            w.render_frame(cx);
            assert!(w.try_find(("file", 0usize)).is_some());
        })
        .unwrap();
    }

    #[test]
    fn file_manager_routes_without_launching_programs() {
        let dir = tempfile::tempdir().unwrap();
        let sample = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            target(&path)
        };
        for name in ["app.EXE", "app.lnk", "slides.pptx", "notes.rtf", "data.zip"] {
            assert!(
                matches!(sample(name, b"demo"), Ok(Target::System)),
                "{name}"
            );
        }
        for name in [
            "notes.txt",
            "README",
            "notes.md",
            "data.custom",
            "main.rs",
            "build.cmd",
        ] {
            assert!(
                matches!(sample(name, b"demo"), Ok(Target::Editor(_))),
                "{name}"
            );
        }
        for name in ["a.pdf", "b.DOCX", "c.xlsx", "d.csv", "e.PNG", "f.mp4"] {
            assert!(
                matches!(sample(name, b"demo"), Ok(Target::Preview)),
                "{name}"
            );
        }
        assert!(matches!(
            sample("binary.custom", b"\0data"),
            Ok(Target::System)
        ));
        assert!(sample("broken.cmd", b"\0data").is_err());
        assert!(target(&dir.path().join("missing.exe")).is_err());
        assert!(target(dir.path()).is_err());
    }
}
