use base64::{engine::general_purpose::STANDARD, Engine};
use std::mem::size_of;
use windows::{
    core::HSTRING,
    Win32::{
        Foundation::SIZE,
        Graphics::Gdi::{
            DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP,
        },
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY},
    },
};

pub(super) fn load(
    sources: Vec<(String, String)>,
    channel: tauri::ipc::Channel<Vec<(String, String)>>,
) {
    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() {
        return;
    }
    for chunk in sources.chunks(12) {
        let batch: Vec<_> = chunk
            .iter()
            .filter_map(|(id, path)| {
                let icon = id
                    .strip_prefix("start:")
                    .and_then(|app| shell_icon(&format!(r"shell:AppsFolder\{app}")))
                    .or_else(|| local_icon(path))?;
                Some((id.clone(), icon))
            })
            .collect();
        if !batch.is_empty() && channel.send(batch).is_err() {
            break;
        }
    }
    unsafe { CoUninitialize() };
}

fn local_icon(raw: &str) -> Option<String> {
    let path = raw
        .rsplit_once(',')
        .filter(|(_, index)| index.trim().parse::<i32>().is_ok())
        .map_or(raw, |(file, _)| file)
        .trim()
        .trim_matches('"');
    if !matches!(
        path.as_bytes(),
        [b'a'..=b'z' | b'A'..=b'Z', b':', b'\\', ..]
    ) {
        return None;
    }
    shell_icon(path)
}

fn shell_icon(path: &str) -> Option<String> {
    let item: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }.ok()?;
    let bitmap = unsafe { item.GetImage(SIZE { cx: 48, cy: 48 }, SIIGBF_ICONONLY) }.ok()?;
    let png = encode_icon(bitmap);
    unsafe {
        let _ = DeleteObject(bitmap.into());
    }
    png
}

fn encode_icon(bitmap: HBITMAP) -> Option<String> {
    let mut info = BITMAP::default();
    if unsafe {
        GetObjectW(
            bitmap.into(),
            size_of::<BITMAP>() as i32,
            Some((&mut info as *mut BITMAP).cast()),
        )
    } == 0
    {
        return None;
    }
    let (width, height) = (info.bmWidth, info.bmHeight);
    if !(1..=256).contains(&width) || !(1..=256).contains(&height) {
        return None;
    }
    let mut format = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    unsafe {
        let dc = GetDC(None);
        if dc.is_invalid() {
            return None;
        }
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut format,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        if rows != height {
            return None;
        }
    }
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        let alpha = u16::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for c in &mut pixel[..3] {
                *c = (u16::from(*c) * 255 / alpha).min(255) as u8;
            }
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .ok()?
        .write_image_data(&pixels)
        .ok()?;
    Some(STANDARD.encode(bytes))
}

#[test]
fn local_windows_icon_renders_as_png() {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    let icon = local_icon(&format!(
        r#""{}\explorer.exe",0"#,
        std::env::var("SystemRoot").unwrap()
    ));
    unsafe { CoUninitialize() };
    assert!(icon.unwrap().starts_with("iVBOR"));
}
