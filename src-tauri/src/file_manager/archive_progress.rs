use serde::Serialize;
use std::{
    io::{self, Read, Write},
    time::{Duration, Instant},
};
use tauri::ipc::Channel;

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArchiveProgress {
    bytes: u64,
    total_bytes: u64,
    entries: u64,
    total_entries: u64,
    current: String,
}

pub(super) struct Progress {
    channel: Option<Channel<ArchiveProgress>>,
    data: ArchiveProgress,
    sent: Instant,
}

impl Progress {
    pub(super) fn new(channel: Option<Channel<ArchiveProgress>>) -> Self {
        Self {
            channel,
            data: ArchiveProgress::default(),
            sent: Instant::now(),
        }
    }

    pub(super) fn start(&mut self, bytes: u64, entries: u64) {
        self.data.total_bytes = bytes;
        self.data.total_entries = entries;
        self.send(true);
    }

    pub(super) fn entry(&mut self, name: &str) {
        self.data.current = name.to_owned();
        self.send(false);
    }

    pub(super) fn advance(&mut self) {
        self.data.entries += 1;
        self.send(false);
    }

    pub(super) fn send(&mut self, force: bool) {
        if !force && self.sent.elapsed() < Duration::from_millis(125) {
            return;
        }
        if let Some(channel) = &self.channel {
            let _ = channel.send(self.data.clone());
        }
        self.sent = Instant::now();
    }

    pub(super) fn copy(&mut self, from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
        struct Meter<'a, W>(&'a mut Progress, &'a mut W);
        impl<W: Write> Write for Meter<'_, W> {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                let written = self.1.write(bytes)?;
                self.0.data.bytes += written as u64;
                self.0.send(false);
                Ok(written)
            }
            fn flush(&mut self) -> io::Result<()> {
                self.1.flush()
            }
        }
        io::copy(from, &mut Meter(self, to))?;
        Ok(())
    }
}
