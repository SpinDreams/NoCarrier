//! Packets as other boards may write them, made here from the format's description. Every message is made up.
#![allow(dead_code)] // each test file uses its own part of this

use nocarrier_core::{qwk, Delivery};
use std::io::{Cursor, Read, Write};

pub fn packet(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/packets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

pub fn reframe() -> Delivery {
    qwk::open(&packet("reframe.qwk")).unwrap()
}

pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

pub fn unzip(data: &[u8]) -> (String, Vec<u8>) {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    assert_eq!(zip.len(), 1);
    let mut file = zip.by_index(0).unwrap();
    let (name, mut out) = (String::from_utf8(file.name_raw().to_vec()).unwrap(), Vec::new());
    file.read_to_end(&mut out).unwrap();
    (name, out)
}

/// One message's blocks. `text` is as it is in the file, with 227 at the end of each line.
#[derive(Clone)]
pub struct Raw<'a> {
    pub status: u8,
    pub number: &'a str,
    pub date: &'a str,
    pub to: &'a [u8],
    pub from: &'a [u8],
    pub subject: &'a [u8],
    pub answers: &'a str,
    pub live: u8,
    pub area: u16,
    pub text: &'a [u8],
}

pub const PLAIN: Raw = Raw {
    status: b' ', number: "1", date: "12-29-2609:30", to: b"ALL", from: b"BOB", subject: b"Hello", answers: "", live: 225, area: 1, text: b"Hi there\xe3",
};

impl Raw<'_> {
    pub fn blocks(&self) -> Vec<u8> {
        let count = 1 + self.text.len().div_ceil(128);
        let mut head = vec![b' '; 128];
        let blocks = count.to_string();
        for (at, value) in [(1, self.number.as_bytes()), (8, self.date.as_bytes()), (21, self.to), (46, self.from), (71, self.subject),
                            (108, self.answers.as_bytes()), (116, blocks.as_bytes())] {
            head[at..at + value.len()].copy_from_slice(value);
        }
        (head[0], head[122]) = (self.status, self.live);
        head[123..125].copy_from_slice(&self.area.to_le_bytes());
        head.extend(self.text);
        head.resize(count * 128, b' ');
        head
    }
}

pub fn messages(all: &[Raw]) -> Vec<u8> {
    let mut out = b"Produced by a test".to_vec();
    out.resize(128, b' ');
    out.extend(all.iter().flat_map(Raw::blocks));
    out
}

pub fn control(code: &str, areas: &[(u32, &str)]) -> Vec<u8> {
    let mut out = format!("Elsewhere\r\nA town\r\n555-1234\r\nSusan Op,Sysop\r\n12345,{code}\r\n12-29-2026,09:30:00\r\nANN EXAMPLE\r\n\r\n0\r\n0\r\n{}\r\n", areas.len() - 1);
    for (number, name) in areas {
        out += &format!("{number}\r\n{name}\r\n");
    }
    (out + "HELLO\r\nNEWS\r\nGOODBYE\r\n").into_bytes()
}

/// A packet with nothing in it but what every board must send.
pub fn bare(all: &[Raw]) -> Vec<u8> {
    zip(&[("CONTROL.DAT", &control("ELSEWHER", &[(0, "E-mail"), (1, "General")])), ("MESSAGES.DAT", &messages(all))])
}
