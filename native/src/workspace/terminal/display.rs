use super::*;
use vt100::Color;

fn color(c: Color, default: u32) -> u32 {
    match c {
        Color::Default => default,
        Color::Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
        Color::Idx(n @ 0..=15) => [
            0x101725, 0xf07076, 0x74d399, 0xf7ca77, 0x7ba6ff, 0xc698ef, 0x59d6da, 0xced9ed,
            0x7584a1, 0xff979b, 0x98f9b3, 0xffe89e, 0x9cc3ff, 0xe3b8ff, 0x99f4f1, 0xffffff,
        ][n as usize],
        Color::Idx(n @ 16..=231) => {
            let n = n - 16;
            let channel = |v: u8| [0, 95, 135, 175, 215, 255][v as usize];
            u32::from_be_bytes([0, channel(n / 36), channel(n / 6 % 6), channel(n % 6)])
        }
        Color::Idx(n) => u32::from(8 + (n - 232) * 10) * 0x010101,
    }
}

pub(super) fn render(
    screen: &vt100::Screen,
    selection: Option<((u16, u16), (u16, u16))>,
    foreground: u32,
    background: u32,
) -> StyledText {
    let (rows, cols) = screen.size();
    let cursor =
        (!screen.hide_cursor() && screen.scrollback() == 0).then(|| screen.cursor_position());
    let mut text = String::new();
    let mut runs: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    for row in 0..rows {
        if row > 0 {
            text.push('\n')
        }
        let mut blanks = 0;
        for col in 0..cols {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let selected = selection.is_some_and(|(a, b)| a <= (row, col) && (row, col) <= b);
            let caret = cursor == Some((row, col));
            if !cell.has_contents()
                && cell.bgcolor() == Color::Default
                && !cell.inverse()
                && !caret
                && !selected
            {
                blanks += 1;
                continue;
            }
            text.extend(std::iter::repeat_n(' ', blanks));
            blanks = 0;
            let start = text.len();
            if cell.has_contents() {
                text.push_str(cell.contents())
            } else {
                text.push(' ')
            }
            let mut fg = color(cell.fgcolor(), foreground);
            let mut bg = color(cell.bgcolor(), background);
            if background == 0xf8fafc
                && cell.bgcolor() == Color::Default
                && let Color::Idx(n @ 0..=15) = cell.fgcolor()
            {
                fg = [
                    0x172033, 0xb52236, 0x087347, 0x825200, 0x174baf, 0x7c30a2, 0x006776, 0x495977,
                ][usize::from(n % 8)];
            }
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg)
            }
            if selected {
                fg = 0xffffff;
                bg = 0x275cb4;
            } else if caret {
                fg = background;
                bg = if background == 0xf8fafc {
                    0x275cb4
                } else {
                    0xaad8ff
                }
            }
            if fg == foreground && bg == background && !cell.bold() {
                continue;
            }
            let style = HighlightStyle {
                color: Some(rgb(fg).into()),
                background_color: (bg != background).then(|| rgb(bg).into()),
                font_weight: cell.bold().then_some(FontWeight::BOLD),
                ..Default::default()
            };
            if let Some((range, last)) = runs.last_mut()
                && range.end == start
                && *last == style
            {
                range.end = text.len();
            } else {
                runs.push((start..text.len(), style))
            }
        }
    }
    StyledText::new(text).with_highlights(runs)
}

pub(super) fn encode(key: &Keystroke, application: bool) -> Option<Vec<u8>> {
    let m = key.modifiers;
    if m.platform || m.function {
        return None;
    }
    let name = key.key.as_str();
    let modifier = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    if let Some(n) = name
        .strip_prefix('f')
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| (1..=12).contains(n))
    {
        let suffix = if modifier == 1 {
            String::new()
        } else {
            format!(";{modifier}")
        };
        let code = if n <= 4 {
            let prefix = if modifier == 1 {
                "O".to_string()
            } else {
                format!("[1{suffix}")
            };
            format!("\x1b{prefix}{}", ["P", "Q", "R", "S"][n - 1])
        } else {
            format!("\x1b[{}{suffix}~", [15, 17, 18, 19, 20, 21, 23, 24][n - 5])
        };
        return Some(code.into_bytes());
    }
    let arrow = match name {
        "up" => "A",
        "down" => "B",
        "right" => "C",
        "left" => "D",
        "home" => "H",
        "end" => "F",
        _ => "",
    };
    if !arrow.is_empty() {
        let prefix = if modifier != 1 {
            format!("\x1b[1;{modifier}")
        } else if application {
            "\x1bO".into()
        } else {
            "\x1b[".into()
        };
        return Some(format!("{prefix}{arrow}").into_bytes());
    }
    let mut bytes = match name {
        "enter" => vec![13],
        "escape" => vec![27],
        "tab" if m.shift => b"\x1b[Z".to_vec(),
        "tab" => vec![9],
        "backspace" => vec![127],
        "space" if m.control => vec![0],
        "space" => vec![32],
        "delete" => b"\x1b[3~".to_vec(),
        "insert" => b"\x1b[2~".to_vec(),
        "pageup" => b"\x1b[5~".to_vec(),
        "pagedown" => b"\x1b[6~".to_vec(),
        _ if m.control && name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic() => {
            vec![name.as_bytes()[0] & 31]
        }
        _ if m.control => return None,
        _ if key.key_char.is_none() && name.len() == 1 && name.is_ascii() => {
            let c = name.as_bytes()[0];
            vec![if m.shift { c.to_ascii_uppercase() } else { c }]
        }
        _ => key.key_char.as_ref()?.as_bytes().to_vec(),
    };
    if m.alt {
        bytes.insert(0, 27)
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::{Color, Keystroke, color, encode};
    #[test]
    fn function_keys() {
        let mut key = Keystroke::default();
        for (n, suffix) in [
            "OP", "OQ", "OR", "OS", "[15~", "[17~", "[18~", "[19~", "[20~", "[21~", "[23~", "[24~",
        ]
        .iter()
        .enumerate()
        {
            key.key = format!("f{}", n + 1);
            assert_eq!(
                encode(&key, false).unwrap(),
                format!("\x1b{suffix}").as_bytes()
            );
        }
        key.modifiers.shift = true;
        assert_eq!(encode(&key, false).unwrap(), b"\x1b[24;2~");
        key.key = "f1".into();
        assert_eq!(encode(&key, false).unwrap(), b"\x1b[1;2P");
    }
    #[test]
    fn colors_and_keys() {
        assert_eq!(color(Color::Idx(196), 0), 0xff0000);
        assert_eq!(color(Color::Idx(255), 0), 0xeeeeee);
        assert_eq!(color(Color::Rgb(10, 11, 12), 0), 0x0a0b0c);
        let mut key = Keystroke {
            key: "left".into(),
            ..Default::default()
        };
        assert_eq!(encode(&key, true).unwrap(), b"\x1bOD");
        key.modifiers.control = true;
        assert_eq!(encode(&key, false).unwrap(), b"\x1b[1;5D");
        key.key = "c".into();
        assert_eq!(encode(&key, false).unwrap(), [3]);
        key.modifiers.platform = true;
        assert_eq!(encode(&key, false), None);
    }
}
