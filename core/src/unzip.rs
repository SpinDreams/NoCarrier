//! Reading a ZIP somebody else made: in memory, with limits. No name in it is ever used as a path.

use crate::{wrong, Error, Result};
use std::io::{Cursor, Read};

/// Of a packet's file.
pub const MOST_FILE: u64 = 64 << 20;
const MOST_NAMES: usize = 20_000;

pub struct Zip<'a>(zip::ZipArchive<Cursor<&'a [u8]>>);

impl<'a> Zip<'a> {
    pub fn open(data: &'a [u8]) -> Result<Self> {
        if data.len() as u64 > MOST_FILE {
            return wrong(format!("That file is too big: at most {} MB", MOST_FILE >> 20));
        }
        let zip = zip::ZipArchive::new(Cursor::new(data))
            .map_err(|_| Error("That file is not a packet: it is not packed as a ZIP, or it did not arrive whole".into()))?;
        if zip.len() > MOST_NAMES {
            return wrong("That file has too many files in it to be a packet");
        }
        Ok(Zip(zip))
    }

    /// What the files in it are called, without folders and in capitals. Only to look at: never a path.
    pub fn names(&self) -> Vec<String> {
        let last = |full: &[u8]| String::from_utf8_lossy(full.rsplit(|b| matches!(b, b'/' | b'\\')).next().unwrap_or_default()).to_uppercase();
        self.0.file_names_raw().map(last).collect()
    }

    /// The first file called `name`, in any case and any folder, and never more of it than `most` bytes: a ZIP can say
    /// a file is smaller than it is. None when it is not there.
    pub fn read(&mut self, name: &str, most: u64) -> Result<Option<Vec<u8>>> {
        let last = |full: &[u8]| full.rsplit(|b| matches!(b, b'/' | b'\\')).next().unwrap_or_default().eq_ignore_ascii_case(name.as_bytes());
        let Some(n) = self.0.file_names_raw().position(last) else { return Ok(None) };
        let damaged = || Error(format!("{name} in that packet cannot be read. Get the packet again"));
        if self.0.by_index_raw(n).map_err(|_| damaged())?.encrypted() {
            return wrong("That packet has a password on it, and NoCarrier cannot open those");
        }
        let mut out = Vec::new();
        self.0.by_index(n).map_err(|_| damaged())?.take(most + 1).read_to_end(&mut out).map_err(|_| damaged())?;
        if out.len() as u64 > most {
            return wrong(format!("{name} in that packet is too big: at most {} MB", most >> 20));
        }
        Ok(Some(out))
    }
}
