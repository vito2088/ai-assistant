//! Only process generated screenshot archive names and native MP4 recordings.
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub(super) path: PathBuf,
    pub bytes: u64,
    pub modified: SystemTime,
}

fn inspect(root: &Path, path: &Path, video: bool) -> Result<Draft> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .context("无效草稿")?;
    ensure!(path.parent() == Some(root), "无效目录");
    crate::services::transfer::ordinary(path)?;
    if video {
        ensure!(
            path.extension().is_some_and(|ext| ext == "mp4")
                && stem
                    .strip_prefix("capture-")
                    .is_some_and(|s| s.len() == 36 && uuid::Uuid::parse_str(s).is_ok()),
            "无效录屏"
        );
        let mut header = [0; 8];
        fs::File::open(path)?.read_exact(&mut header)?;
        ensure!(&header[4..] == b"ftyp", "无效录屏");
    } else {
        ensure!(
            path.extension().is_some_and(|ext| ext == "png")
                && stem.len() == 52
                && stem
                    .get(..16)
                    .is_some_and(
                        |s| s.bytes().enumerate().all(|(i, b)| if i == 8 || i == 15 {
                            b == b'-'
                        } else {
                            b.is_ascii_digit()
                        })
                    )
                && uuid::Uuid::parse_str(&stem[16..]).is_ok(),
            "无效草稿"
        );
    }
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.is_file() && !meta.is_symlink() && meta.len() > 0,
        "无效草稿"
    );
    Ok(Draft {
        path: path.to_owned(),
        bytes: meta.len(),
        modified: meta.modified()?,
    })
}

pub fn list(root: &Path, video: bool) -> Result<Vec<Draft>> {
    if !root.try_exists()? {
        return Ok(Vec::new());
    }
    crate::services::transfer::ordinary(root)?;
    let mut rows: Vec<_> = fs::read_dir(root)?
        .flatten()
        .filter_map(|e| inspect(root, &e.path(), video).ok())
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.modified));
    Ok(rows)
}

impl Draft {
    fn verify(&self, root: &Path, video: bool) -> Result<()> {
        crate::services::transfer::ordinary(root)?;
        ensure!(
            &inspect(root, &self.path, video)? == self,
            "草稿已变化，请刷新"
        );
        Ok(())
    }
    pub fn read(&self, root: &Path) -> Result<Vec<u8>> {
        self.verify(root, false)?;
        const MAX: u64 = 64 << 20;
        ensure!(self.bytes <= MAX, "草稿过大，请从文件管理中查看");
        let mut bytes = Vec::new();
        fs::File::open(&self.path)?
            .take(MAX + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 == self.bytes && bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "草稿格式无效"
        );
        let (w, h) =
            image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Png)
                .into_dimensions()?;
        ensure!(u64::from(w) * u64::from(h) <= 40_000_000, "草稿像素过多");
        Ok(bytes)
    }
    pub fn video(&self, root: &Path) -> Result<PathBuf> {
        self.verify(root, true)?;
        Ok(self.path.clone())
    }
    pub fn export_video(&self, root: &Path, to: &Path) -> Result<()> {
        ensure!(
            to.is_absolute()
                && to
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("mp4")),
            "请选择 MP4 文件名"
        );
        let source = self.video(root)?;
        let mut file = fs::File::open(source)?.take(self.bytes);
        let mut tmp = tempfile::NamedTempFile::new_in(to.parent().context("无效目录")?)?;
        ensure!(
            std::io::copy(&mut file, &mut tmp)? == self.bytes,
            "录屏大小已变化"
        );
        self.verify(root, true)?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(to)
            .context("另存失败，请选择未占用的文件名")?;
        Ok(())
    }
    pub fn delete(&self, root: &Path, video: bool) -> Result<()> {
        self.verify(root, video)?;
        if !video {
            match fs::remove_file(self.path.with_extension("layers")) {
                Err(e) if e.kind()!=std::io::ErrorKind::NotFound => return Err(e.into()),
                _=>{}
            }
        }
        fs::remove_file(&self.path)?;
        Ok(())
    }
}

pub fn export(bytes: &[u8], path: &Path) -> Result<()> {
    ensure!(
        path.is_absolute()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png")),
        "请选择 PNG 文件名"
    );
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().context("目录无效")?)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path)
        .context("无法保存，请检查文件名或选择未占用的位置")?;
    Ok(())
}

#[test]
fn archive_only_handles_its_own_unchanged_files() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(2, 2).write_to(&mut out, image::ImageFormat::Png)?;
    super::save_copy(path, out.get_ref())?;
    fs::write(path.join("other.png"), b"untouched")?;
    let rows = list(path, false)?;
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    let bytes = row.read(path)?;
    export(&bytes, &path.join("copy.png"))?;
    assert!(export(&bytes, &path.join("other.png")).is_err());
    assert!(row.delete(&path.join("sub"), false).is_err());
    fs::write(&row.path, b"changed")?;
    assert!(row.delete(path, false).is_err());
    let new = list(path, false)?;
    assert!(new[0].read(path).is_err());
    new[0].delete(path, false)?;
    assert_eq!(fs::read(path.join("other.png"))?, b"untouched");
    Ok(())
}

#[test]
fn recordings_filter_names_and_refuse_stale_or_overwritten_targets() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let generated = root.join(format!("capture-{}.mp4", uuid::Uuid::new_v4()));
    fs::write(&generated, b"0000ftypfake")?;
    fs::write(root.join("other.mp4"), b"0000ftypfake")?;
    fs::write(
        root.join(format!("capture-{}.mp4", uuid::Uuid::new_v4())),
        b"invalid!",
    )?;
    let rows = list(root, true)?;
    assert_eq!(rows.len(), 1);
    let item = &rows[0];
    assert!(item.read(root).is_err());
    let to = root.join("saved.mp4");
    item.export_video(root, &to)?;
    assert!(item.export_video(root, &to).is_err());
    fs::write(&generated, b"0000ftypmodified")?;
    assert!(item.delete(root, true).is_err());
    list(root, true)?[0].delete(root, true)?;
    assert!(root.join("other.mp4").exists() && to.exists());
    Ok(())
}
