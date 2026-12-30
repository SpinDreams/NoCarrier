//! Drawing a message that has ANSI codes, as an 80 column terminal would, into rows of coloured text. Codes that do more
//! than colour, move and clear are left out, so a message can never do anything but show.

use serde::Serialize;
use std::collections::BTreeMap;

const WIDTH: usize = 80;
/// How far down a code can move. The text itself can be longer.
const MOST_ROWS: usize = 10_000;

/// Letters in one colour. `f` and `b` are the PC's sixteen colours, by ANSI's numbers: 1 is red, 9 bright red.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Span {
    pub t: String,
    pub f: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    Text,
    /// Boxes and blocks, which only join up in the PC's own font.
    Pc,
    /// Colours, on a black screen.
    Ansi,
}

#[derive(Debug, Clone, Serialize)]
pub struct Drawn {
    pub look: Look,
    pub rows: Vec<Vec<Span>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Colour {
    f: u8,
    b: u8,
    bold: bool,
    swap: bool,
}

const NORMAL: Colour = Colour { f: 7, b: 0, bold: false, swap: false };

impl Colour {
    fn seen(self) -> (u8, u8) {
        let f = if self.bold && self.f < 8 { self.f + 8 } else { self.f };
        if self.swap { (self.b, f) } else { (f, self.b) }
    }

    fn change(&mut self, codes: &[usize]) {
        let mut codes = codes.iter().copied();
        while let Some(n) = codes.next() {
            match n {
                0 => *self = NORMAL,
                1 => self.bold = true,
                2 | 22 => self.bold = false,
                7 => self.swap = true,
                27 => self.swap = false,
                30..=37 => self.f = n as u8 - 30,
                39 => self.f = NORMAL.f,
                40..=47 => self.b = n as u8 - 40,
                49 => self.b = NORMAL.b,
                90..=97 => self.f = n as u8 - 82,
                100..=107 => self.b = n as u8 - 92,
                38 | 48 => {                               // 256 or full colour: only the sixteen are drawn
                    let full = codes.next() != Some(5);
                    let colour = codes.next().unwrap_or(0);
                    if full {
                        codes.nth(1);
                    } else if colour < 16 {
                        *(if n == 38 { &mut self.f } else { &mut self.b }) = colour as u8;
                    }
                }
                _ => {}
            }
        }
    }
}

enum Part {
    Letter(char),
    /// A code's last letter and its numbers. '\0' is one that is left out.
    Code(char, Vec<usize>),
}

fn parts(text: &str) -> impl Iterator<Item = Part> + '_ {
    let mut chars = text.chars().peekable();
    std::iter::from_fn(move || {
        let ch = chars.next()?;
        if ch != '\x1b' {
            return Some(Part::Letter(ch));
        }
        if chars.next_if_eq(&'[').is_none() {
            let save = chars.next_if(|c| matches!(c, '0'..='~'));
            return Some(Part::Code(match save { Some('7') => 's', Some('8') => 'u', _ => '\0' }, vec![0]));
        }
        let mut inside = String::new();
        while let Some(c) = chars.next_if(|c| matches!(c, ' '..='?')) {
            inside.push(c);
        }
        let last = chars.next_if(|c| matches!(c, '@'..='~')).unwrap_or('\0');
        if inside.contains(|c| !matches!(c, '0'..='9' | ';')) {
            return Some(Part::Code('\0', vec![0]));
        }
        Some(Part::Code(last, inside.split(';').map(|n| n.parse().unwrap_or(0)).collect()))
    })
}

type Cell = (char, Colour);
const BLANK: Cell = (' ', NORMAL);

fn grid(text: &str, width: usize) -> Vec<Vec<Cell>> {
    let mut rows: BTreeMap<usize, Vec<Cell>> = BTreeMap::new();             // only those with something in them
    let (mut row, mut col, mut saved, mut colour, mut full) = (0, 0, (0, 0), NORMAL, false);
    let mut top = 0;                                                        // where the screen starts: each clear starts one below
    let down = |row: usize, n: usize| row.saturating_add(n).min(row.max(MOST_ROWS - 1));
    for part in parts(text) {
        match part {
            Part::Letter('\n') => (row, col, full) = (row + 1, 0, false),
            Part::Letter('\r') => (col, full) = (0, false),
            Part::Letter('\t') => (col, full) = (((col / 8 + 1) * 8).min(width - 1), false),
            Part::Letter(ch) => {
                if full {
                    (row, col, full) = (row + 1, 0, false);
                }
                let line = rows.entry(row).or_default();
                if line.len() <= col {
                    line.resize(col + 1, BLANK);
                }
                line[col] = (ch, colour);
                if col == width - 1 { full = true } else { col += 1 }
            }
            Part::Code('m', codes) => colour.change(&codes),
            Part::Code(last, codes) => {
                let n = codes[0].max(1);
                match last {
                    'A' => row = row.saturating_sub(n).max(top),
                    'B' => row = down(row, n),
                    'C' => col = col.saturating_add(n).min(width - 1),
                    'D' => col = col.saturating_sub(n),
                    'E' => (row, col) = (down(row, n), 0),
                    'F' => (row, col) = (row.saturating_sub(n).max(top), 0),
                    'G' => col = (n - 1).min(width - 1),
                    'H' | 'f' => {
                        let across = codes.get(1).copied().unwrap_or(1).max(1);
                        (row, col) = (down(top, n - 1), (across - 1).min(width - 1));
                    }
                    'J' if codes[0] == 2 => {
                        while rows.last_entry().is_some_and(|last| *last.key() >= top && last.get().iter().all(|cell| *cell == BLANK)) {
                            rows.pop_last();
                        }
                        top = rows.last_key_value().map_or(top, |(last, _)| top.max(last + 1));
                        (row, col) = (top, 0);
                    }
                    'J' if codes[0] == 0 => {
                        rows.split_off(&(row + 1));
                        rows.entry(row).or_default().truncate(col);
                    }
                    'K' => {
                        let line = rows.entry(row).or_default();
                        match codes[0] {
                            0 => line.truncate(col),
                            1 => line.iter_mut().take(col + 1).for_each(|cell| *cell = BLANK),
                            _ => line.clear(),
                        }
                    }
                    's' => saved = (row, col),
                    'u' => (row, col) = (saved.0.max(top), saved.1),
                    _ => continue,
                }
                full = false;
            }
        }
    }
    let mut out: Vec<Vec<Cell>> = Vec::new();
    for (n, mut line) in rows {
        while line.last() == Some(&BLANK) {
            line.pop();
        }
        if !line.is_empty() {
            out.resize(n, vec![]);
            out.push(line);
        }
    }
    out
}

pub fn draw(text: &str) -> Drawn {
    if text.contains('\x1b') {
        let rows = grid(text, WIDTH)
            .into_iter()
            .map(|line| {
                let mut spans: Vec<Span> = Vec::new();
                for (ch, colour) in line {
                    let (f, b) = colour.seen();
                    match spans.last_mut() {
                        Some(s) if (s.f, s.b) == (f, b) => s.t.push(ch),
                        _ => spans.push(Span { t: ch.into(), f, b }),
                    }
                }
                spans
            })
            .collect();
        return Drawn { look: Look::Ansi, rows };
    }
    // longer lines are a letter with a box in it, and not a picture: they are to be broken like any other text
    let boxed = text.contains(|c| matches!(c, '\u{2500}'..='\u{259f}')) && text.lines().all(|line| line.chars().count() <= WIDTH);
    let look = if boxed { Look::Pc } else { Look::Text };
    let rows = text.lines().map(|line| if line.is_empty() { vec![] } else { vec![Span { t: line.into(), f: 7, b: 0 }] }).collect();
    Drawn { look, rows }
}

/// The words alone, as they are seen: what is searched and quoted.
pub fn plain(text: &str) -> String {
    if !text.contains('\x1b') {
        return text.to_string();
    }
    // colours alone leave the lines as they were written, however long
    let as_written = parts(text).all(|part| matches!(part, Part::Letter(_) | Part::Code('m' | '\0', _)));
    let lines: Vec<String> = grid(text, if as_written { usize::MAX } else { WIDTH }).iter().map(|line| line.iter().map(|(ch, _)| ch).collect()).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(t: &str, f: u8, b: u8) -> Span {
        Span { t: t.into(), f, b }
    }

    #[test]
    fn colours_go_on_from_line_to_line() {
        let d = draw("\x1b[1;31mRed\x1b[0m words\n\x1b[44mblue\nstill\x1b[m");
        assert_eq!(d.look, Look::Ansi);
        assert_eq!(d.rows, [vec![span("Red", 9, 0), span(" words", 7, 0)], vec![span("blue", 7, 4)], vec![span("still", 7, 4)]]);
        assert_eq!(draw("\x1b[7mswapped").rows, [vec![span("swapped", 0, 7)]]);
        assert_eq!(draw("\x1b[38;5;12ma\x1b[38;2;1;2;3mb\x1b[48;5;200mc").rows, [vec![span("abc", 12, 0)]]);
    }

    #[test]
    fn moves_are_followed() {
        assert_eq!(plain("\x1b[2J\x1b[2;3HX\x1b[1;1HY\x1b[5CZ"), "Y     Z\n  X");
        assert_eq!(plain("abc\x1b[2D-\x1b[K\x1b[Bx"), "a-\n  x");
        assert_eq!(plain("one\x1b[s\x1b[Btwo\x1b[u!"), "one!\n   two");
        let long = format!("{}{}", "a".repeat(80), "b");
        assert_eq!(plain(&format!("\x1b[1;1H{long}")), format!("{}\nb", "a".repeat(80)));
        assert_eq!(plain(&format!("\x1b[0m{long}")), long);                      // only colours: nothing is cut
        assert_eq!(draw(&format!("\x1b[0m{long}")).rows.len(), 2);
    }

    #[test]
    fn what_was_there_before_a_clear_is_kept_above_it() {
        assert_eq!(plain("The party is at 8.\n\x1b[2J\x1b[2;2HX\x1b[9AY\x1b[H-"), "The party is at 8.\n- Y\n X");
        assert_eq!(plain("  \n\x1b[2J\x1b[2Jone"), "one");
    }

    #[test]
    fn nothing_a_message_holds_can_break_it() {
        for bad in ["\x1b", "\x1b[", "\x1b[99999999999999999999A", "\x1b[999999999B!", "\x1b[999999999;999999999HX", "\x1b[?25l\x1b]0;title\x07",
                    "\x1b[;;;m", "\x1b[38m", "\x1b[38;5m", "\x1b[48;2;1m", "\x1b[u\x1b8\x1b[1K\x1b[1J"] {
            draw(bad);
            draw(&format!("before{bad}after\nnext"));
        }
        assert!(draw(&"\x1b[9999Bx\n".repeat(50)).rows.len() <= MOST_ROWS + 50);
        assert_eq!(plain("Hello\x1b[20000Bgone\x1b[1;1HYou agreed").lines().next(), Some("You agreed"));
        assert!(plain(&format!("\x1b[1mStart\x1b[0m{}END", "\n".repeat(12_000))).ends_with("END"));
        let started = std::time::Instant::now();
        assert!(draw(&"\x1b[9999Bx\x1b[2J".repeat(80_000)).rows.len() <= MOST_ROWS + 80_000);
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
        assert_eq!(plain("\x1b[?7hshown"), "shown");
    }

    #[test]
    fn boxes_want_the_pc_font() {
        assert_eq!(draw("plain\n\nwords").look, Look::Text);
        assert_eq!(draw("plain\n\nwords").rows.len(), 3);
        assert_eq!(draw("┌──┐").look, Look::Pc);
        assert_eq!(draw(&format!("── News ──\n{}", "words ".repeat(20))).look, Look::Text);
    }
}
