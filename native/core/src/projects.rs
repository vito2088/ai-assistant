use super::*;

pub struct Project {
    pub id: i64,
    pub path: String,
    pub mapped: bool,
    pub favorite: bool,
    pub machine: String,
    pub workspace: String,
    pub display_name: String,
    /// None inherits the app default. Empty selects the folder explicitly.
    pub editor: Option<String>,
    pub last_opened: Option<i64>,
}

impl Store {
    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut stmt = self
            .0
            .prepare("WITH active AS (SELECT COALESCE((SELECT value FROM preferences WHERE key='machine_profile'),'') AS name)
                SELECT id,COALESCE(directory,path),favorite,COALESCE(machine,''),COALESCE(workspace,''),
                    directory IS NOT NULL,COALESCE(display_name,''),editor,last_opened
                FROM projects CROSS JOIN active LEFT JOIN project_groups ON project=id
                LEFT JOIN machine_paths AS m ON m.project_id=id AND m.profile=active.name
                LEFT JOIN project_launchers AS l ON l.project_id=id AND l.profile=active.name
                ORDER BY favorite DESC,last_opened DESC,id DESC")?;
        let rows = stmt.query_map([], |r| {
            Ok(Project {
                id: r.get(0)?,
                path: r.get(1)?,
                mapped: r.get(5)?,
                favorite: r.get(2)?,
                machine: r.get(3)?,
                workspace: r.get(4)?,
                display_name: r.get(6)?,
                editor: r.get(7)?,
                last_opened: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn profiles(&self) -> Result<Vec<String>> {
        let mut query = self
            .0
            .prepare("SELECT name FROM machine_profiles ORDER BY name")?;
        Ok(query
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn rename_profile(&self, name: &str, new_name: &str) -> Result<()> {
        ensure!(
            !new_name.is_empty()
                && new_name == new_name.trim()
                && new_name.chars().count() <= 40
                && !new_name.chars().any(char::is_control),
            "电脑名称限 1 至 40 字"
        );
        let tx = self.0.unchecked_transaction()?;
        ensure!(
            tx.execute(
                "UPDATE OR IGNORE machine_profiles SET name=? WHERE name=?",
                params![new_name, name]
            )? == 1,
            "档案不存在或新名称已被使用"
        );
        tx.execute(
            "UPDATE machine_paths SET profile=? WHERE profile=?",
            params![new_name, name],
        )?;
        tx.execute(
            "UPDATE project_launchers SET profile=? WHERE profile=?",
            params![new_name, name],
        )?;
        tx.execute(
            "UPDATE preferences SET key='app_launchers:' || ? WHERE key='app_launchers:' || ?",
            params![new_name, name],
        )?;
        tx.execute(
            "UPDATE preferences SET key='project_pins:' || ? WHERE key='project_pins:' || ?",
            params![new_name, name],
        )?;
        tx.execute(
            "UPDATE preferences SET value=? WHERE key='machine_profile' AND value=?",
            params![new_name, name],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_profile(&self, name: &str) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        ensure!(
            !name.is_empty() && self.preference("machine_profile")?.as_deref() != Some(name),
            "请先切换到原始路径或另一档案"
        );
        ensure!(
            tx.execute("DELETE FROM machine_profiles WHERE name=?", [name])? == 1,
            "档案不存在"
        );
        tx.execute("DELETE FROM preferences WHERE key='project_pins:' || ?", [name])?;
        tx.execute("DELETE FROM machine_paths WHERE profile=?", [name])?;
        tx.execute("DELETE FROM project_launchers WHERE profile=?", [name])?;
        tx.execute(
            "DELETE FROM preferences WHERE key='app_launchers:' || ?",
            [name],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn save_project_launcher(
        &self,
        id: i64,
        profile: &str,
        directory: &str,
        name: &str,
        editor: Option<&str>,
    ) -> Result<()> {
        ensure!(
            name.chars().count() <= 100 && !name.chars().any(char::is_control),
            "项目名称限 100 字"
        );
        if let Some(exe) = editor.filter(|s| !s.is_empty()) {
            let exe = Path::new(exe);
            ensure!(
                exe.is_absolute()
                    && exe
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("exe"))
                    && exe.is_file(),
                "编辑器不可用"
            );
        }
        let tx = self.0.unchecked_transaction()?;
        ensure!(
            self.preference("machine_profile")?.unwrap_or_default() == profile,
            "电脑档案已切换"
        );
        let current = self
            .projects()?
            .into_iter()
            .find(|p| p.id == id)
            .context("项目不存在")?;
        if current.path != directory {
            let dir = Path::new(directory);
            ensure!(
                dir.is_absolute()
                    && (!cfg!(windows) || !directory.starts_with(['\\', '/']))
                    && dir.is_dir(),
                "请选择本地目录"
            );
            let normalized = dir.canonicalize()?;
            let path = normalized.to_str().context("无法识别目录名称")?;
            let path = path.strip_prefix(r"\\?\").unwrap_or(path);
            if profile.is_empty() {
                ensure!(
                    tx.execute(
                        "UPDATE OR IGNORE projects SET path=? WHERE id=?",
                        params![path, id]
                    )? == 1,
                    "该目录已添加"
                );
            } else {
                tx.execute("INSERT OR REPLACE INTO machine_paths(profile,project_id,directory) VALUES(?,?,?)", params![profile,id,path])?;
            }
        }
        tx.execute("INSERT INTO project_launchers(profile,project_id,display_name,editor) VALUES(?,?,?,?)
            ON CONFLICT(profile,project_id) DO UPDATE SET display_name=excluded.display_name,editor=excluded.editor",
            params![profile,id,name.trim(),editor])?;
        tx.commit()?;
        Ok(())
    }

    pub fn mark_project_opened(&self, id: i64, profile: &str) -> Result<()> {
        ensure!(
            self.preference("machine_profile")?.unwrap_or_default() == profile,
            "电脑档案已切换"
        );
        self.0.execute(
            "INSERT INTO project_launchers(profile,project_id,last_opened) VALUES(?,?,?)
            ON CONFLICT(profile,project_id) DO UPDATE SET last_opened=excluded.last_opened",
            params![profile, id, Utc::now().timestamp_millis()],
        )?;
        Ok(())
    }
    pub fn select_profile(&self, name: &str, create: bool) -> Result<()> {
        ensure!(
            name == name.trim()
                && name.chars().count() <= 40
                && !name.chars().any(char::is_control),
            "电脑名称限 40 字"
        );
        let tx = self.0.unchecked_transaction()?;
        if create {
            ensure!(!name.is_empty(), "请输入电脑名称");
            ensure!(
                tx.execute(
                    "INSERT OR IGNORE INTO machine_profiles(name) VALUES(?)",
                    [name]
                )? == 1,
                "电脑档案已存在"
            );
        } else {
            ensure!(
                name.is_empty() || self.profiles()?.iter().any(|n| n == name),
                "电脑档案不存在"
            );
        }
        self.set_preference("machine_profile", name)?;
        tx.commit()?;
        Ok(())
    }
    pub fn map_path(&self, id: i64, path: Option<&str>) -> Result<()> {
        let name = self.preference("machine_profile")?.unwrap_or_default();
        ensure!(!name.is_empty(), "请先选择电脑档案");
        if let Some(path) = path {
            let dir = Path::new(path);
            ensure!(
                dir.is_absolute()
                    && (!cfg!(windows) || !path.starts_with(['\\', '/']))
                    && dir.is_dir(),
                "请选择本地目录"
            );
            let normalized = dir.canonicalize()?;
            let path = normalized.to_str().context("目录名称无法识别")?;
            let path = path.strip_prefix(r"\\?\").unwrap_or(path);
            ensure!(self.0.execute("INSERT OR REPLACE INTO machine_paths(profile,project_id,directory) SELECT ?,id,? FROM projects WHERE id=?",params![name,path,id])?==1,"项目不存在");
        } else {
            ensure!(
                self.0.execute(
                    "DELETE FROM machine_paths WHERE profile=? AND project_id=?",
                    params![name, id]
                )? == 1,
                "项目没有路径映射"
            );
        }
        Ok(())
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

    pub fn group_project(&self, id: i64, machine: &str, workspace: &str) -> Result<()> {
        for value in [machine, workspace] {
            ensure!(
                value.chars().count() <= 40 && !value.chars().any(char::is_control),
                "电脑和工作区名称限 40 字，不可换行"
            );
        }
        ensure!(self.0.execute("INSERT OR REPLACE INTO project_groups(project,machine,workspace) SELECT id,?,? FROM projects WHERE id=?",params![machine.trim(),workspace.trim(),id])?==1,"项目不存在");
        Ok(())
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
    db.group_project(id, "电脑", "工作区")?;
    assert_eq!(db.projects()?[0].workspace, "工作区");
    assert!(db.group_project(id, "bad\n", "").is_err());
    db.favorite_project(id, true)?;
    assert!(db.projects()?[0].favorite);
    db.unlink_project(id)?;
    assert!(db.projects()?.is_empty());
    assert!(db.group_project(id, "", "").is_err());
    assert!(db.favorite_project(id, false).is_err());
    assert!(dir.path().is_dir());
    Ok(())
}

#[test]
fn independent_profiles() -> Result<()> {
    let store = Store::temporary()?;
    let a = tempfile::tempdir()?;
    let b = tempfile::tempdir()?;
    let id = store.add_project(a.path().to_str().unwrap())?;
    assert!(store.map_path(id, b.path().to_str()).is_err());
    store.select_profile("test", true)?;
    store.map_path(id, b.path().to_str())?;
    assert!(store.projects()?[0].mapped);
    store.select_profile("", false)?;
    assert!(!store.projects()?[0].mapped);
    store.select_profile("test", false)?;
    assert!(store.projects()?[0].mapped);
    store.map_path(id, None)?;
    assert!(!store.projects()?[0].mapped);
    Ok(())
}

#[test]
fn launcher_profiles_preserve_mappings_and_do_not_touch_disk() -> Result<()> {
    let db = Store::temporary()?;
    let a = tempfile::tempdir()?;
    let b = tempfile::tempdir()?;
    let first = a.path().to_str().unwrap();
    let second = b.path().to_str().unwrap();
    let id = db.add_project(first)?;
    db.save_project_launcher(id, "", first, "default", Some(""))?;
    assert_eq!(db.projects()?[0].editor.as_deref(), Some(""));
    db.select_profile("office", true)?;
    assert!(db.projects()?[0].display_name.is_empty());
    assert!(
        db.save_project_launcher(id, "", first, "wrong", None)
            .is_err()
    );
    assert!(
        db.save_project_launcher(id, "office", second, "bad", Some("cmd.exe"))
            .is_err()
    );
    assert!(
        db.save_project_launcher(id, "office", second, &"x".repeat(101), None)
            .is_err()
    );
    let program = a.path().join("demo.exe");
    std::fs::write(&program, b"sample")?;
    db.save_project_launcher(id, "office", second, "work", program.to_str())?;
    db.mark_project_opened(id, "office")?;
    db.rename_profile("office", "laptop")?;
    let project = db.projects()?.remove(0);
    assert_eq!(project.display_name, "work");
    assert_eq!(project.editor.as_deref(), program.to_str());
    assert!(project.mapped && project.last_opened.is_some());
    assert_eq!(Path::new(&project.path), b.path());
    assert!(db.delete_profile("laptop").is_err());
    db.select_profile("other", true)?;
    assert!(db.rename_profile("laptop", "other").is_err());
    assert!(db.rename_profile("laptop", "").is_err());
    db.delete_profile("laptop")?;
    db.select_profile("laptop", true)?;
    let project = db.projects()?.remove(0);
    assert!(!project.mapped && project.last_opened.is_none() && project.editor.is_none());
    db.select_profile("", false)?;
    assert_eq!(db.projects()?[0].display_name, "default");
    db.unlink_project(id)?;
    let n: i64 =
        db.0.query_row("SELECT count(*) FROM project_launchers", [], |r| r.get(0))?;
    assert_eq!(n, 0);
    assert!(program.exists() && a.path().exists() && b.path().exists());
    Ok(())
}
