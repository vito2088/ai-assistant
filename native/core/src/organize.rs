use super::*;

pub(super) fn migrate(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS entry_tags(
        note INTEGER NOT NULL,name TEXT NOT NULL,color TEXT NOT NULL DEFAULT '#7464b5',
        PRIMARY KEY(note,name))",
    )?;
    {
        let mut q =
            tx.prepare("SELECT DISTINCT note,labels FROM entry_details WHERE labels<>''")?;
        let mut insert = tx.prepare("INSERT OR IGNORE INTO entry_tags(note,name) VALUES(?,?)")?;
        for row in q.query_map([], |r| Ok((r.get::<_, bool>(0)?, r.get::<_, String>(1)?)))? {
            let (note, labels) = row?;
            for token in labels.split_whitespace() {
                insert.execute(params![note, token.trim_start_matches('#')])?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

fn tag_name(raw: &str) -> Result<&str> {
    let name = raw.trim().trim_start_matches('#');
    ensure!(
        (1..=24).contains(&name.chars().count())
            && !name.chars().any(|c| c.is_whitespace() || c.is_control()),
        "标签须为 1 到 24 字，不能含空白"
    );
    Ok(name)
}

impl Store {
    pub fn tags(&self, kind: Kind) -> Result<std::collections::BTreeMap<String, String>> {
        let mut q = self
            .0
            .prepare("SELECT name,color FROM entry_tags WHERE note=? ORDER BY name")?;
        let rows = q.query_map([kind == Kind::Note], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_tag(
        &self,
        kind: Kind,
        previous: Option<&str>,
        name: &str,
        color: &str,
    ) -> Result<()> {
        let name = tag_name(name)?;
        ensure!(
            color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|c| c.is_ascii_hexdigit()),
            "颜色格式应为 #RRGGBB"
        );
        let color = color.to_ascii_lowercase();
        let tx = self.0.unchecked_transaction()?;
        let note = kind == Kind::Note;
        if let Some(old) = previous {
            let old = tag_name(old)?;
            ensure!(
                tx.execute(
                    "UPDATE entry_tags SET name=?,color=? WHERE name=? AND note=?",
                    params![name, color, old, note]
                )
                .context("标签名称已存在或无法保存")?
                    == 1,
                "标签不存在"
            );
            if old != name {
                self.replace_tag(kind, old, Some(name))?;
            }
        } else {
            ensure!(
                tx.execute(
                    "INSERT OR IGNORE INTO entry_tags(note,name,color) VALUES(?,?,?)",
                    params![note, name, color]
                )? == 1,
                "标签名称已存在"
            );
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_tag(&self, kind: Kind, name: &str) -> Result<()> {
        let name = tag_name(name)?;
        let tx = self.0.unchecked_transaction()?;
        ensure!(
            tx.execute(
                "DELETE FROM entry_tags WHERE note=? AND name=?",
                params![kind == Kind::Note, name]
            )? == 1,
            "标签不存在"
        );
        self.replace_tag(kind, name, None)?;
        tx.commit()?;
        Ok(())
    }

    fn replace_tag(&self, kind: Kind, old: &str, new: Option<&str>) -> Result<()> {
        let note = kind == Kind::Note;
        let mut q = self
            .0
            .prepare("SELECT record,labels FROM entry_details WHERE note=? AND labels<>''")?;
        let rows = q
            .query_map([note], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut update = self
            .0
            .prepare("UPDATE entry_details SET labels=? WHERE note=? AND record=?")?;
        let target = format!("#{old}");
        let replacement = new.map(|name| format!("#{name}"));
        for (id, labels) in rows {
            if !labels.split_whitespace().any(|label| label == target) {
                continue;
            }
            let changed = labels
                .split_whitespace()
                .filter_map(|label| {
                    if label == target {
                        replacement.as_deref()
                    } else {
                        Some(label)
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            update.execute(params![changed, note, id])?;
        }
        Ok(())
    }
}
impl Store {
    fn check_entry(&self, kind: Kind, id: i64) -> Result<()> {
        let query = match kind {
            Kind::Todo => "SELECT 1 FROM todos WHERE id=?",
            Kind::Note => "SELECT 1 FROM notes WHERE id=?",
        };
        self.0
            .query_row(query, [id], |_| Ok(()))
            .context("记录不存在")
    }
    pub fn organize(&self, kind: Kind, id: i64, category: &str, labels: &[String]) -> Result<()> {
        self.check_entry(kind, id)?;
        let category = category.trim();
        ensure!(
            category.chars().count() <= 32 && !category.chars().any(char::is_control),
            "分组最多 32 字"
        );
        ensure!(labels.len() <= 12, "最多 12 个标签");
        let mut tags = Vec::new();
        for label in labels {
            let name = tag_name(label)?;
            let tag = format!("#{name}");
            if !tags.contains(&tag) {
                tags.push(tag)
            }
        }
        let tx = self.0.unchecked_transaction()?;
        for tag in &tags {
            tx.execute(
                "INSERT OR IGNORE INTO entry_tags(note,name) VALUES(?,?)",
                params![kind == Kind::Note, &tag[1..]],
            )?;
        }
        tx.execute("INSERT INTO entry_details(note,record,category,labels) VALUES(?,?,?,?) ON CONFLICT(note,record) DO UPDATE SET category=excluded.category,labels=excluded.labels",params![kind==Kind::Note,id,category,tags.join(" ")])?;
        tx.commit()?;
        Ok(())
    }
    pub fn picture(&self, kind: Kind, id: i64) -> Result<Vec<u8>> {
        Ok(self.0.query_row(
            "SELECT picture FROM entry_details WHERE note=? AND record=?",
            params![kind == Kind::Note, id],
            |r| r.get(0),
        )?)
    }
    pub fn set_picture(&self, kind: Kind, id: i64, picture: Option<&[u8]>) -> Result<()> {
        self.check_entry(kind, id)?;
        self.0.execute("INSERT INTO entry_details(note,record,picture) VALUES(?,?,?) ON CONFLICT(note,record) DO UPDATE SET picture=excluded.picture",params![kind==Kind::Note,id,picture])?;
        Ok(())
    }
    pub fn pictures(&self, kind: Kind, id: i64) -> Result<Vec<(i64, Vec<u8>)>> {
        let mut q=self.0.prepare("SELECT 0,picture FROM entry_details WHERE note=?1 AND record=?2 AND picture IS NOT NULL UNION ALL SELECT id,data FROM entry_images WHERE note=?1 AND record=?2 ORDER BY 1")?;
        Ok(q.query_map(params![kind == Kind::Note, id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn add_images(&self, kind: Kind, id: i64, items: &[Vec<u8>]) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        self.check_entry(kind, id)?;
        let n:usize=tx.query_row("SELECT (SELECT count(*) FROM entry_images WHERE note=?1 AND record=?2)+(SELECT count(picture) FROM entry_details WHERE note=?1 AND record=?2)",params![kind==Kind::Note,id],|r|r.get(0))?;
        ensure!(
            !items.is_empty() && n + items.len() <= 8,
            "每条最多 8 张图片"
        );
        for data in items {
            ensure!(!data.is_empty(), "图片为空");
            tx.execute(
                "INSERT INTO entry_images(note,record,data) VALUES(?,?,?)",
                params![kind == Kind::Note, id, data],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn remove_image(&self, kind: Kind, id: i64, key: i64) -> Result<()> {
        if key == 0 {
            return self.set_picture(kind, id, None);
        }
        ensure!(
            self.0.execute(
                "DELETE FROM entry_images WHERE note=? AND record=? AND id=?",
                params![kind == Kind::Note, id, key]
            )? == 1,
            "图片不存在"
        );
        Ok(())
    }
    pub fn regroup(&self, kind: Kind, ids: &[i64], category: &str) -> Result<()> {
        ensure!(
            (1..=500).contains(&ids.len())
                && ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len(),
            "请选择 1 至 500 条不同记录"
        );
        ensure!(
            category.chars().count() <= 32 && !category.chars().any(char::is_control),
            "分组最多 32 字"
        );
        let tx = self.0.unchecked_transaction()?;
        for &id in ids {
            self.check_entry(kind, id)?;
            tx.execute("INSERT INTO entry_details(note,record,category) VALUES(?,?,?) ON CONFLICT(note,record) DO UPDATE SET category=excluded.category",params![kind==Kind::Note,id,category.trim()])?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn move_entry(&self, kind: Kind, id: i64, before: Option<i64>) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        self.reorder(kind, id, before)?;
        tx.commit()?;
        Ok(())
    }

    pub fn reparent_todo(&self, id: i64, parent: Option<i64>, before: Option<i64>) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        let rows = self.list(Kind::Todo)?;
        let index = rows.iter().position(|e| e.id == id).context("事项不存在")?;
        let depth = rows[index].depth;
        if let Some(parent) = parent {
            let parent_depth = rows
                .iter()
                .find(|e| e.id == parent)
                .context("上级事项不存在")?
                .depth;
            ensure!(parent != id, "不能将事项移到自身下方");
            let mut height = 0;
            for child in rows[index + 1..].iter().take_while(|e| e.depth > depth) {
                ensure!(child.id != parent, "不能移到自己的子事项下");
                height = height.max(child.depth - depth);
            }
            ensure!(parent_depth + 1 + height <= 2, "移动后事项将超过三级");
        }
        tx.execute(
            "UPDATE todos SET parent_id=? WHERE id=?",
            params![parent, id],
        )?;
        self.reorder(Kind::Todo, id, before)?;
        tx.commit()?;
        Ok(())
    }

    fn reorder(&self, kind: Kind, id: i64, before: Option<i64>) -> Result<()> {
        let rows = self.list(kind)?;
        let parent = rows
            .iter()
            .find(|e| e.id == id)
            .context("记录不存在")?
            .parent;
        let mut order = rows
            .iter()
            .filter(|e| e.parent == parent && e.id != id)
            .map(|e| e.id)
            .collect::<Vec<_>>();
        let pos = if let Some(target) = before {
            order
                .iter()
                .position(|v| *v == target)
                .context("只能在同一上级内排序")?
        } else {
            order.len()
        };
        order.insert(pos, id);
        for (i, record) in order.into_iter().enumerate() {
            self.0.execute("INSERT INTO entry_details(note,record,position) VALUES(?,?,?) ON CONFLICT(note,record) DO UPDATE SET position=excluded.position",params![kind==Kind::Note,record,i])?;
        }
        Ok(())
    }
}
#[test]
fn tag_changes_are_scoped_and_leave_authored_text_intact() -> Result<()> {
    let db = Store::temporary()?;
    let a = db.save_todo(None, "交接 #早", None, None)?;
    db.organize(Kind::Todo, a, "轮班", &["早".into(), "早班".into()])?;
    db.save_tag(Kind::Note, None, "早", "#123ABC")?;
    assert!(
        db.save_tag(Kind::Todo, Some("早"), "早班", "#111111")
            .is_err()
    );
    assert!(db.save_tag(Kind::Todo, None, "错", "#zzzzzz").is_err());
    db.save_tag(Kind::Todo, Some("早"), "白班", "#123abc")?;
    let rows = db.list(Kind::Todo)?;
    assert_eq!(rows[0].labels, "#白班 #早班");
    assert_eq!(rows[0].body, "交接 #早");
    let db = Store::init(db.0)?;
    assert_eq!(db.tags(Kind::Todo)?["白班"], "#123abc");
    assert_eq!(db.tags(Kind::Note)?["早"], "#123abc");
    db.delete_tag(Kind::Todo, "白班")?;
    assert_eq!(db.list(Kind::Todo)?[0].labels, "#早班");
    assert!(db.delete_tag(Kind::Todo, "白班").is_err());
    Ok(())
}

#[test]
fn moving_a_subtree_validates_depth_and_rolls_back_invalid_order() -> Result<()> {
    let db = Store::temporary()?;
    let a = db.save_todo(None, "A", None, None)?;
    let b = db.add_subtask(a, "B", None, None)?;
    let c = db.add_subtask(b, "C", None, None)?;
    let d = db.save_todo(None, "D", None, None)?;
    assert!(db.reparent_todo(a, Some(c), None).is_err());
    assert!(db.reparent_todo(a, Some(d), None).is_err());
    assert!(db.reparent_todo(b, Some(d), Some(a)).is_err());
    assert_eq!(
        db.list(Kind::Todo)?
            .iter()
            .find(|e| e.id == b)
            .unwrap()
            .parent,
        Some(a)
    );
    db.reparent_todo(b, Some(d), None)?;
    assert_eq!(
        db.list(Kind::Todo)?
            .iter()
            .find(|e| e.id == c)
            .unwrap()
            .depth,
        2
    );
    db.reparent_todo(b, None, Some(a))?;
    let rows = db.list(Kind::Todo)?;
    assert_eq!(rows.iter().map(|e| e.id).collect::<Vec<_>>(), [d, b, c, a]);
    assert_eq!(rows[2].depth, 1);
    Ok(())
}

#[test]
fn ordering_and_metadata() -> Result<()> {
    let db = Store::temporary()?;
    let a = db.save_todo(None, "first", None, None)?;
    let b = db.save_todo(None, "second", None, None)?;
    let c = db.add_subtask(a, "sub", None, None)?;
    db.organize(Kind::Todo, a, "工作", &["计划".into(), "#计划".into()])?;
    db.move_entry(Kind::Todo, a, Some(b))?;
    let rows = db.list(Kind::Todo)?;
    assert_eq!(rows.iter().map(|e| e.id).collect::<Vec<_>>(), [a, c, b]);
    assert_eq!(rows[0].tags(), ["#计划"]);
    assert!(db.move_entry(Kind::Todo, c, Some(b)).is_err());
    db.set_picture(Kind::Todo, a, Some(b"test"))?;
    db.add_images(Kind::Todo, a, &[vec![2], vec![3]])?;
    assert_eq!(db.list(Kind::Todo)?[0].image_count, 3);
    let key = db.pictures(Kind::Todo, a)?[1].0;
    assert!(db.remove_image(Kind::Todo, b, key).is_err());
    db.remove_image(Kind::Todo, a, key)?;
    assert!(db.add_images(Kind::Todo, a, &[vec![5], vec![]]).is_err());
    assert_eq!(db.pictures(Kind::Todo, a)?.len(), 2);
    db.remove(Kind::Todo, a)?;
    assert!(db.pictures(Kind::Todo, a)?.is_empty());
    assert!(db.picture(Kind::Todo, a).is_err());
    Ok(())
}

#[test]
fn large_image_storage() -> Result<()> {
    let db = Store::temporary()?;
    let id = db.save_todo(None, "large", None, None)?;
    let data = vec![1; 8 * 1024 * 1024 + 1];
    db.set_picture(Kind::Todo, id, Some(&data))?;
    db.add_images(Kind::Todo, id, std::slice::from_ref(&data))?;
    let images = db.pictures(Kind::Todo, id)?;
    assert_eq!(images.len(), 2);
    assert!(images.iter().all(|(_, bytes)| bytes == &data));
    Ok(())
}
