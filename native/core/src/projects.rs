use super::*;

pub struct Project {
    pub id: i64,
    pub path: String,
    pub favorite: bool,
}

impl Store {
    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,path,favorite FROM projects ORDER BY favorite DESC,id DESC")?;
        let rows = stmt.query_map([], |r| {
            Ok(Project {
                id: r.get(0)?,
                path: r.get(1)?,
                favorite: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn add_project(&self, path: &str) -> Result<i64> {
        let dir = Path::new(path);
        ensure!(
            dir.is_absolute() && (!cfg!(windows) || !path.starts_with(['\\', '/'])),
            "请选择本地绝对路径"
        );
        ensure!(dir.is_dir(), "目录不存在或不可用");
        let normalized = dir.canonicalize()?;
        let path = normalized.to_str().context("目录名称无法识别")?;
        let path = path.strip_prefix(r"\\?\").unwrap_or(path);
        ensure!(
            self.0
                .execute("INSERT OR IGNORE INTO projects(path) VALUES(?)", [path])?
                == 1,
            "该目录已添加"
        );
        Ok(self.0.last_insert_rowid())
    }

    pub fn favorite_project(&self, id: i64, on: bool) -> Result<()> {
        ensure!(
            self.0
                .execute("UPDATE projects SET favorite=? WHERE id=?", params![on, id])?
                == 1,
            "项目不存在"
        );
        Ok(())
    }

    pub fn unlink_project(&self, id: i64) -> Result<()> {
        ensure!(
            self.0.execute("DELETE FROM projects WHERE id=?", [id])? == 1,
            "项目不存在"
        );
        Ok(())
    }
}

#[test]
fn project_shortcuts_leave_files_alone() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().to_str().unwrap();
    let db = Store::temporary()?;
    let id = db.add_project(path)?;
    assert!(db.add_project(path).is_err());
    assert!(db.add_project(".").is_err());
    db.favorite_project(id, true)?;
    assert!(db.projects()?[0].favorite);
    db.unlink_project(id)?;
    assert!(db.projects()?.is_empty());
    assert!(db.favorite_project(id, false).is_err());
    assert!(dir.path().is_dir());
    Ok(())
}
