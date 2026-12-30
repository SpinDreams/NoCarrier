//! A board that is not there: it answers as docs/connecting.md says, or wrongly when it is told to. For the tests of the line, and
//! for trying the window. Everybody on it is made up.
#![allow(dead_code)] // the tests and the trial each use a part

pub mod ftp;

use nocarrier_core::line::{Ask, Body, Line, Reply};
use nocarrier_core::{Error, Result};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{Cursor, Read, Write};
use std::sync::Mutex;

pub const CODE: &str = "ABCD2345";
pub const KEY: &str = "a-made-up-key";

/// What goes wrong, once, with the next question of its kind.
#[derive(Clone)]
pub enum Fault {
    /// The line breaks before the board hears it.
    Deaf,
    /// The board does it, and the line breaks before its answer comes.
    Mute,
    Says(u16, Vec<u8>),
}

#[derive(Clone, Default)]
pub struct Post {
    pub number: u32,
    pub area: u16,
    pub from: &'static str,
    pub to: &'static str,
    pub subject: &'static str,
    pub body: &'static str,
    /// Read on the board, or the member's own.
    pub read: bool,
}

/// A letter as the board got it.
#[derive(Clone, Debug, PartialEq)]
pub struct Got {
    pub area: u16,
    pub to: String,
    pub subject: String,
    pub body: String,
    pub answers: String,
    pub private: bool,
}

#[derive(Default)]
pub struct State {
    pub code: String,
    /// How often it was connected: each time has a key of its own, the first one KEY, and only the last is good.
    pub connects: usize,
    /// The member has disconnected NoCarrier on the web.
    pub gone: bool,
    /// What is new, a packet's worth each.
    pub packets: VecDeque<Vec<Post>>,
    /// The board can send what was read there too, as docs/connecting.md says under `everything`.
    pub whole: bool,
    /// What each question for mail said, as (everything, back).
    pub gets: Vec<(bool, bool)>,
    pub got: Vec<Got>,
    pub faults: Vec<(&'static str, Fault)>,
    pub asked: Vec<String>,
}

impl State {
    fn key(&self) -> String {
        if self.connects < 2 { KEY.into() } else { format!("{KEY}-{}", self.connects) }
    }
}

pub struct MadeUp(pub Mutex<State>);

fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn cut(text: &str) -> &str {
    let end = (0..=text.len().min(25)).rev().find(|n| text.is_char_boundary(*n)).unwrap();
    &text[..end]
}

/// A packet with every letter there is.
pub fn packet(code: &str, posts: &[Post]) -> Vec<u8> {
    let areas = ["Private mail", "Lock keepers", "日本 garden", "Notices"];
    let mut control = format!("The Canal Basin\r\nBy lock 9\r\n\r\nMaud Lock,Sysop\r\n00000,{code}\r\n12-30-2026,17:00:00\r\nANN EXAMPLE\r\n\r\n0\r\n0\r\n{}\r\n", areas.len() - 1);
    for (n, name) in areas.iter().enumerate() {
        control += &format!("{n}\r\n{name}\r\n");
    }
    let (mut out, mut headers) = (vec![b' '; 128], String::new());
    for p in posts {
        headers += &format!("[{:x}]\r\nUtf8: true\r\nSubject: {}\r\nSender: {}\r\nTo: {}\r\n{}\r\n", out.len(), p.subject, p.from, p.to, if p.read { "Read: true\r\n" } else { "" });
        let text = format!("{}\n", p.body);
        let blocks = 1 + text.len().div_ceil(128);
        let mut head = vec![b' '; 128];
        for (at, value) in [(1, p.number.to_string()), (8, "12-30-2616:45".into()), (21, cut(p.to).into()), (46, cut(p.from).into()), (71, cut(p.subject).into()), (116, blocks.to_string())] {
            head[at..at + value.len()].copy_from_slice(value.as_bytes());
        }
        head[0] = if p.area == 0 { b'+' } else { b' ' };
        head[122] = 225;
        head[123..125].copy_from_slice(&p.area.to_le_bytes());
        head.extend(text.as_bytes());
        head.resize(blocks * 128, b' ');
        out.extend(head);
    }
    let extra = "ALIAS ANN EXAMPLE\r\nAREA 0 aP\r\nAREA 1 aO\r\nAREA 2 aO\r\nAREA 3 aOR\r\n";
    zip(&[("CONTROL.DAT", control.into_bytes()), ("MESSAGES.DAT", out), ("HEADERS.DAT", headers.into_bytes()), ("TOREADER.EXT", extra.into())])
}

/// A file of replies as Reframe is to read it: names from HEADERS.DAT, lines ended by LF.
fn letters(code: &str, data: &[u8]) -> Vec<Got> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    let mut file = |name: &str| {
        let mut out = Vec::new();
        zip.by_name(name).unwrap().read_to_end(&mut out).unwrap();
        out
    };
    let (raw, headers) = (file(&format!("{code}.MSG")), String::from_utf8(file("HEADERS.DAT")).unwrap());
    let (mut out, mut at) = (vec![], 128);
    while at < raw.len() {
        let head = &raw[at..at + 128];
        let field = |from: usize, to: usize| std::str::from_utf8(&head[from..to]).unwrap().trim().to_string();
        let blocks: usize = field(116, 122).parse().unwrap();
        let whole = headers.split("\r\n\r\n").find(|part| part.starts_with(&format!("[{at:x}]\r\n"))).unwrap();
        let named = |key: &str| whole.split("\r\n").find_map(|row| row.strip_prefix(key)).unwrap().to_string();
        assert!(whole.contains("Utf8: true") && named("Subject: ").starts_with(&field(71, 96)) && named("To: ").starts_with(&field(21, 46)));
        out.push(Got {
            area: field(1, 8).parse().unwrap(),
            to: named("To: "),
            subject: named("Subject: "),
            body: String::from_utf8(raw[at + 128..at + blocks * 128].to_vec()).unwrap().trim_end().to_string(),
            answers: field(108, 116),
            private: head[0] == b'*',
        });
        at += blocks * 128;
    }
    out
}

impl MadeUp {
    pub fn new(packets: impl IntoIterator<Item = Vec<Post>>) -> Self {
        MadeUp(Mutex::new(State { code: "CANAL".into(), packets: packets.into_iter().collect(), ..Default::default() }))
    }

    pub fn next(&self, what: &'static str, fault: Fault) {
        self.0.lock().unwrap().faults.push((what, fault));
    }

    fn answer(state: &mut State, ask: &Ask) -> Reply {
        let say = |status: u16, value: Value| Reply { status, body: value.to_string().into_bytes(), ..Default::default() };
        if !matches!(ask.what, "" | "/connect") && (state.gone || ask.key != Some(&state.key())) {
            return say(401, json!({ "detail": "unknown" }));
        }
        let asked = match &ask.body {
            Some(Body::Words(words)) => words.clone(),
            _ => Value::Null,
        };
        match (ask.what, &ask.body) {
            ("", None) => say(200, json!({ "mailer": 1, "name": "The Canal Basin", "packet": state.code, "version": "0.191" })),
            ("/connect", _) if asked["code"] != CODE => say(403, json!({ "detail": "That code is wrong or has run out. Make a new line on the page." })),
            ("/connect", _) => {
                let mut said = json!({ "member": "ANN EXAMPLE", "name": "The Canal Basin", "location": "By lock 9", "sysop": "Maud Lock", "packet": state.code, "mark": true });
                if asked["look"] != true {
                    state.connects += 1;
                    said["key"] = state.key().into();
                    state.gone = false;
                }
                say(200, said)
            }
            ("/get", _) => {
                state.gets.push((asked["everything"] == true, asked["back"] == true));
                let posts = state.packets.front().cloned().unwrap_or_default();
                let left: usize = state.packets.iter().skip(1).map(Vec::len).sum();
                let name = format!("p{}", posts.first().map_or(0, |p| p.number));
                let mut headers = HashMap::from([("x-packet".into(), name), ("x-count".into(), posts.len().to_string()), ("x-left".into(), left.to_string())]);
                if state.whole && asked["everything"] == true {
                    headers.insert("x-everything".into(), "true".into());
                }
                Reply { status: 200, headers, body: packet(&state.code, &posts) }
            }
            ("/have", _) => {
                let there = state.packets.front().is_some_and(|posts| asked["packet"] == format!("p{}", posts[0].number));
                if there {
                    state.packets.pop_front();
                }
                say(if there { 200 } else { 409 }, json!({}))
            }
            ("/send", Some(Body::File(data))) => {
                let mut said = vec![];
                for letter in letters(&state.code, data) {
                    said.push(if state.got.contains(&letter) {
                        json!({ "state": "again" })
                    } else if letter.private && letter.to == "Nobody" {
                        json!({ "state": "refused", "why": "There is no member called Nobody" })
                    } else {
                        let waits = letter.subject.contains("approve");
                        state.got.push(letter);
                        json!({ "state": if waits { "waiting" } else { "posted" }, "message": 900 })
                    });
                }
                say(200, json!({ "replies": said }))
            }
            ("/leave", _) => {
                state.gone = true;
                say(200, json!({}))
            }
            _ => say(404, json!({ "detail": "Not Found" })),
        }
    }
}

impl Line for MadeUp {
    fn ask(&self, ask: Ask) -> Result<Reply> {
        let mut state = self.0.lock().unwrap();
        state.asked.push(ask.what.into());
        let fault = state.faults.iter().position(|(what, _)| *what == ask.what).map(|n| state.faults.remove(n).1);
        let broke = || Err(Error("The line to the board broke".into()));
        match fault {
            None => Ok(Self::answer(&mut state, &ask)),
            Some(Fault::Deaf) => broke(),
            Some(Fault::Mute) => {
                Self::answer(&mut state, &ask);
                broke()
            }
            Some(Fault::Says(status, body)) => Ok(Reply { status, body, ..Default::default() }),
        }
    }
}
