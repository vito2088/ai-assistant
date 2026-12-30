//! Shared annotation model and CPU-readable Direct2D export, independent of WebViews.
use super::{desktop_snapshot::DesktopFrame, native_capture::Selection};
use windows::{
    core::w,
    Win32::{
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Imaging::*,
        },
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
    },
};
use windows_numerics::Vector2;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Tool {
    Select,
    Pen,
    Arrow,
    Rectangle,
    Ellipse,
    Text,
    Mosaic,
    Step,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Mark {
    pub tool: Tool,
    pub points: Vec<(f32, f32)>,
    pub color: u32,
    pub width: f32,
    pub text: String,
}
impl Mark {
    pub fn visible(&self) -> bool {
        let (Some(a), Some(b)) = (self.points.first(), self.points.last()) else {
            return false;
        };
        match self.tool {
            Tool::Arrow => (b.0 - a.0).hypot(b.1 - a.1) >= 2.0,
            Tool::Rectangle | Tool::Ellipse | Tool::Mosaic => {
                (b.0 - a.0).abs() >= 1.0 && (b.1 - a.1).abs() >= 1.0
            }
            Tool::Select => false,
            _ => true,
        }
    }
}

/// Snap before clipping, then shorten along the same ray to preserve the angle/aspect ratio.
pub fn endpoint(
    tool: Tool,
    start: (f32, f32),
    p: (f32, f32),
    bounds: Selection,
    shift: bool,
) -> (f32, f32) {
    if tool != Tool::Arrow && (!shift || !matches!(tool, Tool::Rectangle | Tool::Ellipse)) {
        return (
            p.0.clamp(bounds.x as f32, (bounds.x + bounds.width) as f32),
            p.1.clamp(bounds.y as f32, (bounds.y + bounds.height) as f32),
        );
    }
    let (mut dx, mut dy) = (p.0 - start.0, p.1 - start.1);
    if shift {
        if tool == Tool::Arrow {
            let angle =
                (dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
            let length = dx.hypot(dy);
            dx = length * angle.cos();
            dy = length * angle.sin();
        } else if matches!(tool, Tool::Rectangle | Tool::Ellipse) {
            let side = dx.abs().max(dy.abs());
            dx = if dx < 0.0 { -side } else { side };
            dy = if dy < 0.0 { -side } else { side };
        }
    }
    let mut ratio = 1.0_f32;
    for (delta, origin, low, high) in [
        (
            dx,
            start.0,
            bounds.x as f32,
            (bounds.x + bounds.width) as f32,
        ),
        (
            dy,
            start.1,
            bounds.y as f32,
            (bounds.y + bounds.height) as f32,
        ),
    ] {
        if delta > 0.0 {
            ratio = ratio.min((high - origin) / delta);
        } else if delta < 0.0 {
            ratio = ratio.min((low - origin) / delta);
        }
    }
    (start.0 + dx * ratio.max(0.0), start.1 + dy * ratio.max(0.0))
}

fn arrow_head(a: (f32, f32), b: (f32, f32), width: f32) -> Option<[(f32, f32); 3]> {
    let length = (b.0 - a.0).hypot(b.1 - a.1);
    if length < 2.0 {
        return None;
    }
    let (ux, uy) = ((b.0 - a.0) / length, (b.1 - a.1) / length);
    let head = (width * 3.5 + 5.0).min(length * 0.6);
    let half = (width * 1.65 + 1.0).min(length * 0.26);
    let base = (b.0 - head * ux, b.1 - head * uy);
    Some([
        b,
        (base.0 - half * uy, base.1 + half * ux),
        (base.0 + half * uy, base.1 - half * ux),
    ])
}
#[derive(Default)]
pub struct History {
    pub marks: Vec<Mark>,
    pub redo: Vec<Mark>,
}
impl History {
    pub fn push(&mut self, mark: Mark) {
        self.marks.push(mark);
        self.redo.clear();
    }
    pub fn undo(&mut self) {
        if let Some(mark) = self.marks.pop() {
            self.redo.push(mark);
        }
    }
    pub fn redo(&mut self) {
        if let Some(mark) = self.redo.pop() {
            self.marks.push(mark);
        }
    }
}
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}
impl Image {
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let mut rgba = self.bgra.clone();
        for p in rgba.chunks_exact_mut(4) {
            p.swap(0, 2);
            p[3] = 255;
        }
        super::desktop_snapshot::encode(&rgba, self.width, self.height)
    }
}
pub fn point(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
pub fn area(x: f32, y: f32, width: f32, height: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    }
}
pub fn color(rgb: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 255) as f32 / 255.0,
        g: ((rgb >> 8) & 255) as f32 / 255.0,
        b: (rgb & 255) as f32 / 255.0,
        a: 1.0,
    }
}
pub unsafe fn brush(target: &ID2D1RenderTarget, rgb: u32) -> Result<ID2D1SolidColorBrush, String> {
    target
        .CreateSolidColorBrush(&color(rgb), None)
        .map_err(|e| e.to_string())
}
pub unsafe fn text_format(size: f32, center: bool) -> Result<IDWriteTextFormat, String> {
    let factory: IDWriteFactory =
        DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).map_err(|e| e.to_string())?;
    let f = factory
        .CreateTextFormat(
            w!("Microsoft YaHei UI"),
            None,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("zh-CN"),
        )
        .map_err(|e| e.to_string())?;
    if center {
        f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)
            .map_err(|e| e.to_string())?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
            .map_err(|e| e.to_string())?;
    } else {
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)
            .map_err(|e| e.to_string())?;
    }
    Ok(f)
}
pub unsafe fn bitmap(
    target: &ID2D1RenderTarget,
    frame: &DesktopFrame,
) -> Result<ID2D1Bitmap, String> {
    target
        .CreateBitmap(
            D2D_SIZE_U {
                width: frame.width,
                height: frame.height,
            },
            Some(frame.bgra.as_ptr().cast()),
            frame.width * 4,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            },
        )
        .map_err(|e| e.to_string())
}

pub unsafe fn draw_mark(
    target: &ID2D1RenderTarget,
    frame: &DesktopFrame,
    mark: &Mark,
    offset: (f32, f32),
) -> Result<(), String> {
    let Some(first) = mark.points.first() else {
        return Ok(());
    };
    let last = mark.points.last().unwrap();
    let a = (first.0 - offset.0, first.1 - offset.1);
    let b = (last.0 - offset.0, last.1 - offset.1);
    let rect = area(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    );
    let ink = brush(target, mark.color)?;
    match mark.tool {
        Tool::Select => {}
        Tool::Rectangle => target.DrawRectangle(&rect, &ink, mark.width, None),
        Tool::Ellipse => target.DrawEllipse(
            &D2D1_ELLIPSE {
                point: point((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
                radiusX: rect.right - rect.left,
                radiusY: rect.bottom - rect.top,
            }
            .half(),
            &ink,
            mark.width,
            None,
        ),
        Tool::Text => {
            let format = text_format(mark.width * 5.0 + 16.0, false)?;
            target.DrawText(
                &mark.text.encode_utf16().collect::<Vec<_>>(),
                &format,
                &area(
                    a.0,
                    a.1,
                    frame.width as f32 + offset.0,
                    frame.height as f32 + offset.1,
                ),
                &ink,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Tool::Step => {
            let radius = mark.width * 2.0 + 14.0;
            target.FillEllipse(
                &D2D1_ELLIPSE {
                    point: point(a.0, a.1),
                    radiusX: radius,
                    radiusY: radius,
                },
                &ink,
            );
            let white = brush(target, 0xffffff)?;
            let format = text_format(radius, true)?;
            target.DrawText(
                &mark.text.encode_utf16().collect::<Vec<_>>(),
                &format,
                &area(a.0 - radius, a.1 - radius, 2.0 * radius, 2.0 * radius),
                &white,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Tool::Mosaic => {
            let x = first.0.min(last.0).clamp(0.0, frame.width as f32) as u32;
            let y = first.1.min(last.1).clamp(0.0, frame.height as f32) as u32;
            let w = ((first.0 - last.0).abs() as u32).min(frame.width - x);
            let h = ((first.1 - last.1).abs() as u32).min(frame.height - y);
            if w == 0 || h == 0 {
                return Ok(());
            }
            let pw = w.div_ceil(18).max(1);
            let ph = h.div_ceil(18).max(1);
            let mut pixels = Vec::with_capacity((pw * ph * 4) as usize);
            for yy in 0..ph {
                for xx in 0..pw {
                    let sx = (x + ((xx as f32 + 0.5) * w as f32 / pw as f32) as u32)
                        .min(frame.width - 1);
                    let sy = (y + ((yy as f32 + 0.5) * h as f32 / ph as f32) as u32)
                        .min(frame.height - 1);
                    let at = ((sy * frame.width + sx) * 4) as usize;
                    pixels.extend_from_slice(&frame.bgra[at..at + 4]);
                }
            }
            let pixel = target
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: pw,
                        height: ph,
                    },
                    Some(pixels.as_ptr().cast()),
                    pw * 4,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_IGNORE,
                        },
                        dpiX: 96.0,
                        dpiY: 96.0,
                    },
                )
                .map_err(|e| e.to_string())?;
            target.DrawBitmap(
                &pixel,
                Some(&rect),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
            );
        }
        Tool::Pen | Tool::Arrow => {
            let factory = target.GetFactory().map_err(|e| e.to_string())?;
            let style = factory
                .CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES {
                        startCap: D2D1_CAP_STYLE_ROUND,
                        endCap: D2D1_CAP_STYLE_ROUND,
                        lineJoin: D2D1_LINE_JOIN_ROUND,
                        ..Default::default()
                    },
                    None,
                )
                .map_err(|e| e.to_string())?;
            if mark.tool == Tool::Arrow {
                if let Some([tip, left, right]) = arrow_head(a, b, mark.width) {
                    target.DrawLine(
                        point(a.0, a.1),
                        point((left.0 + right.0) / 2.0, (left.1 + right.1) / 2.0),
                        &ink,
                        mark.width.min((b.0 - a.0).hypot(b.1 - a.1) * 0.2),
                        &style,
                    );
                    let path = factory.CreatePathGeometry().map_err(|e| e.to_string())?;
                    let sink = path.Open().map_err(|e| e.to_string())?;
                    sink.BeginFigure(point(tip.0, tip.1), D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLine(point(left.0, left.1));
                    sink.AddLine(point(right.0, right.1));
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close().map_err(|e| e.to_string())?;
                    target.FillGeometry(&path, &ink, None);
                }
            } else {
                if mark.points.len() == 1 {
                    target.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: point(a.0, a.1),
                            radiusX: mark.width / 2.0,
                            radiusY: mark.width / 2.0,
                        },
                        &ink,
                    );
                }
                for pair in mark.points.windows(2) {
                    target.DrawLine(
                        point(pair[0].0 - offset.0, pair[0].1 - offset.1),
                        point(pair[1].0 - offset.0, pair[1].1 - offset.1),
                        &ink,
                        mark.width,
                        &style,
                    );
                }
            }
        }
    }
    Ok(())
}
trait HalfEllipse {
    fn half(self) -> Self;
}
impl HalfEllipse for D2D1_ELLIPSE {
    fn half(mut self) -> Self {
        self.radiusX /= 2.0;
        self.radiusY /= 2.0;
        self
    }
}

fn validate(frame: &DesktopFrame, s: Selection) -> Result<(), String> {
    if s.width < 2
        || s.height < 2
        || s.x >= frame.width
        || s.y >= frame.height
        || s.width > frame.width - s.x
        || s.height > frame.height - s.y
    {
        return Err("无效截图选区".into());
    }
    Ok(())
}
pub fn crop(frame: &DesktopFrame, s: Selection) -> Result<Image, String> {
    validate(frame, s)?;
    let mut bytes = Vec::with_capacity((s.width * s.height * 4) as usize);
    for row in s.y..s.y + s.height {
        let at = ((row * frame.width + s.x) * 4) as usize;
        bytes.extend_from_slice(&frame.bgra[at..at + (s.width * 4) as usize]);
    }
    for pixel in bytes.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Ok(Image {
        width: s.width,
        height: s.height,
        bgra: bytes,
    })
}
pub unsafe fn render(frame: &DesktopFrame, s: Selection, marks: &[Mark]) -> Result<Image, String> {
    if marks.is_empty() {
        return crop(frame, s);
    }
    validate(frame, s)?;
    let wic: IWICImagingFactory =
        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| e.to_string())?;
    let image = wic
        .CreateBitmap(
            s.width,
            s.height,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnLoad,
        )
        .map_err(|e| e.to_string())?;
    let factory: ID2D1Factory =
        D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).map_err(|e| e.to_string())?;
    let target = factory
        .CreateWicBitmapRenderTarget(
            &image,
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
    let base = bitmap(&target, frame)?;
    target.BeginDraw();
    target.DrawBitmap(
        &base,
        Some(&area(
            -(s.x as f32),
            -(s.y as f32),
            frame.width as f32,
            frame.height as f32,
        )),
        1.0,
        D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        None,
    );
    for mark in marks {
        draw_mark(&target, frame, mark, (s.x as f32, s.y as f32))?;
    }
    target.EndDraw(None, None).map_err(|e| e.to_string())?;
    let lock = image
        .Lock(
            &WICRect {
                X: 0,
                Y: 0,
                Width: s.width as i32,
                Height: s.height as i32,
            },
            WICBitmapLockRead.0 as u32,
        )
        .map_err(|e| e.to_string())?;
    let stride = lock.GetStride().map_err(|e| e.to_string())? as usize;
    let mut size = 0;
    let mut ptr = std::ptr::null_mut();
    lock.GetDataPointer(&mut size, &mut ptr)
        .map_err(|e| e.to_string())?;
    if ptr.is_null() || (size as usize) < stride * s.height as usize {
        return Err("无法读取标注图像".into());
    }
    let source = std::slice::from_raw_parts(ptr, size as usize);
    let mut output = Vec::with_capacity((s.width * s.height * 4) as usize);
    for row in 0..s.height as usize {
        output.extend_from_slice(&source[row * stride..row * stride + s.width as usize * 4]);
    }
    for pixel in output.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Ok(Image {
        width: s.width,
        height: s.height,
        bgra: output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constrained_marks_keep_angles_and_aspect_ratio_at_selection_edges() {
        let r = Selection {
            x: 10,
            y: 20,
            width: 100,
            height: 80,
        };
        let square = endpoint(Tool::Rectangle, (60.0, 60.0), (150.0, 70.0), r, true);
        assert_eq!(square, (100.0, 100.0));
        let circle = endpoint(Tool::Ellipse, (60.0, 60.0), (-50.0, 50.0), r, true);
        assert_eq!(circle, (20.0, 20.0));
        let diagonal = endpoint(Tool::Arrow, (60.0, 60.0), (200.0, 180.0), r, true);
        assert!((diagonal.0 - 100.0).abs() < 0.01 && (diagonal.1 - 100.0).abs() < 0.01);
        let horizontal = endpoint(Tool::Arrow, (60.0, 60.0), (100.0, 65.0), r, true);
        assert!((horizontal.1 - 60.0).abs() < 0.01);
        for tool in [
            Tool::Pen,
            Tool::Arrow,
            Tool::Rectangle,
            Tool::Ellipse,
            Tool::Mosaic,
        ] {
            let p = endpoint(tool, (60.0, 60.0), (500.0, -500.0), r, false);
            assert!(p.0 >= 10.0 && p.0 <= 110.0 && p.1 >= 19.999 && p.1 <= 100.0);
        }
    }
    #[test]
    fn arrow_heads_stay_proportional_and_empty_shapes_do_not_enter_history() {
        for end in [
            (4.0, 0.0),
            (-4.0, 0.0),
            (0.0, 4.0),
            (3.0, -3.0),
            (100.0, 80.0),
        ] {
            let [tip, left, right] = arrow_head((0.0, 0.0), end, 12.0).unwrap();
            let length = end.0.hypot(end.1);
            assert_eq!(tip, end);
            for p in [left, right] {
                assert!((p.0 - tip.0).hypot(p.1 - tip.1) < length);
            }
        }
        for tool in [Tool::Arrow, Tool::Rectangle, Tool::Ellipse, Tool::Mosaic] {
            let mark = Mark {
                tool,
                points: vec![(10.0, 10.0), (10.0, 10.0)],
                color: 0,
                width: 4.0,
                text: String::new(),
            };
            assert!(!mark.visible());
        }
    }
    #[test]
    fn export_renders_solid_arrowheads_without_short_arrow_spikes() {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let frame = DesktopFrame {
                x: 0,
                y: 0,
                width: 200,
                height: 150,
                bgra: [255, 255, 255, 255].repeat(200 * 150),
            };
            let selection = Selection {
                x: 0,
                y: 0,
                width: 200,
                height: 150,
            };
            let mark = |a, b, width| Mark {
                tool: Tool::Arrow,
                points: vec![a, b],
                color: 0x00ff00,
                width,
                text: String::new(),
            };
            let image =
                render(&frame, selection, &[mark((70.0, 60.0), (170.0, 60.0), 4.0)]).unwrap();
            let pixel = |image: &Image, x: usize, y: usize| {
                image.bgra[(y * 200 + x) * 4..(y * 200 + x) * 4 + 3].to_vec()
            };
            assert_eq!(pixel(&image, 158, 63), [0, 255, 0]);
            let short = render(
                &frame,
                selection,
                &[mark((50.0, 100.0), (54.0, 100.0), 12.0)],
            )
            .unwrap();
            assert_eq!(pixel(&short, 40, 100), [255, 255, 255]);
            assert!(short
                .bgra
                .chunks_exact(4)
                .any(|p| p[0] < 200 && p[1] == 255 && p[2] < 200));
            CoUninitialize();
        }
    }
    #[test]
    fn annotated_export_keeps_crop_coordinates_and_renders_every_tool() {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let frame = DesktopFrame {
                x: -400,
                y: 100,
                width: 320,
                height: 220,
                bgra: [32, 96, 192, 255].repeat(320 * 220),
            };
            let selection = Selection {
                x: 40,
                y: 20,
                width: 240,
                height: 180,
            };
            for tool in [
                Tool::Pen,
                Tool::Arrow,
                Tool::Rectangle,
                Tool::Ellipse,
                Tool::Text,
                Tool::Step,
            ] {
                let mark = Mark {
                    tool,
                    points: vec![(70.0, 60.0), (200.0, 150.0)],
                    color: 0x00ff00,
                    width: 4.0,
                    text: "原生 Test 1".into(),
                };
                let image = render(&frame, selection, &[mark]).unwrap();
                assert_eq!((image.width, image.height), (240, 180));
                assert_eq!(
                    &image.bgra[..4],
                    &[32, 96, 192, 255],
                    "background offset: {tool:?}"
                );
                assert!(
                    image
                        .bgra
                        .chunks_exact(4)
                        .any(|p| p[1] > 150 && p[0] < 25 && p[2] < 25),
                    "missing mark: {tool:?}"
                );
                assert!(image.bgra.chunks_exact(4).all(|p| p[3] == 255));
            }
            let mut gradient = frame;
            for (i, p) in gradient.bgra.chunks_exact_mut(4).enumerate() {
                p[0] = (i % 320) as u8;
                p[1] = (i / 320) as u8;
            }
            let mark = Mark {
                tool: Tool::Mosaic,
                points: vec![(70.0, 60.0), (200.0, 150.0)],
                color: 0,
                width: 4.0,
                text: String::new(),
            };
            let mosaic = render(&gradient, selection, &[mark]).unwrap();
            let at = ((65 - 20) * 240 + (75 - 40)) * 4;
            assert_eq!(&mosaic.bgra[at..at + 4], &mosaic.bgra[at + 4..at + 8]);
            assert_ne!(
                &mosaic.bgra[at..at + 4],
                &crop(&gradient, selection).unwrap().bgra[at..at + 4]
            );
            CoUninitialize();
        }
    }
    #[test]
    fn undo_redo_and_new_mark_replace_the_redo_branch() {
        let mark = Mark {
            tool: Tool::Pen,
            points: vec![(1.0, 1.0)],
            color: 0xff0000,
            width: 2.0,
            text: String::new(),
        };
        let mut h = History::default();
        h.push(mark.clone());
        h.undo();
        assert!(h.marks.is_empty());
        h.redo();
        assert_eq!(h.marks.len(), 1);
        h.undo();
        h.push(mark);
        assert!(h.redo.is_empty());
    }
    #[test]
    fn crop_uses_physical_top_down_pixels() {
        let f = DesktopFrame {
            x: -10,
            y: 0,
            width: 3,
            height: 2,
            bgra: (0..24).collect(),
        };
        let i = crop(
            &f,
            Selection {
                x: 1,
                y: 0,
                width: 2,
                height: 2,
            },
        )
        .unwrap();
        assert_eq!(
            i.bgra,
            [4, 5, 6, 255, 8, 9, 10, 255, 16, 17, 18, 255, 20, 21, 22, 255]
        );
    }
}
