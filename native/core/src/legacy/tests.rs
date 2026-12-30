use super::*;

fn png() -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 1, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()?.write_image_data(&[3, 2, 1, 255])?;
    }
    Ok(out)
}

#[test]
fn imports_documents_remaps_ids_and_preserves_source() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("old.db");
    let image = png()?;
    let name = png_name(&image);
    fs::create_dir(root.join("todo-images"))?;
    fs::write(root.join("todo-images").join(&name), &image)?;
    {
        let old = Connection::open(&path)?;
        old.execute_batch(
            "
        CREATE TABLE todos(id INTEGER PRIMARY KEY,text,completed,created_at,scheduled_at,parent_id);
        CREATE TABLE notes(id INTEGER PRIMARY KEY,content,created_at,updated_at);
        CREATE TABLE todo_images(id INTEGER PRIMARY KEY,todo_id,position,png,file_name,byte_size);
        CREATE TABLE todo_tags(id INTEGER PRIMARY KEY,name,color);
        CREATE TABLE todo_tag_links(todo_id,tag_id);
        INSERT INTO todos VALUES
         (1,'子项',1,100,1712345678000,7),(7,'主项',0,110,NULL,NULL),
         (8,'',0,120,NULL,1),(9,'',0,130,NULL,NULL),
         (10,'循环',0,140,NULL,10),(11,'超深',0,150,NULL,8);
        INSERT INTO notes VALUES(1,'笔记',200,300);
        INSERT INTO todo_tags VALUES(1,'项目','#123456'),(2,'含 空格','purple'),(3,'#非法','red');
        INSERT INTO todo_tag_links VALUES(1,1),(1,2);
        INSERT INTO todo_images VALUES(4,9,0,NULL,'../bad.png',3),
         (5,1,1,zeroblob(8388609),NULL,NULL),(6,1,2,X'1234',NULL,NULL);",
        )?;
        old.execute(
            "INSERT INTO todo_images VALUES(1,1,0,?,NULL,NULL)",
            [&image],
        )?;
        old.execute(
            "INSERT INTO todo_images VALUES(2,8,0,X'',?,?)",
            params![name, image.len()],
        )?;
    }
    let before = fs::read(&path)?;
    let mut dest = Store::temporary()?;
    assert!(dest.legacy_importer().is_none());
    dest.save(Kind::Todo, None, "保留")?;
    let r = dest.import_documents(&path)?;
    assert_eq!((r.todos, r.notes, r.images, r.tags), (5, 1, 2, 2));
    assert_eq!(
        (r.skipped_images, r.skipped_rows, r.invalid_links),
        (3, 1, 2)
    );
    assert!(r.skipped_tags > 0);
    let rows = dest.list(Kind::Todo)?;
    assert_eq!(rows.len(), 6);
    let child = rows.iter().find(|e| e.body == "子项").unwrap();
    assert!(child.done && child.due.is_some());
    assert_eq!(
        child.parent,
        rows.iter().find(|e| e.body == "主项").map(|e| e.id)
    );
    assert!(
        rows.iter()
            .any(|e| e.depth == 2 && e.image && e.parent == Some(child.id))
    );
    assert_eq!(child.labels, "#项目 #含_空格");
    assert_eq!(dest.tags(Kind::Todo)?["项目"], "#123456");
    assert_eq!(dest.pictures(Kind::Todo, child.id)?[0].1, image);
    assert_eq!(dest.legacy_schedule(child.id)?, Some(1712345678000));
    dest.plan_todo(child.id, Some("2034-01-01"), None)?;
    assert_eq!(dest.legacy_schedule(child.id)?, None);
    let times: (i64, i64) = dest.0.query_row(
        "SELECT created_at,updated_at FROM notes WHERE content='笔记'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    assert_eq!(times, (200, 300));
    assert!(dest.imported()?);
    assert!(dest.import_documents(&path).is_err());
    assert!(dest.import_text(&path).is_err());
    assert_eq!(fs::read(path)?, before);
    Ok(())
}

#[test]
fn missing_required_schema_rolls_back_then_old_schema_retries() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("old.db");
    let old = Connection::open(&path)?;
    old.execute_batch(
        "CREATE TABLE todos(id,text,completed,created_at);
        INSERT INTO todos VALUES(1,'old',0,3)",
    )?;
    let mut dest = Store::temporary()?;
    assert!(dest.import_documents(&path).is_err());
    assert!(!dest.imported()?);
    assert!(dest.list(Kind::Todo)?.is_empty());
    old.execute_batch("CREATE TABLE notes(id,content,created_at,updated_at)")?;
    assert_eq!(dest.import_documents(&path)?.todos, 1);
    Ok(())
}

#[test]
fn rejects_escaping_oversized_changed_and_linked_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let dir = root.join("todo-images");
    fs::create_dir(&dir)?;
    let bytes = png()?;
    let len = bytes.len();
    let name = png_name(&bytes);
    let file = dir.join(&name);
    fs::write(&file, &bytes)?;
    assert_eq!(read_png(root, &name, len)?, bytes);
    for bad in [
        format!("../{name}"),
        format!("..\\{name}"),
        format!("{name}:stream"),
        file.display().to_string(),
    ] {
        assert!(read_png(root, &bad, len).is_err());
    }
    assert!(read_png(root, &name, len + 1).is_err());
    assert!(read_png(root, &name, len - 1).is_err());
    fs::write(&file, vec![0; len])?;
    assert!(read_png(root, &name, len).is_err());
    fs::write(&file, &bytes)?;
    fs::hard_link(&file, root.join("outside"))?;
    assert!(read_png(root, &name, len).is_err());
    #[cfg(unix)]
    {
        fs::remove_file(&file)?;
        std::os::unix::fs::symlink(root.join("outside"), &file)?;
        assert!(read_png(root, &name, len).is_err());
    }
    Ok(())
}
