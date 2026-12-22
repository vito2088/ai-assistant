//! PNG attachments are immutable and shared by content. Only generated names may
//! be resolved on disk, including when the database was imported from elsewhere.
use super::todos::{validate_png, MAX_IMAGE_BYTES};
use rusqlite::{params, Connection, Transaction, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub(crate) const DIRECTORY: &str = "todo-images";

pub(crate) fn installed(conn: &Connection) -> Result<bool, String> {
    conn.query_row(
        "SELECT count(*)=2 FROM pragma_table_info('todo_images') WHERE name IN ('file_name','byte_size')",
        [], |row| row.get(0),
    ).map_err(|e| e.to_string())
}

pub(crate) fn initialize(conn: &Connection) -> Result<(), String> {
    if !installed(conn)? {
        // Keep the legacy column readable for migration and old snapshots.
        conn.execute_batch(
            "ALTER TABLE todo_images ADD COLUMN file_name TEXT;
             ALTER TABLE todo_images ADD COLUMN byte_size INTEGER;
             CREATE INDEX IF NOT EXISTS todo_images_file ON todo_images(file_name);",
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(crate) fn directory(conn: &Connection) -> Result<PathBuf, String> {
    let parent = conn
        .path()
        .and_then(|p| Path::new(p).parent())
        .ok_or("无法确定事项图片目录")?;
    Ok(parent.join(DIRECTORY))
}

pub(crate) fn name_for(png: &[u8]) -> String {
    format!("{:x}.png", Sha256::digest(png))
}

pub(crate) fn references(conn: &Connection) -> Result<Vec<(String, usize)>, String> {
    if !installed(conn)? {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare("SELECT DISTINCT file_name,byte_size FROM todo_images WHERE file_name IS NOT NULL")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, usize>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for row in rows {
        let (name, size) = row.map_err(|e| e.to_string())?;
        validate_name(&name)?;
        if size == 0 || size > MAX_IMAGE_BYTES {
            return Err("事项图片大小无效".into());
        }
        files.push((name, size));
    }
    Ok(files)
}

pub(crate) fn copy_referenced(conn: &Connection, from: &Path, to: &Path) -> Result<Writes, String> {
    let mut writes = Writes::default();
    for (name, size) in references(conn)? {
        // A verified copy is sufficient, even if a live image went missing before recovery.
        if read(to, &name, size).is_ok() {
            continue;
        }
        let bytes = read(from, &name, size)?;
        writes.save(to, &bytes)?;
    }
    Ok(writes)
}

fn validate_name(name: &str) -> Result<(), String> {
    if !name.strip_suffix(".png").is_some_and(|key| {
        key.len() == 64
            && key
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    }) {
        return Err("事项图片文件名无效".into());
    }
    Ok(())
}

fn checked_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    validate_name(name)?;
    let metadata = fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    if !metadata.is_dir() || linked(&metadata) {
        return Err("事项图片目录无效".into());
    }
    Ok(dir.join(name))
}

#[cfg(windows)]
fn linked(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn linked(meta: &fs::Metadata) -> bool {
    meta.is_symlink()
}

pub(crate) fn read(dir: &Path, name: &str, size: usize) -> Result<Vec<u8>, String> {
    let path = checked_path(dir, name)?;
    let meta = fs::symlink_metadata(&path).map_err(|_| format!("找不到事项图片：{name}"))?;
    if linked(&meta) || !meta.is_file() || size > MAX_IMAGE_BYTES || meta.len() != size as u64 {
        return Err(format!("事项图片文件无效：{name}"));
    }
    let mut bytes = Vec::with_capacity(size);
    fs::File::open(path)
        .and_then(|file| file.take(size as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() != size || name_for(&bytes) != name {
        return Err(format!("事项图片校验失败：{name}"));
    }
    Ok(bytes)
}

// Files reach their final names before SQLite commits. Roll back only newly
// created files on errors, never an existing file shared by another task.
#[derive(Default)]
pub(crate) struct Writes(Vec<PathBuf>);

impl Writes {
    pub(crate) fn save(&mut self, dir: &Path, png: &[u8]) -> Result<String, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let name = name_for(png);
        let path = checked_path(dir, &name)?;
        if path.try_exists().map_err(|e| e.to_string())? {
            read(dir, &name, png.len())?;
        } else {
            let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
            file.write_all(png)
                .and_then(|_| file.as_file().sync_all())
                .map_err(|e| e.to_string())?;
            file.persist_noclobber(&path).map_err(|e| e.to_string())?;
            self.0.push(path);
        }
        Ok(name)
    }

    pub(crate) fn commit(mut self) {
        self.0.clear();
    }
}

impl Drop for Writes {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

pub(crate) fn migrate(conn: &mut Connection) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let mut writes = Writes::default();
    let mut count = 0;
    {
        let mut rows = tx
            .prepare(
                "SELECT id, length(png), png FROM todo_images WHERE file_name IS NULL ORDER BY id",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = rows.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let id: i64 = row.get(0).map_err(|e| e.to_string())?;
            let size: usize = row.get(1).map_err(|e| e.to_string())?;
            if size > MAX_IMAGE_BYTES {
                return Err("单张事项图片不能超过 8 MB".into());
            }
            let png: Vec<u8> = row.get(2).map_err(|e| e.to_string())?;
            validate_png(&png)?;
            let name = writes.save(&directory(&tx)?, &png)?;
            tx.execute(
                "UPDATE todo_images SET file_name=?1,byte_size=?2,png=X'' WHERE id=?3",
                params![name, png.len(), id],
            )
            .map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    writes.commit();
    if count > 0 {
        // A failed compaction must not block access to the migrated database.
        if let Err(e) = conn.execute_batch("VACUUM") {
            eprintln!("无法压缩迁移后的数据库：{e}");
        }
    }
    Ok(())
}

pub(crate) fn remove_unused(conn: &Connection, names: &[String]) {
    if names.is_empty() {
        return;
    }
    // Serialize the reference check with other writers, including other app instances.
    let Ok(tx) = Transaction::new_unchecked(conn, TransactionBehavior::Immediate) else {
        return;
    };
    let Ok(dir) = directory(&tx) else { return };
    for name in names {
        let unused = tx.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM todo_images WHERE file_name=?1)",
            [name],
            |row| row.get::<_, bool>(0),
        );
        if let (Ok(true), Ok(path)) = (unused, checked_path(&dir, name)) {
            let _ = fs::remove_file(path);
        }
    }
}
