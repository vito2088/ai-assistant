use super::*;
use std::{cmp::Ordering, time::SystemTime};

pub(super) struct FileRow {
    pub name: String,
    pub key: String,
    name_sort: Vec<u16>,
    kind_sort: Vec<u16>,
    pub path: PathBuf,
    pub folder: bool,
    pub kind: String,
    modified: Option<SystemTime>,
    date_label: std::cell::OnceCell<String>,
    pub(super) size: Option<u64>,
}
impl FileRow {
    pub fn read(e: std::fs::DirEntry) -> Self {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        let meta = e.metadata().ok();
        let folder = e.file_type().is_ok_and(|t| t.is_dir());
        let kind = if folder {
            "目录".into()
        } else {
            path.extension()
                .and_then(|x| x.to_str())
                .unwrap_or("文件")
                .to_uppercase()
        };
        Self {
            key: name.to_lowercase(),
            name_sort: name.encode_utf16().collect(),
            kind_sort: kind.encode_utf16().collect(),
            name,
            path,
            folder,
            kind,
            modified: meta.as_ref().and_then(|m| m.modified().ok()),
            date_label: Default::default(),
            size: meta.filter(|m| m.is_file()).map(|m| m.len()),
        }
    }
    pub(super) fn matches_filter(&self, filter: assistant_protocol::FileFilter) -> bool {
        use assistant_protocol::FileFilter::*;
        match filter {
            All => true,
            Folders => self.folder,
            Files => !self.folder,
            _ if self.folder => false,
            _ => match self.kind.as_str() {
                "DOC" | "DOCX" | "XLS" | "XLSX" | "PPT" | "PPTX" | "PDF" | "CSV" | "TXT" | "MD"
                | "RTF" | "ODT" | "ODS" | "ODP" | "EPUB" | "WPS" => filter == Documents,
                "PNG" | "JPG" | "JPEG" | "WEBP" | "GIF" | "BMP" | "ICO" | "SVG" | "AVIF"
                | "HEIC" | "TIFF" | "TIF" => filter == Images,
                "MP3" | "MP4" | "WAV" | "M4A" | "AAC" | "MOV" | "AVI" | "MKV" | "FLAC" | "WEBM"
                | "OGG" | "WMV" | "M4V" | "WMA" => filter == Media,
                "ZIP" | "RAR" | "7Z" | "TAR" | "GZ" | "XZ" | "BZ2" | "TGZ" | "ZST" => {
                    filter == Archives
                }
                "RS" | "JS" | "TS" | "JSX" | "TSX" | "PY" | "HTML" | "CSS" | "SCSS" | "VUE"
                | "JAVA" | "GO" | "C" | "CPP" | "H" | "HPP" | "CS" | "PHP" | "SQL" | "JSON"
                | "YML" | "YAML" | "TOML" | "XML" | "PS1" | "BAT" | "CMD" | "SH" | "RB" | "KT"
                | "SWIFT" | "MJS" | "CJS" => filter == Code,
                _ => false,
            },
        }
    }

    pub(super) fn file_icon(&self) -> impl IntoElement + use<> {
        use crate::workspace::shortcuts;
        use assistant_protocol::FileFilter;
        let (data, color) = if self.folder {
            (FOLDER, 0xcb8515)
        } else if self.matches_filter(FileFilter::Images) {
            (shortcuts::IMAGE, 0x09876f)
        } else if self.matches_filter(FileFilter::Media) {
            (shortcuts::VIDEO, 0x7158d5)
        } else if self.matches_filter(FileFilter::Code) {
            (shortcuts::CODE, 0x346ccf)
        } else if matches!(self.kind.as_str(), "XLS" | "XLSX" | "CSV" | "ODS") {
            (shortcuts::TABLE, 0x09876f)
        } else if self.kind == "PDF" {
            (FILE, RED)
        } else if self.matches_filter(FileFilter::Archives) {
            (FILE, 0xcb8515)
        } else {
            (FILE, MUTED)
        };
        Icon::default()
            .data(data)
            .size(px(19.))
            .text_color(palette::ink(color))
    }

    pub fn date(&self) -> String {
        self.date_label
            .get_or_init(|| {
                self.modified
                    .map(|t| {
                        DateTime::<Local>::from(t)
                            .format("%Y-%m-%d %H:%M")
                            .to_string()
                    })
                    .unwrap_or_else(|| "—".into())
            })
            .clone()
    }
    pub fn size_label(&self) -> String {
        size_label(self.size)
    }
}
pub(super) fn size_label(bytes: Option<u64>) -> String {
    let Some(n) = bytes else {
        return "—".into();
    };
    let mut size = n as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if size < 1024. {
            return if unit == "B" {
                format!("{n} B")
            } else {
                format!("{size:.1} {unit}")
            };
        }
        size /= 1024.;
    }
    format!("{size:.1} TB")
}
fn compare(locale: &[u16], a: &[u16], b: &[u16]) -> Ordering {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::{
            CompareStringEx, NORM_IGNORECASE, NORM_IGNORENONSPACE, SORT_DIGITSASNUMBERS,
        };
        // Locale is NUL-terminated. Both input slices use explicit UTF-16 lengths.
        let result = unsafe {
            CompareStringEx(
                locale.as_ptr(),
                SORT_DIGITSASNUMBERS | NORM_IGNORECASE | NORM_IGNORENONSPACE,
                a.as_ptr(),
                a.len() as i32,
                b.as_ptr(),
                b.len() as i32,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        };
        if result != 0 {
            return result.cmp(&2);
        }
    }
    a.cmp(b)
}
pub(super) fn order(rows: &mut [FileRow], column: FileColumn, descending: bool, language: &str) {
    let locale = language.encode_utf16().chain([0]).collect::<Vec<_>>();
    let by_name = |a: &FileRow, b: &FileRow| {
        compare(&locale, &a.name_sort, &b.name_sort).then_with(|| a.name.cmp(&b.name))
    };

    let direction = |ord: Ordering| if descending { ord.reverse() } else { ord };
    rows.sort_by(|a, b| {
        b.folder
            .cmp(&a.folder)
            .then_with(|| match column {
                FileColumn::Name => direction(by_name(a, b)),
                FileColumn::Type => direction(compare(&locale, &a.kind_sort, &b.kind_sort)),
                FileColumn::Modified => a
                    .modified
                    .is_none()
                    .cmp(&b.modified.is_none())
                    .then_with(|| direction(a.modified.cmp(&b.modified))),
                FileColumn::Size => a
                    .size
                    .is_none()
                    .cmp(&b.size.is_none())
                    .then_with(|| direction(a.size.cmp(&b.size))),
            })
            .then_with(|| by_name(a, b))
    })
}
impl Files {
    pub(in crate::workspace) fn resort(&mut self) {
        order(
            &mut self.entries,
            self.column,
            self.descending,
            palette::language(),
        );
    }
    pub(in crate::workspace) fn sort(
        &mut self,
        column: FileColumn,
        descending: bool,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.confirm_batch
                && !self.bin.open
                && !self.loading
                && self.archive.is_none()
                && !self.review
                && self.draft.is_none()
                && self.scan.is_none()
                && self.office.is_none()
                && self.photo.is_none(),
            "当前不能排序"
        );
        self.column = column;
        self.descending = descending;
        self.offset = 0;
        self.resort();
        Ok(())
    }
}
impl Workspace {
    pub(in crate::workspace) fn set_file_filter(
        &mut self,
        filter: assistant_protocol::FileFilter,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        self.ready_for_names()?;
        anyhow::ensure!(self.files.path.is_some(), "请先打开文件夹");
        self.files.filter = filter;
        self.files.offset = 0;
        self.reconcile_selection(cx);
        cx.notify();
        Ok(())
    }

    pub(super) fn file_filter_bar(&self, cx: &mut Context<Self>) -> Div {
        use assistant_protocol::FileFilter::*;
        div().flex().flex_wrap().items_center().gap_1().children(
            [
                (All, "全部"),
                (Folders, "文件夹"),
                (Files, "仅文件"),
                (Documents, "文档"),
                (Images, "图片"),
                (Media, "影音"),
                (Archives, "压缩包"),
                (Code, "代码"),
            ]
            .map(|(filter, label)| {
                let selected = self.files.filter == filter;
                div()
                    .rounded_lg()
                    .when(selected, |d| d.bg(palette::ink(TINT)))
                    .child(
                        action(label, if selected { ACCENT } else { MUTED }).on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.invoke(Command::FilterFiles { filter }, w, cx)
                            },
                        )),
                    )
            }),
        )
    }
}

pub(super) fn cell(value: String, width: f32) -> Div {
    div()
        .w(px(width))
        .flex_shrink_0()
        .text_xs()
        .text_color(palette::ink(MUTED))
        .truncate()
        .child(value)
}
impl Workspace {
    pub(super) fn file_columns(
        &self,
        page_count: usize,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .pl_2()
            .pr_2()
            .py_1()
            .rounded_lg()
            .bg(palette::ink(0xf6f8fc))
            .when(self.files.multi, |d| {
                d.child(self.pick_box(
                    None,
                    self.files.selected.len() == page_count,
                    !self.files.selected.is_empty() && self.files.selected.len() < page_count,
                    cx,
                ))
            })
            .child(div().w(px(29.)).flex_shrink_0())
            .children(
                [
                    (FileColumn::Name, "名称", 0.),
                    (FileColumn::Modified, "修改时间", 124.),
                    (FileColumn::Type, "类型", 64.),
                    (FileColumn::Size, "大小", 74.),
                ]
                .into_iter()
                .filter(move |(column, _, _)| {
                    !narrow || matches!(column, FileColumn::Name | FileColumn::Size)
                })
                .map(|(column, label, width)| {
                    let active = column == self.files.column;
                    let descending = active && !self.files.descending;
                    let arrow = if active {
                        if descending { " ↑" } else { " ↓" }
                    } else {
                        ""
                    };
                    div()
                        .id(label)
                        .cursor_pointer()
                        .text_xs()
                        .text_color(palette::ink(if active { ACCENT } else { MUTED }))
                        .when(width == 0., |d| d.flex_1().min_w_0())
                        .when(width > 0., |d| d.w(px(width)).flex_shrink_0())
                        .truncate()
                        .child(format!("{}{arrow}", palette::tr(label)))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.invoke(Command::SortFiles { column, descending }, w, cx)
                        }))
                }),
            )
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{FileColumn, FileRow, order};
    #[test]
    fn stale_and_timed_out_folder_results_are_ignored() {
        let mut files = super::Files {
            generation: 2,
            loading: true,
            ..Default::default()
        };
        assert!(!files.finish_loading(1));
        assert!(files.loading);
        assert!(files.finish_loading(2));
        assert!(!files.loading);
        assert!(!files.finish_loading(2));
    }

    #[test]
    fn numeric_names_and_directories() {
        let root = tempfile::tempdir().unwrap();
        for name in ["报告10.txt", "报告2.txt", "报告1.txt"] {
            std::fs::write(root.path().join(name), "").unwrap();
        }
        std::fs::create_dir(root.path().join("z")).unwrap();
        let mut rows = std::fs::read_dir(root.path())
            .unwrap()
            .flatten()
            .map(FileRow::read)
            .collect::<Vec<_>>();
        for lang in ["zh-CN", "en", "es"] {
            order(&mut rows, FileColumn::Name, false, lang);
            assert!(rows[0].folder);
            assert_eq!(rows[2].name, "报告2.txt");
            order(&mut rows, FileColumn::Name, true, lang);
            assert!(rows[0].folder);
            assert_eq!(rows[1].name, "报告10.txt");
        }
    }
}
