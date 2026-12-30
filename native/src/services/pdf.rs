use anyhow::{Result, ensure};
use std::path::PathBuf;
pub(crate) struct Page {
    pub number: u32,
    pub count: u32,
    pub zoom: u32,
    pub width: f32,
    pub height: f32,
    pub png: Vec<u8>,
}
pub(crate) type Request = (u32, u32, async_channel::Sender<Result<Page>>);
pub(crate) type Session = async_channel::Sender<Request>;

pub(crate) fn open(path: PathBuf, width: f32) -> Session {
    let (tx, rx) = async_channel::bounded::<Request>(1);
    std::thread::spawn(move || {
        let Ok(first) = rx.recv_blocking() else {
            return;
        };
        if let Err(e) = run(path, width, &rx, &first) {
            let _ = first.2.try_send(Err(e));
        }
    });
    tx
}

#[cfg(windows)]
fn run(
    path: PathBuf,
    width: f32,
    rx: &async_channel::Receiver<Request>,
    first: &Request,
) -> Result<()> {
    use windows::{
        Data::Pdf::PdfDocument,
        Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
        Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    };
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    let _guard = Guard;
    let data = super::office::read_data(&path, 64 * 1024 * 1024, false)?;
    let input = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&input.GetOutputStreamAt(0)?)?;
    writer.WriteBytes(&data)?;
    ensure!(
        writer.StoreAsync()?.join()? as usize == data.len(),
        "PDF 读取不完整"
    );
    writer.DetachStream()?;
    drop(data);
    input.Seek(0)?;
    let document = PdfDocument::LoadFromStreamAsync(&input)?.join()?;
    let count = document.PageCount()?;
    ensure!(count > 0, "PDF 没有可显示的页面");
    let draw = |(n, zoom, reply): &Request| {
        let result = render(&document, count, *n, *zoom, width);
        let _ = reply.try_send(result);
    };
    draw(first);
    while let Ok(request) = rx.recv_blocking() {
        draw(&request);
    }
    Ok(())
}

#[cfg(windows)]
fn render(
    doc: &windows::Data::Pdf::PdfDocument,
    count: u32,
    number: u32,
    zoom: u32,
    base: f32,
) -> Result<Page> {
    use windows::{
        Data::Pdf::PdfPageRenderOptions,
        Graphics::Imaging::BitmapEncoder,
        Storage::Streams::{DataReader, InMemoryRandomAccessStream},
    };
    ensure!(
        (1..=count).contains(&number) && (50..=300).contains(&zoom),
        "页码或缩放比例超出范围"
    );
    let page = doc.GetPage(number - 1)?;
    let size = page.Size()?;
    let aspect = size.Height / size.Width;
    ensure!(aspect.is_finite() && aspect > 0., "PDF 页面尺寸无效");
    let width = (base * zoom as f32 / 100.).min(8192. / aspect);
    let height = width * aspect;
    let scale = 2f32
        .min(8192. / width.max(height))
        .min((16_000_000. / (width * height)).sqrt());
    let opts = PdfPageRenderOptions::new()?;
    opts.SetDestinationWidth((width * scale).max(1.) as u32)?;
    opts.SetDestinationHeight((height * scale).max(1.) as u32)?;
    opts.SetBitmapEncoderId(BitmapEncoder::PngEncoderId()?)?;
    let output = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&output, &opts)?
        .join()?;
    page.Close()?;
    let len = output.Size()?;
    ensure!((1..=80 * 1024 * 1024).contains(&len), "PDF 页面过大");
    let reader = DataReader::CreateDataReader(&output.GetInputStreamAt(0)?)?;
    ensure!(
        reader.LoadAsync(len as u32)?.join()? == len as u32,
        "页面读取不完整"
    );
    let mut png = vec![0; len as usize];
    reader.ReadBytes(&mut png)?;
    Ok(Page {
        number,
        count,
        zoom,
        width,
        height,
        png,
    })
}
#[cfg(not(windows))]
fn run(_: PathBuf, _: f32, _: &async_channel::Receiver<Request>, _: &Request) -> Result<()> {
    anyhow::bail!("仅支持 Windows PDF 预览")
}
