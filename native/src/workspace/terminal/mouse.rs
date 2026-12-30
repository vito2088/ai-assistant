use super::*;
use vt100::{MouseProtocolEncoding as Encoding, MouseProtocolMode as Mode};

type Cell = (u16, u16);
#[derive(Default)]
pub(super) struct Mouse {
    drag: Option<(i64, u16)>,
    range: Option<((i64, u16), (i64, u16))>,
    last: Option<Cell>,
    pressed: Option<u8>,
}
impl Mouse {
    pub fn has_selection(&self) -> bool {
        self.range.is_some()
    }
    pub fn selection(&self, screen: &vt100::Screen) -> Option<(Cell, Cell)> {
        let ((a, c), (b, x)) = self.range?;
        let (rows, cols) = screen.size();
        let off = screen.scrollback() as i64;
        if b + off < 0 || a + off >= i64::from(rows) {
            return None;
        }
        Some((
            if a + off < 0 {
                (0, 0)
            } else {
                ((a + off) as u16, c)
            },
            if b + off >= i64::from(rows) {
                (rows - 1, cols - 1)
            } else {
                ((b + off) as u16, x)
            },
        ))
    }
    pub fn clear(&mut self) {
        self.drag = None;
        self.range = None
    }
    pub fn copy(&self, screen: &vt100::Screen) -> String {
        if let Some(((r, c), (y, x))) = self.range {
            let mut view = screen.clone();
            let (height, width) = view.size();
            let mut text = String::new();
            let mut current = r;
            while current <= y {
                view.set_scrollback((-current).max(0) as usize);
                let start = current + view.scrollback() as i64;
                if !(0..i64::from(height)).contains(&start) {
                    break;
                }
                for row in start as u16..height {
                    if current > y {
                        break;
                    }
                    let first = if current == r { c } else { 0 };
                    let last = if current == y { x + 1 } else { width };
                    text.push_str(&view.contents_between(row, first, row, last));
                    if current < y && !view.row_wrapped(row) {
                        text.push('\n')
                    }
                    current += 1;
                }
            }
            text
        } else {
            screen.contents()
        }
    }
    fn select(&mut self, cell: (i64, u16)) {
        if let Some(start) = self.drag {
            self.range = (start != cell).then_some((start.min(cell), start.max(cell)));
        }
    }
}
fn encode(enc: Encoding, (row, col): Cell, code: u8, release: bool) -> Option<Vec<u8>> {
    let (x, y) = (col + 1, row + 1);
    if enc == Encoding::Sgr {
        return Some(
            format!("\x1b[<{code};{x};{y}{}", if release { 'm' } else { 'M' }).into_bytes(),
        );
    }
    let mut bytes = vec![27, b'[', b'M', 32 + if release { 3 } else { code }];
    for pos in [x, y] {
        if enc == Encoding::Utf8 {
            bytes.extend_from_slice(
                char::from_u32(32 + u32::from(pos))?
                    .encode_utf8(&mut [0; 4])
                    .as_bytes(),
            );
        } else {
            bytes.push(u8::try_from(pos + 32).ok()?)
        }
    }
    Some(bytes)
}
#[derive(Clone, Copy)]
pub(super) enum EventKind {
    Down(u8),
    Up(u8),
    Move,
    Wheel(bool),
}
impl Tab {
    fn cell_at(&self, p: Point<Pixels>, display: preferences::Display, cx: &App) -> Cell {
        let origin = self.scroll.bounds().origin + self.scroll.offset();
        let size = self.screen.screen().size();
        let width = advance(cx, display.font_size as f32);
        let row = (f32::from(p.y - origin.y - px(13.)) / display.line_height()) as u16;
        let col = (f32::from(p.x - origin.x - px(13.)) / width) as u16;
        let row = row.min(size.0 - 1);
        let col = col.min(size.1 - 1);
        if self
            .screen
            .screen()
            .cell(row, col)
            .is_some_and(|c| c.is_wide_continuation())
        {
            (row, col.saturating_sub(1))
        } else {
            (row, col)
        }
    }
}
pub(super) fn advance(cx: &App, font_size: f32) -> f32 {
    let text = cx.text_system();
    text.advance(
        text.resolve_font(&gpui::font("Consolas")),
        px(font_size),
        'M',
    )
    .map(|s| f32::from(s.width))
    .unwrap_or(8.)
    .max(1.)
}
impl Workspace {
    pub(super) fn terminal_pointer(
        &mut self,
        id: u64,
        p: Point<Pixels>,
        event: EventKind,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        use EventKind::*;
        let Some(t) = self.terminals.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        let cell = t.cell_at(p, self.terminals.display, cx);
        let screen = t.screen.screen();
        let absolute = (i64::from(cell.0) - screen.scrollback() as i64, cell.1);
        let mode = screen.mouse_protocol_mode();
        let encoding = screen.mouse_protocol_encoding();
        let m = &mut t.mouse;
        let local = shift || mode == Mode::None || screen.scrollback() > 0 || t.end.is_some();
        match event {
            Down(0) if local => {
                m.clear();
                m.drag = Some(absolute);
                m.pressed = None;
                cx.notify();
                return;
            }
            Move | Up(0) if m.drag.is_some() => {
                m.select(absolute);
                if matches!(event, Up(_)) {
                    m.drag = None
                }
                cx.notify();
                return;
            }
            Wheel(up) if local => {
                let offset = screen.scrollback();
                t.screen.screen_mut().set_scrollback(if up {
                    (offset + 3).min(self.terminals.display.scrollback)
                } else {
                    offset.saturating_sub(3)
                });
                m.select((
                    i64::from(cell.0) - t.screen.screen().scrollback() as i64,
                    cell.1,
                ));
                cx.stop_propagation();
                cx.notify();
                return;
            }
            _ => {}
        }
        if mode == Mode::None || t.end.is_some() {
            return;
        }
        let (code, release) = match event {
            Down(b) if !local => {
                m.clear();
                m.pressed = Some(b);
                (b, false)
            }
            Up(b) if m.pressed == Some(b) => {
                m.pressed = None;
                if mode == Mode::Press {
                    return;
                }
                (b, true)
            }
            Move if !local
                && m.last != Some(cell)
                && (mode == Mode::AnyMotion
                    || (mode == Mode::ButtonMotion && m.pressed.is_some())) =>
            {
                (32 + m.pressed.unwrap_or(3), false)
            }
            Wheel(up) => {
                cx.stop_propagation();
                (if up { 64 } else { 65 }, false)
            }
            _ => return,
        };
        m.last = Some(cell);
        if let Some(bytes) = encode(encoding, cell, code, release) {
            self.send_key(id, bytes, cx);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Encoding, Mouse, encode};
    #[test]
    fn mouse_coordinates_and_release() {
        assert_eq!(
            encode(Encoding::Sgr, (2, 4), 0, true).unwrap(),
            b"\x1b[<0;5;3m"
        );
        assert_eq!(
            encode(Encoding::Default, (2, 4), 0, true).unwrap(),
            b"\x1b[M#%#"
        );
        assert!(encode(Encoding::Default, (2, 239), 0, false).is_none());
        assert!(encode(Encoding::Utf8, (2, 239), 0, false).is_some());
    }
    #[test]
    fn selection_across_scroll() {
        let mut parser = vt100::Parser::new(2, 10, 10);
        parser.process(b"abc\r\ndef\r\nghi\r\njkl");
        let mut mouse = Mouse {
            drag: Some((-2, 1)),
            ..Default::default()
        };
        mouse.select((1, 1));
        assert_eq!(mouse.copy(parser.screen()), "bc\ndef\nghi\njk");
        assert_eq!(mouse.selection(parser.screen()), Some(((0, 0), (1, 1))));
    }
    #[test]
    fn backwards_selection() {
        let mut p = vt100::Parser::default();
        p.process(b"hello world");
        let mut m = Mouse {
            drag: Some((0, 4)),
            ..Default::default()
        };
        m.select((0, 1));
        assert_eq!(m.copy(p.screen()), "ello");
        m.clear();
        assert_eq!(m.copy(p.screen()), "hello world")
    }
}
