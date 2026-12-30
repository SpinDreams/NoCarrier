//! QWK: a packet of messages (NAME.QWK) in, and a file of replies (NAME.REP) out.
//!
//! Both are ZIPs. MESSAGES.DAT (and NAME.MSG in a REP) is made of 128 byte blocks: the first says who made it, then each
//! message is a header block and its text, padded with spaces, each line ended by the byte 227. A header holds 25 letters
//! of a name or subject; a longer one is in HEADERS.DAT, or on a line of its own at the top of the text (To:, From: and
//! Subject:, as QWKE has it). A message that HEADERS.DAT says is Utf8 has every letter there is, and LF at the end of its lines:
//! Synchronet's way, in which a connected board sends and takes them (line.rs). The .NDX files are not read: MESSAGES.DAT alone says where the messages are.

use crate::charset::{decode, decode_field, encode, joined, one_line, trim, Charset, LINE_END};
use crate::text::wrap;
use crate::unzip::Zip;
use crate::{wrong, Area, Board, Delivery, Error, Letter, Message, Page, Posts, Result};
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Write};

const BLOCK: usize = 128;
/// Letters of a name or subject in a header.
pub const LONGEST: usize = 25;
const LIVE: u8 = 225;
const DELETED: u8 = 226;
const MOST_TEXT: u64 = 128 << 20;
const MOST_ELSE: u64 = 8 << 20;
const MOST_MESSAGES: usize = 200_000;
const MOST_NAME: usize = 250;
/// Of one message's text.
const MOST_ONE: usize = 1_000_000;
const MOST_PAGES: usize = 60;
const MOST_DEEP: usize = 20;
/// Letters in a line that is sent.
const WIDTH: usize = 79;

// ---- a packet -------------------------------------------------------------------------------------------

pub fn open(data: &[u8]) -> Result<Delivery> {
    let mut zip = Zip::open(data)?;
    let not_one = |name: &str| Error(format!("That file is not a QWK packet: {name} is not in it"));
    let control = zip.read("CONTROL.DAT", MOST_ELSE)?.ok_or_else(|| not_one("CONTROL.DAT"))?;
    let raw = zip.read("MESSAGES.DAT", MOST_TEXT)?.ok_or_else(|| not_one("MESSAGES.DAT"))?;
    let extra = zip.read("TOREADER.EXT", MOST_ELSE)?;
    let headers = zip.read("HEADERS.DAT", MOST_ELSE)?;
    let make = zip.read("DOOR.ID", MOST_ELSE).ok().flatten().unwrap_or_default();
    let mystic = rows(&make).any(|row| starts_with(&String::from_utf8_lossy(row), "DOOR = Mystic"));

    let (mut board, mut areas, screens) = about(&control)?;
    board.long_names = extra.is_some() || headers.is_some();
    let extra = extra.unwrap_or_default();
    let pages = pages(&mut zip, &screens, &extra);
    let mut names = more(&extra, &mut areas);
    board.post = tree(&zip.read("AREATREE.DAT", MOST_ELSE).ok().flatten().unwrap_or_default(), &mut areas);       // a broken one is as good as none
    if let Some(first) = areas.first_mut().filter(|a| mystic && a.code == "1" && matches!(a.posts, Posts::Unsaid | Posts::Private)) {
        first.posts = Posts::Mail;                               // always its members' mail, whatever it is called
    }
    names.insert(board.member.to_lowercase());
    names.remove("");

    let headers = headers.unwrap_or_default();
    let whole = full_headers(&headers);
    let mut out = Delivery { board, pages, ..Default::default() };
    let latin: HashSet<String> = areas.iter().filter(|a| a.latin).map(|a| a.code.clone()).collect();
    let mut known: HashSet<String> = areas.iter().map(|a| a.code.clone()).collect();
    let mut at = BLOCK;
    while at < raw.len() {
        let head = &raw[at..raw.len().min(at + BLOCK)];
        if trim(head).is_empty() || trim(head) == [0x1a] {       // padding at the end
            at += BLOCK;
            continue;
        }
        let blocks = head.get(116..122).and_then(number).unwrap_or(0) as usize;
        let end = at + blocks.saturating_mul(BLOCK);
        if head.len() < BLOCK || blocks == 0 || end >= raw.len() + BLOCK || out.messages.len() == MOST_MESSAGES {
            out.damaged = true;
            break;
        }
        let vote = head[0] == b'V' && blocks == 1;               // Synchronet's: what it says is in a file of its own
        if head[122] != DELETED && !vote {
            let code = u16::from_le_bytes([head[123], head[124]]).to_string();
            let charset = if latin.contains(&code) { Charset::Latin1 } else { Charset::Cp437 };
            let mut message = message(head, &raw[(at + BLOCK).min(raw.len())..end.min(raw.len())], charset, whole.get(&at));
            message.to_member = names.contains(&message.to.to_lowercase());
            if mystic {
                message.body = colours(&message.body);
            }
            if known.insert(code.clone()) {
                areas.push(Area { name: format!("Area {code}"), code: code.clone(), writes: true, answers: true, ..Default::default() });
            }
            message.area = code;
            out.messages.push(message);
        }
        at = end;
    }
    out.areas = areas;
    Ok(out)
}

fn number(raw: &[u8]) -> Option<u32> {
    std::str::from_utf8(trim(raw)).ok()?.parse().ok()
}

fn rows(raw: &[u8]) -> impl Iterator<Item = &[u8]> {
    raw.split(|b| *b == b'\n').map(|row| row.strip_suffix(b"\r").unwrap_or(row))
}

fn name(raw: &[u8], charset: Charset) -> String {
    decode_field(raw, charset).chars().take(MOST_NAME).collect()
}

/// The board's own pages: the welcome, news and goodbye that CONTROL.DAT names, its bulletins, the files that are new, and
/// what a caller would have seen while the packet was made. One that cannot be read is left out.
fn pages(zip: &mut Zip, screens: &[String], extra: &[u8]) -> Vec<Page> {
    let mut wanted: Vec<(String, String)> = Vec::new();
    for (title, file) in ["Welcome", "News", "Goodbye"].iter().zip(screens).filter(|(_, file)| !file.is_empty()) {
        wanted.push((file.to_uppercase(), title.to_string()));
    }
    let called: HashMap<String, String> = rows(extra)
        .filter_map(|row| {
            let row = decode(row, Charset::Cp437);
            let mut words = row.trim().splitn(3, ' ');
            (words.next()?.eq_ignore_ascii_case("BULL")).then(|| Some((words.next()?.to_uppercase(), words.next()?.trim().to_string())))?
        })
        .collect();
    let names = zip.names();
    let mut bulletins: Vec<&String> = names.iter().filter(|n| n.starts_with("BLT-")).collect();
    bulletins.sort_by_key(|n| (n.split(|c: char| !c.is_ascii_digit()).filter_map(|d| d.parse::<u32>().ok()).collect::<Vec<_>>(), n.to_string()));
    for file in bulletins {
        wanted.push((file.clone(), called.get(file).cloned().unwrap_or_else(|| format!("Bulletin {}", &file[4..]))));
    }
    wanted.extend(names.iter().filter(|n| n.starts_with("NEWFILES")).map(|n| (n.clone(), "New files".into())));
    wanted.push(("SESSION.TXT".into(), "While your packet was made".into()));
    let mut out: Vec<Page> = Vec::new();
    let mut tried = 0;                                           // blank ones and bad ones too: each takes its time
    for (file, title) in wanted {
        if tried == MOST_PAGES {
            break;
        }
        if out.iter().any(|page| page.name == file) {
            continue;
        }
        let read = zip.read(&file, MOST_ONE as u64);
        tried += usize::from(!matches!(read, Ok(None)));
        let Ok(Some(raw)) = read else { continue };
        let raw = raw.split(|b| *b == 0x1a).next().unwrap_or_default();
        let kept: Vec<Vec<u8>> = rows(raw).filter_map(without_codes).collect();
        let body = decode(&kept.join(&b'\n'), Charset::Cp437).trim_end().to_string();
        if !body.trim().is_empty() {
            out.push(Page { name: file, title: one_line(&title).chars().take(MOST_NAME).collect(), body });
        }
    }
    out
}

/// CONTROL.DAT: the board, its member and its areas, and what its welcome, news and goodbye are called. Its own count of
/// areas is not relied on: they end where a number should be and is not.
fn about(raw: &[u8]) -> Result<(Board, Vec<Area>, Vec<String>)> {
    let rows: Vec<&[u8]> = rows(raw).collect();
    let row = |n: usize| rows.get(n).map(|r| name(r, Charset::Cp437)).unwrap_or_default();
    let code = row(4).split(',').nth(1).unwrap_or_default().trim().to_uppercase();
    if !fits_a_name(&code) {
        return wrong("That packet does not say which board it is from, so it cannot be used");
    }
    let sysop = row(3).split(',').next().unwrap_or_default().trim().to_string();
    let board = Board { name: if row(0).is_empty() { code.clone() } else { row(0) }, code, location: row(1), sysop, member: row(6), ..Default::default() };
    let mut areas: Vec<Area> = Vec::new();
    let mut seen = HashSet::new();
    let mut after = 11;
    for pair in rows.get(11..).unwrap_or_default().chunks(2) {
        let Some(number) = number(pair[0]).filter(|n| *n <= u16::MAX as u32) else { break };
        after += 2;
        let title = pair.get(1).map(|r| name(r, Charset::Cp437)).unwrap_or_default();
        if seen.insert(number) {
            areas.push(Area {
                code: number.to_string(),
                name: if title.is_empty() { format!("Area {number}") } else { title },
                writes: true,
                answers: true,
                ..Default::default()
            });
        }
    }
    Ok((board, areas, (after..after + 3).map(row).collect()))
}

/// A board's short name, which becomes the name of a file: what DOS allowed in one, and nothing that leads anywhere.
pub(crate) fn fits_a_name(code: &str) -> bool {
    (1..=8).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric() || "_-!#$&@~^".contains(c))
}

/// AREATREE.DAT, which Reframe sends: a line for each area, in the order of the board's own tree. Its number, the title of each
/// area above it from the top down, and its own title, with tabs between, in UTF-8. WEB, a number and an address say where an area
/// is on the web, and POST and an address where each message is, which is given back. Other lines are for later.
fn tree(raw: &[u8], areas: &mut [Area]) -> String {
    let mut post = String::new();
    let mut webs: HashMap<String, String> = HashMap::new();
    let mut left: HashMap<String, &mut Area> = areas.iter_mut().map(|a| (a.code.clone(), a)).collect();
    for (place, line) in std::str::from_utf8(raw).unwrap_or_default().lines().enumerate() {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["WEB", number, address] if on_the_web(address) => {
                webs.insert(number.into(), address.into());
            }
            ["POST", address] if on_the_web(address) && address.matches("{id}").count() == 1 => post = address.into(),
            _ => {}
        }
        let mut parts = line.split('\t');
        let Some(number) = parts.next().and_then(|n| n.parse::<u16>().ok()) else { continue };
        let path: Vec<String> = parts.map(|title| one_line(title).chars().take(MOST_NAME).collect()).collect();
        if path.is_empty() || path.len() > MOST_DEEP || path.iter().any(String::is_empty) {
            continue;
        }
        if let Some(area) = left.remove(&number.to_string()) {
            (area.path, area.place) = (path, place);
        }
    }
    for area in areas {
        area.web = webs.remove(&area.code).unwrap_or_default();
    }
    post
}

fn on_the_web(address: &str) -> bool {
    let host = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"));
    host.is_some_and(|h| h.starts_with(char::is_alphanumeric)) && address.len() <= 2000 && !address.contains(|c: char| c.is_whitespace() || c.is_control())
}

/// TOREADER.EXT: more about the areas. Gives the member's other names, in small letters.
fn more(raw: &[u8], areas: &mut [Area]) -> HashSet<String> {
    let mut names = HashSet::new();
    let places: HashMap<String, usize> = areas.iter().enumerate().map(|(n, a)| (a.code.clone(), n)).collect();
    for row in rows(raw) {
        let row = decode(row, Charset::Cp437);
        let mut words = row.split_whitespace();
        match words.next().map(str::to_uppercase).as_deref() {
            Some("ALIAS") => {
                names.insert(words.collect::<Vec<_>>().join(" ").to_lowercase());
            }
            Some("AREA") => {
                let (Some(code), Some(flags)) = (words.next(), words.next()) else { continue };
                let Some(area) = places.get(code).map(|n| &mut areas[*n]) else { continue };
                for flag in flags.chars() {
                    match flag {
                        'P' => area.posts = Posts::Private,
                        'O' => area.posts = Posts::Public,
                        'X' => area.posts = Posts::Either,
                        'R' => area.writes = false,
                        'B' | 'Z' => area.answers = false,
                        'U' => area.latin = true,             // Usenet
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    names
}

/// A message's lines in HEADERS.DAT: (key in small letters, value).
type Whole<'a> = HashMap<String, &'a [u8]>;

/// HEADERS.DAT by where each message starts in MESSAGES.DAT.
fn full_headers(raw: &[u8]) -> HashMap<usize, Whole<'_>> {
    let mut out: HashMap<usize, Whole> = HashMap::new();
    let mut at = None;
    for row in rows(raw) {
        if let Some(place) = row.strip_prefix(b"[").and_then(|r| r.strip_suffix(b"]")) {
            at = std::str::from_utf8(place).ok().and_then(|p| usize::from_str_radix(p, 16).ok());
        } else if let (Some(at), Some(split)) = (at, row.iter().position(|b| matches!(b, b':' | b'='))) {
            let key = String::from_utf8_lossy(&row[..split]).trim().to_lowercase();
            out.entry(at).or_default().entry(key).or_insert(trim(&row[split + 1..]));
        }
    }
    out
}

fn starts_with(text: &str, start: &str) -> bool {
    text.to_lowercase().starts_with(&start.to_lowercase())
}

/// Whether a board may take this line for one about the message: "To:", or anything after an @.
fn like_a_header(line: &str) -> bool {
    line.starts_with('@') || ["to:", "from:", "subject:", "title:"].iter().any(|key| starts_with(line, key))
}

/// Lines about the message that Synchronet and ENiGMA put at the top of its text.
const ABOUT: [&str; 5] = ["@VIA:", "@MSGID:", "@REPLY:", "@TZ:", "@REPLYTO:"];

fn message(head: &[u8], raw: &[u8], charset: Charset, whole: Option<&Whole>) -> Message {
    let says = |key: &str| whole.and_then(|w| w.get(key)).is_some_and(|v| v.eq_ignore_ascii_case(b"true") || v.eq_ignore_ascii_case(b"yes"));
    let utf8 = says("utf8");
    let charset = if utf8 { Charset::Utf8 } else { charset };
    let mail = head[123..125] == [0, 0];
    let mut rows = lines(raw, charset, utf8);
    let short = [name(&head[21..46], charset), name(&head[46..71], charset), name(&head[71..96], charset)];
    let mut full = short.clone();
    let mut took = 0;
    while let Some(row) = rows.get(took) {
        if ABOUT.iter().any(|about| starts_with(row, about)) {
            took += 1;
            continue;
        }
        let Some((key, value)) = row.split_once(':') else { break };
        let value = one_line(value);
        let which = ["to", "from", "subject"].iter().position(|k| key.trim().eq_ignore_ascii_case(k)).filter(|w| {
            // what the header cut short, or the address of whoever sent the member mail, and nothing else
            let cut = value.chars().count() > short[*w].chars().count() && starts_with(&value, &short[*w]);
            value.len() > LONGEST && (cut || (*w == 1 && mail && value.contains('@')))
        });
        let Some(which) = which else { break };
        full[which] = value.chars().take(MOST_NAME).collect();
        took += 1;
    }
    let blank = |row: Option<&String>| row.is_some_and(|r| r.trim().is_empty());
    if blank(rows.get(took)) && (took > 0 || rows.get(1).is_some_and(|r| like_a_header(r))) {
        took += 1;                                           // the blank line that parts those lines from the text
    }
    rows.drain(..took);
    if let Some(whole) = whole {
        for (n, key) in ["to", "sender", "subject"].iter().enumerate() {
            if let Some(value) = whole.get(*key).filter(|v| !v.is_empty()) {
                full[n] = name(value, charset);
            }
        }
        if let Some(address) = whole.get("sendernetaddr").map(|v| name(v, charset)).filter(|a| mail && !a.is_empty()) {
            full[1] = if address.contains('@') { address } else { format!("{}@{address}", full[1]) };       // an answer needs it
        }
    }
    let [to, from, subject] = full;
    // a network's name for it: from HEADERS.DAT, or a line at the top that is hidden, or starts with an @
    let net = |key: &str, line: &[u8]| -> String {
        let hidden = || raw.split(|b| matches!(*b, LINE_END | b'\n')).take(12).find_map(|row| row.strip_prefix(b"\x01").or(row.strip_prefix(b"@"))?.strip_prefix(line));
        whole.and_then(|w| w.get(key).copied()).or_else(hidden).map(|v| name(v, Charset::Cp437)).unwrap_or_default()
    };
    let answers = number(&head[108..116]).unwrap_or(0);
    Message {
        area: String::new(),
        code: number(&head[1..8]).unwrap_or(0).to_string(),
        reply_to: if answers > 0 { answers.to_string() } else { String::new() },
        net_id: net("message-id", b"MSGID:"),
        net_reply: net("in-reply-to", b"REPLY:"),
        from,
        to,
        subject,
        written: written(&head[8..16], &head[16..21]),
        private: matches!(head[0], b'*' | b'+'),
        to_member: false,
        read: says("read"),
        body: rows.join("\n").trim_end().to_string(),
    }
}

/// What a network's hidden line starts with, after the byte 1.
const HIDDEN: &[&str] = &["MSGID:", "REPLY:", "PID:", "TID:", "CHRS:", "CHARSET:", "CODEPAGE:", "TZUTC:", "FLAGS ", "INTL ", "FMPT ", "TOPT ",
                          "Via ", "Recd ", "PATH:", "SEEN-BY:", "AREA:", "SPLIT:", "GATEWAY:", "SPTH:", "RFC-"];

/// A line without Synchronet's colours, which are the byte 1 and a letter. None for a network's hidden line.
fn without_codes(row: &[u8]) -> Option<Vec<u8>> {
    if row.first() == Some(&1) && HIDDEN.iter().any(|h| row[1..].starts_with(h.as_bytes())) {
        return None;
    }
    let mut out = Vec::with_capacity(row.len());
    let mut at = 0;
    while at < row.len() {
        if row[at] == 1 && row.get(at + 1).is_some_and(|b| b"+-_BCGHEIKMNRWUVY01234567".contains(&b.to_ascii_uppercase())) {
            at += 2;
        } else {
            out.push(row[at]);
            at += 1;
        }
    }
    Some(out)
}

/// Mystic's colours, a bar and two digits, as ANSI's. Any other bar is text.
fn colours(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('|') {
        out += before;
        let code = after.get(..2).filter(|c| c.bytes().all(|b| b.is_ascii_digit())).and_then(|c| c.parse::<usize>().ok()).filter(|c| *c < 32);
        if let Some(code) = code {
            out += &format!("\x1b[{}{}m", ["22;3", "22;9", "4", "10"][code / 8], [0, 4, 2, 6, 1, 5, 3, 7][code % 8]);
            rest = &after[2..];
        } else {
            out.push('|');
            rest = after;
        }
    }
    out + rest
}

/// A message's text as lines.
fn lines(raw: &[u8], charset: Charset, utf8: bool) -> Vec<String> {
    let mut raw = trim_end(raw);
    let long = raw.len() > MOST_ONE;
    if long {
        raw = &raw[..MOST_ONE];
        if let Err(e) = std::str::from_utf8(raw) {
            raw = if e.error_len().is_none() { &raw[..e.valid_up_to()] } else { raw };
        }
    }
    let utf8 = utf8 || std::str::from_utf8(raw).is_ok();
    let mut text = Vec::with_capacity(raw.len());
    for (n, b) in raw.iter().enumerate() {
        // in UTF-8, 227 starts a letter of three bytes as well
        let letter = utf8 && raw.get(n + 1..n + 3).is_some_and(|next| next.iter().all(|b| (0x80..0xc0).contains(b)));
        match *b {
            LINE_END if !letter => text.push(b'\n'),
            b'\r' => {}
            b => text.push(b),
        }
    }
    let kept: Vec<Vec<u8>> = text.split(|b| *b == b'\n').filter_map(without_codes).collect();
    let mut rows: Vec<String> = decode(&kept.join(&b'\n'), charset).split('\n').map(|row| row.trim_end().to_string()).collect();
    if long {
        rows.extend([String::new(), "(NoCarrier: this message is longer than 1 MB, and the rest is left out.)".into()]);
    }
    rows
}

fn trim_end(raw: &[u8]) -> &[u8] {
    let end = raw.iter().rposition(|b| !matches!(b, b' ' | 0)).map_or(0, |n| n + 1);
    &raw[..end]
}

/// MM-DD-YY and HH:MM as YYYY-MM-DD HH:MM. Empty when they are no date.
fn written(date: &[u8], time: &[u8]) -> String {
    let numbers = |raw: &[u8]| -> Vec<u32> { raw.split(|b| !b.is_ascii_digit()).filter_map(number).collect() };
    let ([month @ 1..=12, day @ 1..=31, year @ 0..=99], time) = (&numbers(date)[..], numbers(time)) else { return String::new() };
    let (hour, minute) = match time[..] {
        [h @ 0..=23, m @ 0..=59, ..] => (h, m),
        _ => (0, 0),
    };
    format!("{}-{month:02}-{day:02} {hour:02}:{minute:02}", if *year < 80 { 2000 + year } else { 1900 + year })
}

// ---- replies --------------------------------------------------------------------------------------------

/// What a board's file of replies is called.
pub fn reply_name(board: &str) -> String {
    let taken = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&board)
        || (board.len() == 4 && (board.starts_with("COM") || board.starts_with("LPT")) && board.ends_with(|c: char| c.is_ascii_digit()));
    format!("{}{board}.REP", if taken { "_" } else { "" })          // Windows keeps those names for itself
}

/// The line under each letter that says what wrote it. Boards and networks expect one.
pub const TEAR: &str = concat!("--- NoCarrier v", env!("CARGO_PKG_VERSION"), " by Reframe");

/// The file of replies for a board. `tear` is the line under each that says what wrote it. With `utf8` every letter goes as it
/// is, and the names whole in HEADERS.DAT.
pub fn replies(board: &Board, letters: &[Letter], tear: &str, utf8: bool) -> Result<Vec<u8>> {
    let mut out = board.code.clone().into_bytes();
    out.resize(BLOCK, b' ');
    let mut headers = String::new();
    for letter in letters {
        if utf8 {
            headers += &format!("[{:x}]\r\nUtf8: true\r\nTo: {}\r\nSubject: {}\r\n\r\n", out.len(), joined(&one_line(to(letter))), joined(&one_line(&letter.subject)));
        }
        out.extend(reply(letter, board.long_names, tear, utf8)?);
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let how = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let failed = |e: String| Error(format!("The replies could not be packed: {e}"));
    for (name, data) in [(format!("{}.MSG", board.code), &out[..]), ("HEADERS.DAT".into(), headers.as_bytes())] {
        if !data.is_empty() {
            zip.start_file(name, how).map_err(|e| failed(e.to_string()))?;
            zip.write_all(data).map_err(|e| failed(e.to_string()))?;
        }
    }
    Ok(zip.finish().map_err(|e| failed(e.to_string()))?.into_inner())
}

fn to(letter: &Letter) -> &str {
    if letter.to.trim().is_empty() { "All" } else { &letter.to }
}

fn reply(letter: &Letter, long_names: bool, tear: &str, utf8: bool) -> Result<Vec<u8>> {
    let charset = if utf8 { Charset::Utf8 } else if letter.latin { Charset::Latin1 } else { Charset::Cp437 };
    let end = charset.line_end();
    let area: u16 = letter.area.parse().map_err(|_| Error(format!("\"{}\" is written to an area QWK cannot carry", letter.subject)))?;
    let to = to(letter);
    let names = [("From", &letter.from[..]), ("To", to), ("Subject", &letter.subject)].map(|(key, value)| (key, encode(&one_line(value), charset)));
    let abroad = letter.private && !utf8 && to.contains('@');               // boards that send mail on read a long To: line there
    let mut text = Vec::new();
    for (key, value) in names.iter().filter(|(key, value)| !utf8 && value.len() > LONGEST && (long_names || (abroad && *key == "To"))) {
        text.extend([key.as_bytes(), b": ", value, &[end]].concat());
    }
    let body = wrap(letter.body.trim_end(), WIDTH);
    // Boards look for lines about the message in the first three of its text. One the member typed gets a space in front, and
    // a blank line above it, as Reframe passes over spaces and others over blank lines. Synchronet passes over the first
    // byte of mail to an address.
    let first: Vec<usize> = body.split('\n').enumerate().filter(|(_, row)| !row.trim().is_empty()).take(3).map(|(n, _)| n).collect();
    let guarded = |n: usize, row: &str| first.contains(&n) && like_a_header(row.trim_start());
    if !text.is_empty() || abroad || body.split('\n').enumerate().take(first.last().map_or(0, |n| n + 1)).any(|(n, row)| guarded(n, row)) {
        text.push(end);
    }
    for (n, row) in body.split('\n').chain([tear]).enumerate() {
        let shown: String = row.replace('\t', "    ").chars().filter(|c| !c.is_control()).collect();
        if guarded(n, row) && !shown.starts_with(' ') {
            text.push(b' ');
        }
        text.extend(encode(&shown, charset));
        text.push(end);
    }
    let blocks = 1 + text.len().div_ceil(BLOCK);
    let mut head = vec![b' '; BLOCK];
    let mut put = |at: usize, value: &[u8], size: usize| {
        let mut size = size.min(value.len());
        while utf8 && value.get(size).is_some_and(|b| (0x80..0xc0).contains(b)) {
            size -= 1;                                       // not in the middle of a letter
        }
        head[at..at + size].copy_from_slice(&value[..size]);
    };
    put(0, if letter.private { b"*" } else { b" " }, 1);
    put(1, area.to_string().as_bytes(), 7);
    put(8, stamp(&letter.written).as_bytes(), 13);
    put(21, &names[1].1, LONGEST);
    put(46, &names[0].1, LONGEST);
    put(71, &names[2].1, LONGEST);
    put(108, letter.reply_to.as_bytes(), 8);
    put(116, blocks.to_string().as_bytes(), 6);
    put(122, &[LIVE], 1);
    put(123, &area.to_le_bytes(), 2);
    head.extend(text);
    head.resize(blocks * BLOCK, b' ');
    Ok(head)
}

/// YYYY-MM-DD HH:MM as MM-DD-YYHH:MM.
fn stamp(written: &str) -> String {
    match (written.get(2..4), written.get(5..10), written.get(11..16)) {
        (Some(year), Some(day), Some(time)) => format!("{day}-{year}{time}"),
        _ => String::new(),
    }
}
