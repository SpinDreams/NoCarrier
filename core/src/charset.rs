//! The letters boards use: CP437 (the PC's), Latin-1 and UTF-8 in, and CP437 or Latin-1 out, where a letter they have not
//! got becomes the nearest they have. A board NoCarrier is connected to takes UTF-8 as it is. The tables are the ones Reframe uses (textrules.py).

use icu_normalizer::{properties::CanonicalCombiningClassMapBorrowed, ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use std::borrow::Cow;

const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";
/// What a PC draws for the control characters.
const LOW: &str = " ☺☻♥♦♣♠•◘○◙♂♀♪♫☼►◄↕‼¶§▬↨↑↓→←∟↔▲▼";

const EMOJI: &[(&str, &str)] = &[
    ("😀😃😄😁", ":D"), ("😆", "XD"), ("😅", ":')"), ("😂", ":'D"), ("🤣", "ROFL"), ("🙂😊☺", ":)"), ("😉", ";)"), ("😍", "<3"),
    ("😘", ":*"), ("😎", "8)"), ("😐", ":|"), ("😕", ":/"), ("😞🙁☹", ":("), ("😢😭", ":'("), ("😡", ">:("), ("😮😲", ":O"),
    ("😴", "zzz"), ("😜", ";P"), ("😛", ":P"), ("😇", "O:)"), ("😱", "D:"), ("🤔", "hmm"), ("👍", "(y)"), ("👎", "(n)"), ("👋", "o/"),
    ("🙌🎉", "\\o/"), ("❤", "<3"), ("💔", "</3"), ("💀", "x_x"), ("👌", "(ok)"), ("✅", "[x]"), ("❌", "[X]"), ("⭐", "*"),
    ("🔥", "(fire)"), ("😈", ">:)"),
];

const SYMBOLS: &[(&str, &str)] = &[
    ("‘’‛", "'"), ("‚", ","), ("“”„", "\""), ("–−", "-"), ("—―", "--"), ("…", "..."), ("•", "*"), ("·", "."),
    ("\u{a0}\u{2009}\u{200a}\u{202f}", " "), ("→", "->"), ("←", "<-"), ("↔", "<->"), ("™", "(tm)"), ("©", "(c)"), ("®", "(r)"),
    ("€", "EUR"), ("≤", "<="), ("≥", ">="), ("≠", "!="), ("×", "x"), ("÷", "/"), ("π", "pi"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charset {
    Cp437,
    Latin1,
    /// Every letter there is.
    Utf8,
}

/// 227 ends a line in QWK, so no letter may be sent as it: it is pi in CP437 and ã in Latin-1.
pub const LINE_END: u8 = 227;

impl Charset {
    /// What ends a line of a message. In UTF-8 it is not 227, which starts most Japanese letters there: Synchronet's way.
    pub fn line_end(self) -> u8 {
        if self == Charset::Utf8 { b'\n' } else { LINE_END }
    }
}

fn cp437(bytes: &[u8]) -> String {
    let (low, high): (Vec<char>, Vec<char>) = (LOW.chars().collect(), HIGH.chars().collect());
    bytes
        .iter()
        .map(|&b| match b {
            b'\t' | b'\n' | b'\r' | 0x1b => b as char,
            0..=31 => low[b as usize],
            127 => '⌂',
            128.. => high[b as usize - 128],
            _ => b as char,
        })
        .collect()
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r' | '\x1b')).collect()
}

/// Bytes a board sent as text. UTF-8 when it can only be that: letters over 127 that make sense as UTF-8 do so by design.
pub fn decode(bytes: &[u8], charset: Charset) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => {
            let low: Vec<char> = LOW.chars().collect();
            let shown = |c: char| match c {
                '\t' | '\n' | '\r' | '\x1b' => Some(c),
                '\0'..='\x1f' => Some(low[c as usize]),
                '\u{2028}' | '\u{2029}' => Some('\n'),
                '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => None,      // these turn the words after them round
                _ => Some(c).filter(|c| !c.is_control()),
            };
            text.chars().filter_map(shown).collect()
        }
        Err(_) if charset == Charset::Latin1 => latin1(bytes),
        Err(_) => cp437(bytes),
    }
}

/// The same for one of a header's fields, which may have been cut in the middle of a UTF-8 letter.
pub fn decode_field(bytes: &[u8], charset: Charset) -> String {
    let bytes = trim(bytes);
    if let Err(e) = std::str::from_utf8(bytes) {
        let whole = &bytes[..e.valid_up_to()];
        if e.error_len().is_none() && (charset == Charset::Utf8 || !whole.is_ascii()) {
            return one_line(&decode(whole, charset));
        }
    }
    one_line(&decode(bytes, charset))
}

/// Without the spaces, zeros and line ends a field is filled up with.
pub fn trim(bytes: &[u8]) -> &[u8] {
    let blank = |b: &u8| matches!(b, b' ' | 0 | b'\r' | b'\n');
    let from = bytes.iter().position(|b| !blank(b)).unwrap_or(bytes.len());
    let to = bytes.iter().rposition(|b| !blank(b)).map_or(from, |n| n + 1);
    &bytes[from..to]
}

/// One line with no control characters in it.
pub fn one_line(text: &str) -> String {
    text.chars().map(|c| if matches!(c, '\n' | '\t') { ' ' } else { c }).filter(|c| !c.is_control()).collect::<String>().trim().to_string()
}

fn byte(ch: char, charset: Charset) -> Option<u8> {
    let b = match (ch, charset) {
        ('\0'..='\x7f', _) => Some(ch as u8),
        (_, Charset::Latin1) => u8::try_from(ch as u32).ok().filter(|b| *b >= 0xa0),
        (_, Charset::Utf8) => return None,
        (_, Charset::Cp437) => HIGH.chars().position(|h| h == ch).map(|n| n as u8 + 128),
    };
    b.filter(|b| *b != LINE_END)
}

/// What is sent for a letter the board has not got: "" for one that shows nothing.
fn nearest(ch: char, charset: Charset) -> Cow<'static, str> {
    if matches!(ch, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{fe0e}' | '\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}') {
        return "".into();
    }
    if let Some((_, to)) = EMOJI.iter().chain(SYMBOLS).find(|(from, _)| from.contains(ch)) {
        return (*to).into();
    }
    let marks = CanonicalCombiningClassMapBorrowed::new();
    let bare: String = DecomposingNormalizerBorrowed::new_nfkd()
        .normalize_iter(std::iter::once(ch))
        .filter(|c| marks.get_u8(*c) == 0)
        .collect();
    if bare.is_empty() {
        return "".into();                                  // an accent with nothing under it
    }
    if bare.chars().all(|c| c != ch && byte(c, charset).is_some()) {
        return bare.into();
    }
    "?".into()
}

/// The same text with each accent and its letter as one.
pub fn joined(text: &str) -> Cow<'_, str> {
    ComposingNormalizerBorrowed::new_nfc().normalize(text)
}

/// Text as a board's bytes. Never holds LINE_END, but in UTF-8, where it ends nothing.
pub fn encode(text: &str, charset: Charset) -> Vec<u8> {
    if charset == Charset::Utf8 {
        return joined(text).into_owned().into_bytes();
    }
    let mut out = Vec::with_capacity(text.len());
    for ch in joined(text).chars() {
        match byte(ch, charset) {
            Some(b) => out.push(b),
            None => out.extend(nearest(ch, charset).chars().filter_map(|c| byte(c, charset))),
        }
    }
    out
}

/// The letters of a text that will be sent as something else, each once: (the letter, what it becomes).
pub fn changes(text: &str, charset: Charset) -> Vec<(char, String)> {
    let mut out: Vec<(char, String)> = Vec::new();
    for ch in joined(text).chars() {
        if byte(ch, charset).is_none() && !out.iter().any(|(c, _)| *c == ch) {
            let to = nearest(ch, charset);
            if !to.is_empty() {
                out.push((ch, to.into_owned()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_are_whole() {
        assert_eq!((LOW.chars().count(), HIGH.chars().count()), (32, 128));
        for b in (32..=126).chain(128..=255u8) {
            let ch = decode(&[b], Charset::Cp437).chars().next().unwrap();
            assert_eq!(byte(ch, Charset::Cp437), (b != LINE_END).then_some(b), "{b}");
        }
    }

    #[test]
    fn letters_a_board_has_not_got_become_the_nearest() {
        let sent = |t: &str| decode(&encode(t, Charset::Cp437), Charset::Cp437);
        assert_eq!(sent("It is €5 – “quoted”, café 🙂 and π…"), "It is EUR5 - \"quoted\", café :) and pi...");
        assert_eq!(sent("Ångström Łódź ã õ ﬁne ½ 👍🏽 日"), "Ångström ?ódz a o fine ½ (y) ?");
        assert_eq!(sent("cafe\u{301}"), "café");
        assert_eq!(sent("20 ℃"), "20 °C");
        for ch in ('\u{80}'..='\u{ffff}').chain('\u{1f000}'..='\u{1faff}') {
            for charset in [Charset::Cp437, Charset::Latin1] {
                let to = nearest(ch, charset);
                assert!(byte(ch, charset).is_some() || to.chars().all(|c| byte(c, charset).is_some()), "{ch} becomes {to}");
            }
        }
        assert_eq!(encode("naïve ã", Charset::Latin1), b"na\xefve a");
        assert_eq!(encode("░ │", Charset::Latin1), b"? ?");
        assert_eq!(changes("“a” and “b” é", Charset::Cp437), [('“', "\"".to_string()), ('”', "\"".to_string())]);
    }

    #[test]
    fn every_way_a_board_may_write_it() {
        assert_eq!(decode("Café €5".as_bytes(), Charset::Cp437), "Café €5");
        assert_eq!(decode(b"Caf\x82 \xb0\xb1", Charset::Cp437), "Café ░▒");
        assert_eq!(decode(b"Caf\xe9", Charset::Latin1), "Café");
        assert_eq!(decode(b"\x10 hi\x7f \xc2\x85", Charset::Cp437), "► hi ");
        assert_eq!(decode(b"\x03 \x82", Charset::Cp437), "♥ é");
        assert_eq!(decode_field("in\u{202e}fdp.exe\u{2028}x".as_bytes(), Charset::Cp437), "infdp.exe x");
        let cut = &"Ærøskøbing og Ærøskøbinge".as_bytes()[..25];
        assert_eq!(decode_field(cut, Charset::Cp437), "Ærøskøbing og Ærøsk");
        assert_eq!(decode_field(b"Ren\x82\0\0 ", Charset::Cp437), "René");
    }
}
