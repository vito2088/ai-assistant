//! The optional private sidecar never travels with an exported PNG.
use super::{
    desktop_snapshot::DesktopFrame,
    drafts::Draft,
    native_capture::Selection,
    native_editor::{Mark, crop},
};
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

pub(super) fn save(
    path: &Path,
    flat: &[u8],
    frame: &DesktopFrame,
    s: Selection,
    marks: &[Mark],
) -> Result<()> {
    let mut local = marks.to_vec();
    for mark in &mut local {
        for (x, y) in &mut mark.points {
            *x -= s.x as f32;
            *y -= s.y as f32;
        }
    }
    let data = serde_json::to_vec(&local)?;
    ensure!(data.len() <= 8 << 20, "标注过多，仅保存合成图");
    let image = crop(frame, s).map_err(anyhow::Error::msg)?;
    ensure!(image.bgra.len() <= 160_000_000, "图片过大");
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    file.write_all(&Sha256::digest(flat))?;
    file.write_all(&(data.len() as u32).to_le_bytes())?;
    file.write_all(&data)?;
    file.write_all(&image.bgra)?;
    file.persist_noclobber(path.with_extension("layers"))?;
    Ok(())
}
pub(super) fn load(row: &Draft, root: &Path) -> Result<(DesktopFrame, Vec<Mark>)> {
    let bytes = row.read(root)?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?.into_rgba8();
    let (width, height) = image.dimensions();
    let mut frame = DesktopFrame {
        x: 0,
        y: 0,
        width,
        height,
        bgra: image.into_raw(),
    };
    let side = row.path.with_extension("layers");
    if !side.try_exists()? {
        for px in frame.bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        return Ok((frame, vec![]));
    }
    crate::services::transfer::ordinary(&side)?;
    let mut f = fs::File::open(side)?;
    let mut hash = [0u8; 32];
    f.read_exact(&mut hash)?;
    ensure!(hash[..] == Sha256::digest(&bytes)[..], "标注与截图不匹配");
    let mut size = [0; 4];
    f.read_exact(&mut size)?;
    let len = u32::from_le_bytes(size) as usize;
    ensure!(
        len <= 8 << 20 && f.metadata()?.len() == (36 + len + frame.bgra.len()) as u64,
        "图层大小异常"
    );
    let mut data = vec![0; len];
    f.read_exact(&mut data)?;
    let marks: Vec<Mark> = serde_json::from_slice(&data)?;
    ensure!(
        marks.iter().all(|m| m.visible()
            && !m.points.is_empty()
            && (0.0..=512.).contains(&m.width)
            && m.points
                .iter()
                .all(|(x, y)| x.abs() < 100000. && y.abs() < 100000.)),
        "标注格式异常"
    );
    f.read_exact(&mut frame.bgra)?;
    Ok((frame, marks))
}

#[test]
fn layer_round_trip_and_delete() -> Result<()> {
    let root = tempfile::tempdir()?;
    let frame = DesktopFrame {
        x: 0,
        y: 0,
        width: 4,
        height: 4,
        bgra: vec![255; 64],
    };
    let s = Selection {
        x: 1,
        y: 1,
        width: 2,
        height: 2,
    };
    let flat = crop(&frame, s).unwrap().png().unwrap();
    let path = super::save_copy(root.path(), &flat)?;
    let mark = Mark {
        tool: super::native_editor::Tool::Pen,
        points: vec![(2., 2.)],
        color: 1,
        width: 2.,
        text: String::new(),
    };
    save(&path, &flat, &frame, s, &[mark])?;
    let row = super::drafts::list(root.path(), false)?.pop().unwrap();
    let (image, marks) = load(&row, root.path())?;
    assert_eq!(image.bgra.len(), 16);
    assert_eq!(marks[0].points, vec![(1., 1.)]);
    assert_eq!(row.read(root.path())?, flat);
    row.delete(root.path(), false)?;
    assert!(!path.with_extension("layers").exists());
    Ok(())
}
