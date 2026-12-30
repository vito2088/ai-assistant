//! Local native SQLite snapshots. No file is replaced during preview.
use super::*;
use rusqlite::backup::{Backup, StepResult};
use std::fs;

#[derive(Clone)]
pub struct Backups {
    dir: PathBuf,
    db: PathBuf,
}
pub struct Preview {
    file: tempfile::TempPath,
    pub counts: [i64; 4],
}
fn readonly(path: &Path) -> Result<Connection> {
    ensure!(path.is_file(), "未找到数据库");
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    Ok(db)
}
fn copy(from: &Connection, to: &mut Connection) -> Result<()> {
    let operation = Backup::new(from, to)?;
    let mut retries = 0;
    loop {
        match operation.step(512)? {
            StepResult::Done => return Ok(()),
            StepResult::More => {}
            _ => {
                retries += 1;
                ensure!(retries < 30, "数据库繁忙，请稍后再试");
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
}
fn schema(conn: &Connection) -> Result<Vec<(String, String, String)>> {
    let mut q=conn.prepare("SELECT type,name,coalesce(sql,'') FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY type,name")?;
    Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?)
}
fn validate(source: &Connection, current: &Connection) -> Result<[i64; 4]> {
    ensure!(
        schema(source)? == schema(current)?,
        "数据库结构不匹配，请选择同版本原生备份"
    );
    let integrity: String = source.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    ensure!(integrity == "ok", "备份完整性检查失败");
    ensure!(
        !source.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "备份存在失效关联"
    );
    let mut counts = [0; 4];
    for (i, table) in ["todos", "notes", "projects", "reminders"]
        .iter()
        .enumerate()
    {
        counts[i] = source.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?;
    }
    Ok(counts)
}
impl Store {
    pub fn backups(&self) -> Option<Backups> {
        if self.is_temporary() {
            return None;
        }
        let db = PathBuf::from(self.0.path()?);
        Some(Backups {
            dir: db.parent()?.join("backups"),
            db,
        })
    }
    pub fn restore_on_start(&mut self) -> Result<bool> {
        let Some(pool) = self.backups() else {
            return Ok(false);
        };
        let pending = pool.pending();
        if !pending.exists() {
            return Ok(false);
        }
        // Work on a private snapshot so a completed restore cannot replay on next launch.
        let staged = pool.stage(&pending, pool.folder()?)?;
        let source = readonly(&staged)?;
        validate(&source, &self.0)?;
        pool.snapshot("before-restore")?;
        fs::remove_file(pending).context("无法取消待恢复标记，未修改当前数据")?;
        copy(&source, &mut self.0).context("恢复失败，请重新选择原备份")?;
        Ok(true)
    }
}
impl Backups {
    pub fn folder(&self) -> Result<&Path> {
        fs::create_dir_all(&self.dir)?;
        Ok(&self.dir)
    }
    fn pending(&self) -> PathBuf {
        self.dir.join("restore.pending")
    }
    pub fn queued(&self) -> bool {
        self.pending().is_file()
    }
    pub fn discard(&self) -> Result<()> {
        fs::remove_file(self.pending())?;
        Ok(())
    }
    fn stage(&self, from: &Path, dir: &Path) -> Result<tempfile::TempPath> {
        let source = readonly(from)?;
        let tmp = tempfile::Builder::new()
            .prefix("snapshot-")
            .tempfile_in(dir)?
            .into_temp_path();
        let mut to = Connection::open(&tmp)?;
        copy(&source, &mut to)?;
        drop(to);
        Ok(tmp)
    }
    pub fn export(&self, path: &Path) -> Result<()> {
        ensure!(!path.exists(), "目标已存在，请选择新文件名");
        let dir = path.parent().context("无效路径")?;
        let file = self.stage(&self.db, dir)?;
        file.persist_noclobber(path)?;
        Ok(())
    }
    fn snapshot(&self, kind: &str) -> Result<()> {
        let path = self.folder()?.join(format!(
            "{}-{}.db",
            kind,
            Utc::now().format("%Y%m%d-%H%M%S-%f")
        ));
        self.export(&path)
    }
    pub fn manual(&self) -> Result<()> {
        self.snapshot("manual")
    }
    pub fn startup(&self) -> Result<()> {
        let mut files = fs::read_dir(self.folder()?)?
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter(|e| {
                let name = e.file_name();
                let name = name.to_string_lossy();
                name.len() == 36
                    && name.starts_with("startup-")
                    && name.ends_with(".db")
                    && name[8..]
                        .trim_end_matches(".db")
                        .chars()
                        .all(|c| c.is_ascii_digit() || c == '-')
            })
            .collect::<Vec<_>>();
        files.sort_by_key(|e| e.file_name());
        if files.last().is_some_and(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with(&format!("startup-{}", Utc::now().format("%Y%m%d")))
        }) {
            return Ok(());
        }
        self.snapshot("startup")?;
        let remove = files.len().saturating_sub(6);
        for file in files.into_iter().take(remove) {
            fs::remove_file(file.path())?;
        }
        Ok(())
    }
    pub fn preview(&self, path: &Path) -> Result<Preview> {
        ensure!(
            fs::canonicalize(path)? != fs::canonicalize(&self.db)?,
            "不能选择正在使用的数据库"
        );
        let file = self.stage(path, self.folder()?)?;
        let counts = validate(&readonly(&file)?, &readonly(&self.db)?)?;
        Ok(Preview { file, counts })
    }
    pub fn queue(&self, preview: Preview) -> Result<()> {
        preview.file.persist_noclobber(self.pending())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_preview_cancel_and_restore() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut db = Store::init(Connection::open(tmp.path().join("assistant.db"))?)?;
        let pool = db.backups().unwrap();
        db.save_todo(None, "早班", None, None)?;
        let file = tmp.path().join("我的备份.db");
        pool.export(&file)?;
        assert!(pool.export(&file).is_err());
        assert!(pool.preview(&pool.db).is_err());
        let bad = tmp.path().join("other.db");
        Connection::open(&bad)?.execute_batch("CREATE TABLE other(id)")?;
        assert!(pool.preview(&bad).is_err());
        db.save_todo(None, "晚班", None, None)?;
        let preview = pool.preview(&file)?;
        assert_eq!(preview.counts, [1, 0, 0, 0]);
        pool.queue(preview)?;
        pool.discard()?;
        assert!(!db.restore_on_start()?);
        pool.queue(pool.preview(&file)?)?;
        fs::remove_file(file)?;
        assert_eq!(db.list(Kind::Todo)?.len(), 2);
        assert!(db.restore_on_start()?);
        assert_eq!(db.list(Kind::Todo)?.len(), 1);
        assert!(!db.restore_on_start()?);
        pool.startup()?;
        pool.startup()?;
        pool.manual()?;
        assert_eq!(fs::read_dir(pool.folder()?)?.count(), 3);
        Ok(())
    }
}
