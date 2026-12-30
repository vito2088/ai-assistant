//! One-time local document import. The UI picks a mode, never a database or attachment path.
use super::*;
use chrono::Local;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Cursor, Read},
};

#[cfg(test)]
mod tests;
mod workspace;

#[derive(Default)]
struct Report {
    workspace: usize,
    todos: usize,
    notes: usize,
    images: usize,
    tags: usize,
    invalid_dates: usize,
    invalid_links: usize,
    skipped_tags: usize,
    skipped_images: usize,
    skipped_rows: usize,
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "已追加 {} 条事项、{} 篇笔记、{} 张图片，新增 {} 个标签。",
            self.todos, self.notes, self.images, self.tags
        )?;
        write!(f, " 已追加 {} 个项目、书签或终端档案。", self.workspace)?;
        for (n, reason) in [
            (self.skipped_images, "图片不安全、损坏、缺失或超出限制"),
            (self.skipped_rows, "无有效内容或超出文字长度限制"),
            (self.invalid_dates, "排期无效，未设置日期"),
            (self.skipped_tags, "标签、颜色或关联不受支持"),
            (self.invalid_links, "父子关系异常，已改为顶层"),
        ] {
            if n != 0 {
                write!(f, "{reason}（{n} 项）。")?;
            }
        }
        Ok(())
    }
}

pub struct Importer {
    source: PathBuf,
    destination: PathBuf,
}

impl Importer {
    pub fn run(self, with_details: bool) -> Result<String> {
        let mut store = Store(Connection::open_with_flags(
            &self.destination,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?);
        store.0.execute_batch("PRAGMA foreign_keys=ON")?;
        check_source(&self.source)?;
        if with_details {
            return Ok(store.import_documents(&self.source)?.to_string());
        }
        let (todos, notes) = store.import_text(&self.source)?;
        Ok(format!("已导入 {todos} 条事项、{notes} 篇笔记的文字。"))
    }
}

impl Store {
    pub fn legacy_importer(&self) -> Option<Importer> {
        if self.is_temporary() {
            return None;
        }
        let source = legacy_path()?;
        let destination = self.0.path()?.into();
        source.is_file().then_some(Importer {
            source,
            destination,
        })
    }

    pub fn legacy_schedule(&self, id: i64) -> Result<Option<i64>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .0
            .query_row(
                "SELECT timestamp_ms FROM legacy_schedule WHERE todo_id=?",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }

    fn import_documents(&mut self, path: &Path) -> Result<Report> {
        check_source(path)?;
        let mut src = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        src.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON")?;
        let source = src.transaction()?;
        let dest = self.0.transaction()?;
        ensure!(
            dest.execute(
                "INSERT OR IGNORE INTO imports(source) VALUES('tauri-text')",
                []
            )? == 1,
            "已导入过旧版数据"
        );
        let mut report = Report::default();
        let mut ids = HashMap::new();
        let mut parents = HashMap::new();
        let due = if has(&source, "todos", "scheduled_at")? {
            "scheduled_at"
        } else {
            "NULL"
        };
        let parent = if has(&source, "todos", "parent_id")? {
            "parent_id"
        } else {
            "NULL"
        };
        // Only these fixed column names are interpolated, never source values or schema text.
        let mut stmt = source.prepare(&format!(
            "SELECT id, CASE WHEN length(CAST(text AS BLOB))<=800 THEN text END,
             completed,created_at,{due},{parent} FROM todos ORDER BY id"
        ))?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let old = row.get::<_, i64>(0)?;
            let Some(text) = row
                .get::<_, Option<String>>(1)?
                .filter(|s| s.chars().count() <= 200)
            else {
                report.skipped_rows += 1;
                continue;
            };
            let scheduled = row.get::<_, Option<i64>>(4)?;
            let day = scheduled
                .and_then(chrono::DateTime::<Utc>::from_timestamp_millis)
                .map(|dt| dt.with_timezone(&Local).date_naive().to_string())
                .filter(|date| parse_day(date).is_ok());
            if scheduled.is_some() && day.is_none() {
                report.invalid_dates += 1;
            }
            let parent = row.get::<_, Option<i64>>(5)?;
            dest.execute(
                "INSERT INTO todos(text,completed,created_at,due) VALUES(?,?,?,?)",
                params![text, row.get::<_, bool>(2)?, row.get::<_, i64>(3)?, day],
            )?;
            let id = dest.last_insert_rowid();
            ids.insert(old, id);
            parents.insert(old, parent);
            if day.is_some() {
                dest.execute(
                    "INSERT INTO legacy_schedule(todo_id,timestamp_ms) VALUES(?,?)",
                    params![id, scheduled],
                )?;
            }
            report.todos += 1;
        }
        if has(&source, "todo_images", "todo_id")? {
            attachments(
                &source,
                &dest,
                &ids,
                path.parent().context("缺少旧版目录")?,
                &mut report,
            )?;
        }
        // Drop image-only placeholders that no longer have a usable attachment.
        let mut invalid = Vec::new();
        for (&old, &id) in &ids {
            if dest.execute(
                "DELETE FROM todos WHERE id=?1 AND trim(text)=''
                 AND NOT EXISTS(SELECT 1 FROM entry_images WHERE note=0 AND record=?1)",
                [id],
            )? == 1
            {
                invalid.push(old);
            }
        }
        for old in invalid {
            ids.remove(&old);
            parents.remove(&old);
            report.todos -= 1;
            report.skipped_rows += 1;
        }
        for (&old, &parent) in &parents {
            let Some(parent) = parent else {
                continue;
            };
            let mut ancestor = Some(parent);
            let mut valid = true;
            for _ in 0..2 {
                let Some(current) = ancestor else {
                    break;
                };
                if current == old || !ids.contains_key(&current) {
                    valid = false;
                    break;
                }
                ancestor = parents[&current];
            }
            if !valid || ancestor.is_some() {
                report.invalid_links += 1;
                continue;
            }
            dest.execute(
                "UPDATE todos SET parent_id=? WHERE id=?",
                params![ids[&parent], ids[&old]],
            )?;
        }
        if has(&source, "todo_tags", "name")? {
            tags(&source, &dest, &ids, &mut report)?;
        }
        let mut q = source.prepare(
            "SELECT CASE WHEN length(CAST(content AS BLOB))<=8000 THEN content END,
             created_at,updated_at FROM notes ORDER BY id",
        )?;
        let mut notes = q.query([])?;
        while let Some(row) = notes.next()? {
            let Some(text) = row
                .get::<_, Option<String>>(0)?
                .filter(|s| !s.trim().is_empty() && s.chars().count() <= 2000)
            else {
                report.skipped_rows += 1;
                continue;
            };
            dest.execute(
                "INSERT INTO notes(content,created_at,updated_at) VALUES(?,?,?)",
                params![text, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?],
            )?;
            report.notes += 1;
        }
        report.workspace = workspace::merge(&source, &dest)?;
        ensure!(
            report.todos + report.notes + report.workspace > 0,
            "没有可用的文字或图片，全部回滚。跳过 {} 条记录、{} 张图片，请检查内容和大小限制。",
            report.skipped_rows,
            report.skipped_images
        );
        dest.commit()?;
        Ok(report)
    }
}

fn has(db: &Connection, table: &str, col: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?) WHERE name=?)",
        params![table, col],
        |r| r.get(0),
    )?)
}

fn tags(
    src: &Connection,
    dest: &Connection,
    ids: &HashMap<i64, i64>,
    report: &mut Report,
) -> Result<()> {
    let color = if has(src, "todo_tags", "color")? {
        "color"
    } else {
        "'purple'"
    };
    let mut stmt = src.prepare(&format!(
        "SELECT id, CASE WHEN length(CAST(name AS BLOB))<=96 THEN name ELSE '' END,
         CASE WHEN length(CAST({color} AS BLOB))<=7 THEN {color} ELSE '' END
         FROM todo_tags ORDER BY id"
    ))?;
    let mut rows = stmt.query([])?;
    let mut labels = HashMap::new();
    while let Some(row) = rows.next()? {
        let raw = row.get::<_, String>(1)?;
        // Native labels use spaces as separators. Keep a legacy phrase as one tag.
        let name = raw.trim().replace(' ', "_");
        if name.starts_with('#')
            || !(1..=24).contains(&name.chars().count())
            || name.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            report.skipped_tags += 1;
            continue;
        }
        let value = row.get::<_, String>(2)?;
        let color = match value.as_str() {
            "purple" => "#7464b5",
            "blue" => "#326bc6",
            "green" => "#168560",
            "orange" => "#c35e13",
            "red" => "#bf3851",
            "gray" => "#68758c",
            c if c.len() == 7
                && c.starts_with('#')
                && c[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                c
            }
            _ => {
                report.skipped_tags += 1;
                "#7464b5"
            }
        };
        report.tags += dest.execute(
            "INSERT OR IGNORE INTO entry_tags(note,name,color) VALUES(0,?,?)",
            params![name, color],
        )?;
        labels.insert(row.get::<_, i64>(0)?, format!("#{name}"));
    }
    if !has(src, "todo_tag_links", "todo_id")? {
        return Ok(());
    }
    let mut stmt =
        src.prepare("SELECT todo_id,tag_id FROM todo_tag_links ORDER BY todo_id,tag_id")?;
    let mut rows = stmt.query([])?;
    let mut linked = HashMap::<i64, Vec<&str>>::new();
    while let Some(row) = rows.next()? {
        let (Some(&id), Some(tag)) = (
            ids.get(&row.get::<_, i64>(0)?),
            labels.get(&row.get::<_, i64>(1)?),
        ) else {
            report.skipped_tags += 1;
            continue;
        };
        let list = linked.entry(id).or_default();
        if list.len() >= 12 {
            report.skipped_tags += 1;
            continue;
        }
        if !list.contains(&tag.as_str()) {
            list.push(tag);
        }
    }
    for (id, list) in linked {
        dest.execute(
            "INSERT INTO entry_details(note,record,labels) VALUES(0,?,?)",
            params![id, list.join(" ")],
        )?;
    }
    Ok(())
}

fn attachments(
    src: &Connection,
    dest: &Connection,
    ids: &HashMap<i64, i64>,
    root: &Path,
    report: &mut Report,
) -> Result<()> {
    let files = has(src, "todo_images", "file_name")? && has(src, "todo_images", "byte_size")?;
    let fields = if files {
        "CASE WHEN file_name IS NULL OR length(CAST(file_name AS BLOB))=68
         THEN file_name ELSE '' END,byte_size"
    } else {
        "NULL,NULL"
    };
    let mut stmt = src.prepare(&format!(
        "SELECT todo_id,{fields}, CASE WHEN typeof(png)='blob' AND length(png) > 0
         THEN png END FROM todo_images ORDER BY todo_id,position,id"
    ))?;
    let mut rows = stmt.query([])?;
    let mut count = HashMap::<i64, usize>::new();
    while let Some(row) = rows.next()? {
        let Some(&id) = ids.get(&row.get::<_, i64>(0)?) else {
            report.skipped_images += 1;
            continue;
        };
        let n = count.entry(id).or_default();
        if *n >= 8 {
            report.skipped_images += 1;
            continue;
        }
        let read = || -> Result<Vec<u8>> {
            let bytes = if let Some(name) = row.get::<_, Option<String>>(1)? {
                read_png(root, &name, row.get::<_, usize>(2)?)?
            } else {
                row.get::<_, Vec<u8>>(3)?
            };
            validate_png(&bytes)?;
            Ok(bytes)
        };
        let Ok(bytes) = read() else {
            report.skipped_images += 1;
            continue;
        };
        dest.execute(
            "INSERT INTO entry_images(note,record,data) VALUES(0,?,?)",
            params![id, bytes],
        )?;
        *n += 1;
        report.images += 1;
    }
    Ok(())
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.is_symlink()
    }
}

fn check_source(path: &Path) -> Result<()> {
    let root = path
        .parent()
        .context("无法确定旧版目录")?
        .symlink_metadata()?;
    let db = path.symlink_metadata()?;
    ensure!(
        root.is_dir() && !linked(&root) && db.is_file() && !linked(&db),
        "不支持链接形式的旧版目录或数据库"
    );
    Ok(())
}

fn png_name(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut name = String::with_capacity(68);
    for b in Sha256::digest(bytes).iter() {
        write!(name, "{b:02x}").unwrap();
    }
    name.push_str(".png");
    name
}

fn read_png(root: &Path, name: &str, len: usize) -> Result<Vec<u8>> {
    ensure!(
        name.strip_suffix(".png").is_some_and(|s| s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))),
        "图片名无效"
    );
    ensure!(len > 0, "图片大小无效");
    let dir = root.join("todo-images");
    let folder = dir.symlink_metadata()?;
    ensure!(folder.is_dir() && !linked(&folder), "不支持链接目录");
    let path = dir.join(name);
    let meta = path.symlink_metadata()?;
    ensure!(
        meta.is_file() && !linked(&meta) && meta.len() == len as u64,
        "图片文件无效"
    );
    let expected = root.canonicalize()?.join("todo-images").join(name);
    ensure!(path.canonicalize()? == expected, "图片路径越界");
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        };
        options
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ);
    }
    let file = options.open(&path)?;
    let opened = file.metadata()?;
    ensure!(
        !linked(&opened) && opened.is_file() && opened.len() == len as u64,
        "图片文件已变化"
    );
    #[cfg(windows)]
    {
        use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle, GetFinalPathNameByHandleW,
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        let handle = file.as_raw_handle();
        let mut path = vec![0u16; 32768];
        let size =
            unsafe { GetFinalPathNameByHandleW(handle, path.as_mut_ptr(), path.len() as u32, 0) }
                as usize;
        ensure!(
            size > 0
                && size < path.len()
                && PathBuf::from(std::ffi::OsString::from_wide(&path[..size])) == expected,
            "图片路径越界"
        );
        ensure!(
            unsafe { GetFileInformationByHandle(handle, &mut info) } != 0
                && info.nNumberOfLinks == 1,
            "不支持硬链接图片"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            opened.dev() == meta.dev() && opened.ino() == meta.ino() && opened.nlink() == 1,
            "图片文件已变化或为硬链接"
        );
    }
    let mut bytes = Vec::new();
    file.take((len as u64).saturating_add(1))
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() == len && png_name(&bytes) == name,
        "图片校验失败"
    );
    Ok(bytes)
}

fn validate_png(bytes: &[u8]) -> Result<()> {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info()?;
    ensure!(reader.info().animation_control.is_none(), "仅支持静态图片");
    while reader.next_row()?.is_some() {}
    reader.finish()?;
    Ok(())
}
